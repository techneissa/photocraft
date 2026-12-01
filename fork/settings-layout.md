# Settings Layout and AI Models Speed

## What it does

Settings (Edit ▸ Preferences) shows its page across the whole window, with OK, Apply and Cancel in the footer at the bottom and Previous and Next beside them, instead of the official `Classic` layout (#17014), which put those buttons in a column at the right and left the rest of the window empty. Settings › AI Models no longer checks every model file's SHA-256 on every frame: it looks at the folders when the page first draws and again after a download or Remove ends, from the file sizes at once, and the SHA-256 check runs on its own thread and corrects the row if it finds the files wrong. The Apple Vision check runs once per app run.

Trade-offs: `Paged` has no framed group boxes (the page list is a plain list, group titles are section headings) and Staged mode adds an Apply button; both come from craft-libs, which this change leaves alone.

## Branch

`fix/settings-width-ai-lag` (from `custom`)

## Own files

none

## Hooks in official files

ui-egui `prefs/prefs_ui/dialogs.rs` (`PreferencesLayout::Paged` and `.page_steps()` in place of `Classic`), `prefs/prefs_ui/tests.rs` (the Prev/Next test now clicks the footer's Previous and Next; the "no Apply" check is gone, because the footer has Apply); ml `store.rs` and `lib.rs` (`model_source`: `model_present` that also names the folder, sizes only). The AI Models page (`prefs_ui/ai_models.rs`) is a fork file, see [select-subject-ai.md](select-subject-ai.md).

## Tests

`prefs_ui`, `ai_models`

```bash
cargo test -p photocraft-ui-egui --lib -- prefs_ui
cargo test -p photocraft-ml --lib
```

## When upstream merges

If upstream changes `PreferencesLayout` (a `Classic` with its buttons in the footer, or a `Paged` with framed groups), drop the `Paged` and `.page_steps()` lines in `dialogs.rs` and take theirs; restore the "no Apply" check in the Prev/Next test only if the footer loses Apply.
