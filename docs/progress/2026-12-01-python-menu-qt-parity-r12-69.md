# ComposeCraft R12.69 — Python menus and PySide6 parity

Reference snapshot: AniCraft R78 with the R79 script/asset-path delta, and ComposeCraft R12.68. Both code bases were available in source snapshots. No AniCraft files were modified.

## Changed

- Replaced the flat Window → Python Actions-only Python menu mechanism with a native egui menu registry supporting root insertion, nested menus, item styling, icons, separators, enable/disable and remove operations. The legacy API stays as a compatibility wrapper.
- Implemented the public AniCraft menu surface under `composecraft`, including `Menu`, `add_menu`, `add_qmenu`, `get_menus`, `find_menu`, `ui.menu` and console logging helpers. Custom menu icons reuse the existing ComposeCraft icon asset roots.
- Added a GUI-safe snapshot/dispatch boundary: Python retains callables; egui receives serialized menu metadata, and handlers execute on the GUI thread by stable item ID.
- Wired an existing, previously unused `pump_qt()` into the ComposeCraft GUI pass. Added lazy Qt application, queued callbacks, cooperative asyncio tasks, Win32 ownership for QWidget/HWND and lifecycle detachment/shutdown. Native nested Qt event pumping remains opt-in on Windows.
- Preserved the `COMPOSECRAFT_SCRIPTS_DIR` ordered semicolon lists, all unique `userSetup.py` files and `<home>/assets` priority from R12.68.

## Verification

- Python modules compiled via CPython `py_compile`.
- Python contract smoke checks: nested menu registration, introspection, enabled state, callback dispatch, remove, logging, Qt callback queue and a cooperative asyncio task — passed in the authoring environment.
- Compared the `egui` menu and button methods against the exact upstream `storytold/egui` fork SHA pinned by the ComposeCraft Cargo.toml.
- Cargo/Rust build, real PySide6/Win32 interaction and GUI testing **not performed** in the authoring environment.

## Windows acceptance checks

1. `scripts\build\build.cmd check`, then `scripts\build\build.cmd test`.
2. Load two `userSetup.py` scripts through `COMPOSECRAFT_SCRIPTS_DIR=A;B`, each adding menus under Tools and Window. Verify the order and the absence of duplicates.
3. Verify nested menu entry, label formatting, PNG/SVG icon, disabled entry, remove/re-add and Python traceback in Console.
4. Open two QDialogs and one QMenu; resize, move, hide, show, close and reopen. Confirm native ownership, no main-window menu layering issue and clean ComposeCraft shutdown.
5. Exercise a signal wrapped in `qt_callback`, an asyncio task started with `run`, and use menu callbacks to modify a graph through `composecraft.execute`.
6. In case Qt native events do not reach the window on the current winit setup, test the opt-in `COMPOSECRAFT_QT_NATIVE_EVENTS=1` with particular attention to repeated resizing; do not make it the default without validation.

No changes to Craft Compositor, document graphs, Git history, Cargo dependencies or build scripts.
