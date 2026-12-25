# Merge decisions: where the fork's version stays

techneissa's standing choices for places where the fork and official PhotoCraft do the same job. Read this before every
official update (`/craftmerge`, `craftupdate`): a choice listed here is settled, so keep it and don't ask again. Ask only
about clashes not listed here, and add each answer as a new line.

## The rule

When both sides built the same thing:
- Ours does more, or was made to techneissa's taste: keep ours, and bring over what theirs adds.
- Theirs covers what ours did: take theirs and drop ours.
- Theirs does not work properly: keep ours.
- They do different jobs: keep both.

## Settled

**Brush, canvas and layers**
- Brush resize drag: the fork's (no dead stretch after a limit, red tip preview), with official's Diameter, Hardness and
  Opacity always on the label (`fork/brush-resize-drag.md`, PR #31).
- Hardness drag speed: official's slower rate (`fork/brush-resize-drag.md`).
- Object Selection cursor: official's. SAM 3 click and box select: the fork's (`fork/sam3-click-select.md`, PR #36).
- Free Transform and Warp preview with the layer's blend mode: the fork's; a smart object with a saved warp uses
  official's preview (`fork/transform-live-blend.md`, PR #41).
- Blend mode list: the fork's full height (official stops at 40% of the window) (`fork/blend-list.md`, PR #32).
- Mouse wheel over a blend mode box: the fork's switch, off by default (`fork/blend-list.md`).
- Duplicate Layer: official's dialog and suggested name, plus the fork's "Duplicated to …" note and its refusal of a busy
  document (`fork/duplicate-to-other-doc.md`, PR #40).
- Placing several photos at once: official's. ⇧⌘P for Place Embedded and the Place Photo button: the fork's
  (`fork/place-photos.md`, PR #40).
- Opened photos: a normal unlocked layer; official's locked Background is a setting (`fork/background-lock-setting.md`,
  PR #11).

**Selection and AI**
- Select Subject: macOS's own cutout and the AI models both, with the choice in Settings (`fork/select-subject-macos.md`,
  `fork/select-subject-ai.md`).
- Full BiRefNet runs first when installed; if official adds its own, keep the shared model file (`fork/birefnet-full.md`,
  PR #14).
- LaMa: the fork's (LightCraft's model file), also when official rewrites its own (`fork/lama.md`).
- AI models: one shared folder for all ArtCraft apps (`fork/shared-models.md`).
- Refine Hair and Protect Subject: the fork's, inside official's Select and Mask (`fork/refine-hair.md`, PR #36).

**Adjustments**
- Levels and Curves histograms: the fork's while official's shows an empty box on a mostly black photo
  (`fork/levels-histogram.md`, PR #35).
- Levels clipping view: official's. Curves clipping view: the fork's, until official has its own
  (`fork/levels-curves-clipping.md`, PR #35).
- Crop W×H and Polygonal Lasso fixes: official's, the same fixes (`fork/pr-9213.md`, `fork/upstream-select-mask.md`).

**Home**
- Recent files: the fork's grid (how many to show, image size and last-opened line, remove from the list), with
  official's list view (`fork/home-recent-grid.md`, PR #33).
- Big PSD previews on Home: the fork's (`fork/big-psd-open.md`, PR #33).
- No website, GitHub or Discord links on Home, and no Discord button in About (`fork/home-recent-grid.md`,
  `fork/hide-discord-button.md`).

**Menus, shortcuts and dropdowns**
- Keyboard Shortcuts: official's window (a pressed key waits for Accept; one Undo/Redo button), plus the fork's chords,
  When conditions, menu colour dots, Toolbar tab and right-click Remove; an official test that expects no Toolbar tab is
  changed (`fork/shortcuts-window.md`, `fork/shortcut-upgrade.md`, PR #34, PR #39).
- Dropdown search: the fork's narrowing list, not official's jump to the first match (`fork/dropdown-search.md`, PR #42).
- Command palette: official's, plus the fork's memory of what you run and what you typed (`fork/palette-frecency.md`,
  PR #32).
- ⌘P opens the command palette (Print has no key), and Assign Shortcut… is on right-click
  (`fork/assign-shortcut-palette.md`, PR #42).
- ⌘, opens Settings; Hide Layers has no key (`fork/settings-cmd-comma.md`).
- Right-click menus: the fork's menu editor and shown shortcuts, on official's menus; a row official adds goes into the
  editor (`fork/context-menu-editor.md`, PR #37).

**Settings and updates**
- Settings window: official's pages at full width, with OK, Apply and Cancel at the bottom; take official's layout once it
  puts its buttons there (`fork/settings-layout.md`, PR #44).
- ⌘, or Esc closes Settings and asks to save, not official's Esc that discards (`fork/settings-close-keys.md`, PR #38).
- Settings sync and the AI Models page: the fork's, inside official's Settings window (`fork/settings-sync.md`,
  `fork/select-subject-ai.md`, PR #38).
- Where dialogs open, the Context Menus page size and the Settings list widths: official's
  (`fork/windows-open-centred.md`, `fork/context-menus-resize.md`, `fork/prefs-scroll-width.md`).
- Updates come only from the fork's own builds (`fork/fork-update-check.md`).

**PSD files**
- A PSD is refused only when it could never fit on the Mac (`fork/psd-memory-limit.md`, PR #43).
- Memory estimate: official's once it has the change the fork took early; the fork's flattened-picture part stays
  (`fork/psd-estimate.md`, PR #45).
- 16-bit PSD files are saved so that macOS Quick Look shows them right (`fork/psd-quicklook.md`, PR #46).

**Fixes taken early, and tests**
- A fix the fork took early: once official has it, take official's version and keep only what the fork added on top (each
  note's "When upstream merges").
- A change the fork carries in craft-libs: dropped once official has it (`fork/craft-libs.md`).
- Timing checks that official tests bring in are removed: no test passes or fails on speed (`AGENTS.md`).
- Features only the fork has (`fork/features.sh`) stay.

## Open

- Top bar items (show or hide Logo, Document Title, Workspace, Search, Appearance Mode): built again on official's new top
  bar, or dropped. Its code is compiled out and stays that way through an update (`fork/topbar-items.md`).
