# ComposeCraft GUI — pointer shortcuts, splitter drag, and Windows subsystem

## Trigger

The operator confirmed three regressions after the previous GUI patch: keyboard node creation did not honor pointer position; a splitter repeatedly collapsed and expanded while dragged; the GUI launched an unwanted command-terminal window.

## Changes

- Introduced graph-canvas rectangle tracking and a screen-to-graph transformation, accounting for canvas position, pan, and zoom. R/W/G/C/M create centered under the hovered graph pointer; Tab popup creation uses the captured anchor.
- Splitters now have stable egui interaction IDs and fixed-origin gesture state instead of accumulating deltas while changing panel layout. A mouse release clears the drag state. Existing collapses, recovery control, and double-click panel swap remain.
- Moved application logic into the package library. The Windows GUI main binary has the `windows` subsystem and the new the retired CLI binary binary retains the console subsystem for interactive stdin/stdout workflows. Explicit `--bin` arguments preserve all build-script modes.

## Validation

Static file and archive checks run in the patch environment; Rust/Cargo and Windows runtime tests are not available. On the operator's Windows system run the normal build, tests and GUI, then test shortcuts at multiple graph zooms, complete splitter drag/release cycles, and direct GUI launch versus the early CLI agent command output.
