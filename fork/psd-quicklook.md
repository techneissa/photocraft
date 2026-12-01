# PSD Quick Look

## What it does

A 16-bit PSD or PSB saved by PhotoCraft now stores its merged image (the flattened picture a viewer shows) uncompressed. macOS Quick Look (Finder preview and thumbnails) draws a 16-bit RLE merged image as flat green or soft coloured stripes, although the bytes follow Adobe's public file format spec: ImageIO (`sips`) and an independent PackBits decoder read the same file right. 8-bit files keep RLE; 32-bit files were already raw. Layer channel data is unchanged.

Measured 2026-12-02 on the Mac with `qlmanage -t` over variants written by PhotoCraft: wrong for every 16-bit RLE merged image (PSD and PSB, with or without layers, `Lr16`, a 4th channel, up to 12689×9747); right for 16-bit raw and for 8-bit RLE or raw.

## Cost

- Photos: about the same size (noisy 16-bit data: raw was 0.8% smaller than RLE).
- Flat 16-bit graphics with large uniform areas grow (a synthetic 12689×9747 test: 750 MB RLE, 989 MB raw). A file that then passes 2 GB is written as PSB, as before.
- Files saved earlier keep drawing wrong in Quick Look until they are saved once more.

## Branch

`fix/psd-quicklook`

## Own files

`crates/io/src/fork_psd_quicklook.rs`

## Hooks in official files

`crates/io/src/lib.rs` (one `mod fork_psd_quicklook;` line), `crates/io/src/psd_export/document.rs` (`prepare_merged_planes` picks the merged image's compression through `fork_psd_quicklook::merged_compression`)

## Tests

`cargo test -p photocraft-io --lib fork_psd_quicklook`

```bash
cargo test -p photocraft-io --lib fork_psd_quicklook
```

## When upstream merges

If Quick Look draws 16-bit RLE merged images right in a later macOS, or upstream writes them raw, drop `crates/io/src/fork_psd_quicklook.rs` and the two hooks.
