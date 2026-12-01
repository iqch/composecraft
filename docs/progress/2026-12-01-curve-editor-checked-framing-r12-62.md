# ComposeCraft R12.62 — Curve Editor framing shortcuts

Candidate patch based on R12.61, intended for application over R12.60/R12.61.

- `A`: frame only checked (`visible`) curves in the Curve Editor; do not enable all curves.
- `F`: frame the current active curve; preserve the visible checkbox set.
- Clicking a curve-tree name activates the curve without modifying other checkboxes.
- Disable Node Graph's global `F` shortcut whenever Curve Editor is active; no keyboard shortcut while a text field or rename field is active.
- Framing is a viewport operation; it never writes a graph command or changes keyframes.
- Added a unit test for checked-only bounds, empty selection, active-only bounds, and constant curves.

Validation: static structure/patch comparison performed. Cargo/Windows GUI not available in the authoring environment; execute `scripts\build\build.cmd check`, `scripts\build\build.cmd test`, then test the two shortcuts interactively on Windows. No commit or publication performed.
