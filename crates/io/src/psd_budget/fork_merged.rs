//! Fork: what the layered importer really holds for the merged image (`fork/psd-estimate.md`).
//!
//! A layered file (Grayscale, RGB, CMYK or Lab above 1 bit) reads its merged image only for its
//! extra alpha/spot channels, or to stand in for layers that produced nothing. `psd_import` then:
//! - decodes the merged image whole (`decode_merged`) before building layers and keeps it to the
//!   end, while the stored bytes, if still in the source, are read in for the decode;
//! - builds the fallback Background only when no layer reached the document, so its tiles never
//!   sit beside layer tiles;
//! - turns each extra channel into one single-channel surface, one plane at a time.
//!
//! Flattened and multichannel files keep the official charges.

use craft_psd::{Compression, PsdFile};

use super::{ImportBudget, inflate_scratch, mul, overflow};
use crate::IoError;
use photocraft_geom::TILE_SIZE;

/// Charges the merged image of a layered import to `budget` and returns `true`, or returns
/// `false` (charging nothing) when the file does not import layered. `layer_tiles` is the tile
/// bytes already charged for layers and their masks.
pub(super) fn charge_layered(file: &PsdFile, budget: &mut ImportBudget, layer_tiles: u64, cc: u64, sample: u64) -> Result<bool, IoError> {
    if !crate::psd_import::imports_layered(file) {
        return Ok(false);
    }
    let h = &file.header;
    let (w, hh) = (u64::from(h.width), u64::from(h.height));
    let pixels = mul(w, hh)?;
    let channels = u64::from(h.channels);
    let canvas = craft_psd::layer::Rect::from_xywh(0, 0, h.width, h.height);

    // The decoded planes, alive from before the layers are built to the end of the import.
    let merged = mul(mul(h.row_bytes() as u64, hh)?, channels)?;
    budget.retain(merged)?;
    // One single-channel surface per extra channel.
    let first = cc + u64::from(file.merged_has_alpha());
    for _ in first..channels {
        budget.surface(canvas, 1, sample)?;
    }
    // The fallback Background (colour + alpha), built only when the document has no layers:
    // charge what its tiles add over the layer tiles they replace.
    let mut fallback = ImportBudget::default();
    fallback.surface(canvas, cc + 1, sample)?;
    budget.tile(fallback.tiles.saturating_sub(layer_tiles))?;

    // Decode: the stored bytes read in, the RLE row counts, or a ZIP stream's inflate buffer.
    let stored = file.image_data.stored.as_ref().map_or(0, |s| s.len);
    let counts = if file.image_data.compression == Compression::Rle { mul(mul(hh, channels)?, 8)? } else { 0 };
    let decode = stored.checked_add(counts).and_then(|b| b.checked_add(inflate_scratch(merged, 1).ok()?)).ok_or_else(overflow)?;
    // Fallback: the interleaved image, and a tile row of float pixels (read and written back)
    // to unmatte it. Extra channels: one native-endian plane, while the scratch pool may still
    // hold the interleaved image.
    let interleaved = mul(pixels, mul(cc + 1, sample)?)?;
    let unmatte = mul(mul(w, hh.min(TILE_SIZE as u64))?, mul(cc + 1, 4 * 2)?)?;
    let extra = if channels > first { mul(pixels, sample)? } else { 0 };
    let convert = interleaved.checked_add(unmatte).and_then(|b| b.checked_add(extra)).ok_or_else(overflow)?;
    budget.scratch(decode.max(convert));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use craft_psd::layer::{CHANNEL_USER_MASK, MaskData, Rect};
    use craft_psd::{ColorMode, Compression, PsdFile, Version, testgen};

    use super::super::{ImportBudget, estimate};

    /// The shape of techneissa's `A7V06742-Edit.psd`: a 12689 x 9747 16-bit RGB PSB whose merged
    /// image has one extra channel, four RLE layers (one far past the canvas), one with a mask.
    fn double_exposure_psb() -> PsdFile {
        let mut file = testgen::small(Version::Psb, Compression::Rle);
        (file.header.width, file.header.height, file.header.depth, file.header.channels) = (12689, 9747, 16, 4);
        file.header.color_mode = ColorMode::Rgb;
        file.global_blocks.clear();
        let with_mask = file.layers()[0].clone();
        let no_mask = file.layers()[2].clone();
        let layer = |base: &craft_psd::layer::LayerRecord, (l, t, r, b): (i32, i32, i32, i32), mask: Option<Rect>| {
            let mut rec = base.clone();
            rec.rect = Rect { left: l, top: t, right: r, bottom: b };
            if let MaskData::Mask(m) = &mut rec.mask {
                m.rect = mask.unwrap_or_default();
            }
            rec
        };
        let mask = Rect { left: 2929, top: 2587, right: 11291, bottom: 8193 };
        let info = file.layer_info.as_mut().unwrap();
        info.merged_alpha = false;
        info.layers = vec![
            layer(&with_mask, (0, 0, 12689, 9747), None),
            layer(&no_mask, (2923, 2587, 11291, 8193), None),
            layer(&with_mask, (-3551, -1360, 16060, 11715), None),
            layer(&with_mask, (1044, -930, 13434, 10290), Some(mask)),
        ];
        assert!(file.layers()[3].channel(CHANNEL_USER_MASK).is_some() && file.layers()[1].channel(CHANNEL_USER_MASK).is_none());
        file
    }

    fn tiles(rect: Rect, channels: u64) -> u64 {
        let mut b = ImportBudget::default();
        b.surface(rect, channels, 2).unwrap();
        b.tiles
    }

    #[test]
    fn a_layered_psb_is_charged_for_what_the_import_holds() {
        let file = double_exposure_psb();
        assert!(crate::psd_import::merged_needed(&file), "the extra merged channel is read");
        let est = estimate(&file).unwrap();
        // 18,085,483,712 bytes before: whole-layer buffers and two merged canvases.
        assert!(est.total_bytes < 18_085_483_712 / 2, "{est:?}");
        // Still covers every layer's and mask's tiles, the decoded merged planes, the extra
        // channel's surface, and the interleaved merged image a fallback Background would need.
        let (w, h) = (12689u64, 9747u64);
        let canvas = Rect::from_xywh(0, 0, 12689, 9747);
        let layers: u64 = file.layers().iter().map(|r| tiles(r.rect, 4)).sum::<u64>() + tiles(Rect { left: 2929, top: 2587, right: 11291, bottom: 8193 }, 1);
        assert!(est.tile_bytes >= layers + tiles(canvas, 1), "{est:?}");
        assert!(est.retained_bytes >= layers + tiles(canvas, 1) + w * h * 2 * 4, "{est:?}");
        assert!(est.workspace_bytes >= w * h * 4 * 2, "{est:?}");

        // Without layers the fallback Background is the image: its tiles are charged in full.
        let mut flat = file.clone();
        flat.layer_info.as_mut().unwrap().layers.clear();
        let flat_est = estimate(&flat).unwrap();
        assert!(flat_est.tile_bytes >= tiles(canvas, 4) + tiles(canvas, 1), "{flat_est:?}");
    }
}
