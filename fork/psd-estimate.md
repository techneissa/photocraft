# PSD memory estimate

## What it does

Opening a big layered PSD/PSB no longer asks for far more memory than the import uses. The preflight estimate (`crates/io/src/psd_budget.rs` `estimate`) now charges:

- each layer's workspace as one decode band, not whole-layer buffers (a copy of upstream PR #12451: the importer decodes layers a band of rows at a time);
- for a layered file whose merged image is read (extra alpha/spot channels, or no layers), what the layered importer holds: the decoded merged planes, one single-channel surface per extra channel, the fallback Background's tiles only beyond the layer tiles they would replace (it is built only when no layer reaches the document), and one conversion's buffers (the interleaved image, a tile row of float pixels, one extra-channel plane) instead of `pixels × channels × (sample×3 + 12)`.

Flattened and multichannel files keep the official charges. For techneissa's 12689 × 9747 16-bit four-layer PSB the estimate drops from 18.1 GB to about 7.4 GB.

## Branch

`fix/psd-estimate`

## Own files

`crates/io/src/psd_budget/fork_merged.rs` (the merged-image charge and its test)

## Hooks in official files

- `crates/io/src/psd_budget.rs`: upstream PR #12451's band workspace (`whole_plane_bytes`, the layer and mask workspace), plus `mod fork_merged;` and the `fork_merged::charge_layered` call before the official merged-image charge.
- `crates/io/src/psd_import.rs`: upstream PR #12451's `band_height`, plus `imports_layered`.
- `crates/io/src/psd_budget/tests.rs`, `crates/io/src/psd_import/tests.rs`: upstream PR #12451's tests.

## Tests

```bash
cargo test -p photocraft-io --lib psd_budget
cargo test -p photocraft-io --lib psd_import
```

## When upstream merges

When upstream merges #12451, drop our copy of it (take upstream's `psd_budget.rs`, `psd_import.rs` and their tests) and keep only our merged-image part: `fork_merged.rs`, its `mod` line and call in `estimate`, and `imports_layered` in `psd_import.rs`. If upstream also changes the merged-image charge, compare it with `fork_merged.rs` and keep whichever charges less while still covering the import.
