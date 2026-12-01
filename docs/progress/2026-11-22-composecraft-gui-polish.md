# ComposeCraft GUI polish — 2026-11-22

## Purpose

This source update addresses the operator's GUI and console feedback after the Reader / Writer / Viewer pull-pipeline iteration. It is not a change to the rendering engine or PhotoCraft integration.

## Behavior

- The IPC Diagnostics window is visible only if the process environment contains `CC_DIAG_WINDOW` (any value, including `0` or `false`; an unset variable hides the window). The diagnostic revision remains in the application title.
- The main menu now reads File / Edit / Render / Cache / Window / Help; `Window` is placed directly before `Help`. Former Display and Tools menu titles are removed. When Python scripts register menu commands, those commands remain accessible under Window → Python Actions.
- File → Recent Projects lists at most four recently opened or saved ComposeCraft project JSON files, most recent first. Entries persist in `%LOCALAPPDATA%/ComposeCraft/recent-projects.json` (or `%APPDATA%`, then `$HOME/.composecraft`). Opening a recent item uses the normal unsaved-changes guard. Missing projects are removed from the list when selected.
- Python Console output contains program output only: entered code and `>>>` / `...` prompts are not echoed into the output. The active prompt remains next to the code editor. ANSI SGR colors including 8/16-color, xterm-256 and truecolor are rendered as egui-styled text. Unicode, including emoji, is preserved. Copy Transcript removes ANSI controls.
- A just-created untouched project is clean even after its initial default layout is stored. Opening another project and closing the GUI do not require saving such a project. Later user edits still mark it dirty and trigger the existing save/discard/cancel guard.

## Files

- the earlier GUI source file
- the earlier diagnostic source file
- `apps/earlier editor application/src/console_ansi.rs`
- `apps/earlier editor application/src/recent_projects.rs`
- `crates/former automation crate/src/lib.rs`

## Checks

The authoring environment has no Cargo/Rust toolchain. Source and ZIP integrity checks are static; Windows compilation and GUI smoke tests are required. Start with `scripts\build\build.cmd check`, then run focused tests before a GUI build. Do not clean build caches.
