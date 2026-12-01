//! Fork: the compression of a PSD/PSB merged image, chosen so macOS Quick Look draws it. Quick Look's
//! thumbnailer draws a 16-bit RLE merged image as flat colour or stripes, though the bytes follow the
//! spec (ImageIO and an independent decoder read them right). A raw merged image of the same file draws
//! right, so 16-bit documents write it raw; 8-bit keeps RLE.

use craft_psd::Compression;
use photocraft_color::SampleType;

/// `requested`, except 16-bit RLE, which becomes raw. ZIP and raw stay as asked.
pub(crate) fn merged_compression(sample: SampleType, requested: Compression) -> Compression {
    if sample == SampleType::U16 && requested == Compression::Rle { Compression::Raw } else { requested }
}

#[cfg(test)]
mod tests {
    use super::*;
    use photocraft_color::ColorMode;
    use photocraft_doc::Document;

    /// Quick Look draws a 16-bit RLE merged image wrong: the written file must carry compression
    /// code 0 (raw) for 16-bit, 1 (RLE) for 8-bit, and raw for 32-bit float.
    #[test]
    fn the_merged_image_is_raw_at_16_bits_and_rle_at_8() {
        for (sample, want) in [(SampleType::U8, Compression::Rle), (SampleType::U16, Compression::Raw), (SampleType::F32, Compression::Raw)] {
            let doc = Document::new("quicklook", photocraft_geom::Size::new(8, 4), ColorMode::Rgb, sample);
            let file = crate::document_to_psd_with(&doc, &crate::PsdExportOptions::default()).unwrap().0;
            let parsed = craft_psd::PsdFile::from_bytes(&file.to_bytes().unwrap()).unwrap();
            assert_eq!(parsed.image_data.compression, want, "{sample:?}");
        }
    }
}
