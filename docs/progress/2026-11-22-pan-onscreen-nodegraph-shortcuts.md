# 2026-11-22 — Pan, onscreen controls and U/Y history

Introduced the declarative onscreen-control contract in `composition-core`, the independent `composition-node-pan` crate and registration in `composition-node-registry`. The pull engine preserves the input dimensions and requests source ROI for bilinear Pan sampling. Pan values are edited through the shared `graph.set_op` command and never automatically animated. The GUI renders two draggable point controls and a zoom slider only for the last selected node; Shift+drag moves only the slider's persisted UI location. External parameter updates win over an in-progress control drag.

The GUI handles `U` (Undo) and `Y` (Redo) only when the cursor is over the Node Graph canvas and keyboard input is not owned by another widget. Existing Ctrl+Z and Ctrl+Y are unchanged.

Checks: code and Cargo-manifest consistency inspected statically, but Rust compilation and GUI smoke testing have not run in this environment. For the operator's Windows repository start with `scripts\build\build.cmd core-check`, `core-test`, then `check`; use `debug` to produce the testable GUI executable.
