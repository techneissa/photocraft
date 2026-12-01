# PSD desktop memory limit

## What it does

On desktop, PSD/PSB import admission no longer hard-refuses a file just because currently free RAM is low (on macOS, file caches and compressed memory routinely keep free RAM well below installed memory). The hard refusal ceiling now uses installed physical RAM plus scratch disk room (still bounded by commit headroom when known, `native_platform_cap`, and any explicit caller limit; fail-closed `Some(0)` stays zero). The soft automatic limit still follows currently free RAM, so large files show the existing confirmation prompt ("open anyway?") instead of `PsdHardBudget`. The web policy is unchanged.

## Branch

`fix/psd-memory-limit`

## Own files

`crates/io/src/fork_psd_memory.rs`

## Hooks in official files

`crates/io/src/lib.rs` (one `mod fork_psd_memory;` line), `crates/io/src/memory.rs` (`resolve_budget_credited` calls `fork_psd_memory::desktop_ram_hard_room` for the desktop RAM hard room and omits free-RAM refusal advice when installed RAM set the limit)

## Tests

`cargo test -p photocraft-io --lib fork_psd_memory`

```bash
cargo test -p photocraft-io --lib fork_psd_memory
```

## When upstream merges

If upstream changes `resolve_budget_credited` in `crates/io/src/memory.rs` so desktop hard admission already uses installed RAM (or allows overriding low free RAM), drop `crates/io/src/fork_psd_memory.rs` and the two hooks. Otherwise keep the `desktop_ram_hard_room` call in `resolve_budget_credited` and re-run `fork_psd_memory` and `memory` tests.
