# AI Select Subject and Remove Subject

## What it does

AI Select Subject and Remove Subject: upstream PR #8231 taken early (a real merge of its head `09aad5020`: BiRefNet-lite through the pure-Rust `tract`, LaMa since `feat/shared-models-lama` from `big-lama.pt` on candle ([lama.md](lama.md); upstream's ONNX LaMa is no longer downloaded), models downloaded only from Preferences ▸ AI Models or `photocraft-cli models fetch`, fixed URLs, pinned SHA-256), joined with the macOS cutout into ONE preference `tools.selectSubjectEngine` = auto (macOS cutout → AI model if installed → Classic) / macos / model / classic; the same choice drives Remove Background and Remove Subject; `select.subject` is a background job; `sampleAllLayers` now defaults to false (the selected layer). Fork fixes: bilinear matte upscale, the model plan freed after every run, cancel or error (peak ~9 GB, idle ~2.2 GB), a total-RAM check (under 12 GB → Classic with a note).

## Branch

`feat/select-subject-ai` (on `feat/select-subject-macos`)

## Own files

from the PR: `crates/ml/` (fork adds `ram.rs`), `crates/engine-core/src/cmd/remove_subject_cmds.rs`, `apps/photocraft-cli/src/models.rs`, `crates/ui-egui/src/prefs/prefs_ui/ai_models.rs`, `docs/ml.md`, `docs/remove-subject.md`; fork: `crates/engine/examples/select_subject_quickmask.rs`; `crates/ml/src/inpaint.rs` now calls `photocraft-lama` (see [lama.md](lama.md))

## Hooks in official files

engine-core `cmd.rs`, `lib.rs`, `cmd/smartselect_cmds.rs` (finder chain, job, cache, notes), `cmd/cutout_cmds.rs`, `cmd/smartselect_macos.rs`, `prefs.rs` (`SubjectEngine::Model`); ui-egui `jobs_ui.rs`, `tools/retouch_ui.rs`, `panels/options_bar.rs`, `prefs/prefs_ui.rs` + `save.rs`, `dialogs.rs`, `fields.rs`, `tests.rs`, 20 `i18n/*.tsv`; CLI `args.rs`, `lib.rs`; `Cargo.toml` (workspace, engine, ui-egui, CLI), `Cargo.lock`, `xtask/src/layers.rs` (`ml`), `ATTRIBUTION.md`, `docs/gaps.md`, `docs/parity-checklist.md`

## Tests

`cargo test -p photocraft-ml`, engine-core `smartselect cutout remove_subject`, ui-egui `retouch_ui prefs_ui jobs_ui`

```bash
cargo test -p photocraft-engine-core --lib -- smartselect cutout remove_subject
cargo test -p photocraft-ml
```

## When upstream merges

**When upstream merges #8231:** by merge commit, git sees it as merged; if squashed, expect conflicts in `smartselect_cmds.rs`, `cutout_cmds.rs`, `remove_subject_cmds.rs`, `ml/backend.rs`: keep upstream where it matches, re-apply the engine choice and the plan freeing. The merge commit `00f8aa768` does not name `jobs_ui.rs` (a `select.subject` result arm), the rewritten `smartselect_macos.rs` (`step`), `prefs_ui/fields.rs` (~90 lines: section list re-indent, AI Models line), nor `Cargo.lock`'s `itertools` 0.10.5 → 0.13/0.14/0.15 and `winsafe` `crates/ml/src/store.rs`, `install.rs` and `backend.rs` are rewritten by `feat/shared-models` (a model is a folder of `ModelFile`s, `model_location`, `install_dir`, `Source`): if #8231 lands as is, keep the fork's version of those three files and of `inpaint.rs` (it no longer uses the ONNX LaMa), `lib.rs`'s `pub use store::{…}` line, `ai_models.rs` (`found`, `place`) and `models.rs` (`list`).

## After the craft UI merge (2026-11-27)

Works: Settings › AI Models is a page of the craft Settings window (`prefs_ui/ai_models.rs`, drawn by `custom_rows.rs` as a custom page): the Select Subject and Object Selection engine choices, the macOS Vision row and one row per model (state, Download, Remove). The two engine rows are hidden on the Tools page. Downloads live in `Runtime::ai_models` (shared with the window), so closing the window leaves them running. Edit ▸ Remove Subject is in the menu (`menus/items.rs`, after Content-Aware Fill). Rebuild: nothing.

## Settings speed (2026-12-02)

`prefs_ui/ai_models.rs` answers from a cached look at the folders (`ModelJob::update`: file sizes via `photocraft_ml::model_source` on the first frame and after a download or Remove ends; the SHA-256 check of `model_location` runs on its own thread and corrects the row) and asks `vision_available()` once per app run. Before, every frame hashed every model file. See [settings-layout.md](settings-layout.md). The ml hook is `model_source` in `crates/ml/src/store.rs` and `lib.rs`.
