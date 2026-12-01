# OpenFX node creation diagnostics — 2026-11-21

## Operator report

Pressing Add in the OpenFX browser did not create a visible node and gave no actionable explanation. The previous command wrapper only wrote failures to the global status bar.

## Changes

- OpenFX browser shows a persistent report for Add and Inspect with the chosen plugin identifier, binary path, result and diagnostic detail.
- Inspect runs `ofx.describe` without modifying the graph, making it possible to distinguish plugin initialization from actual node insertion.
- Add runs `ofx.add` without a forced clip count; successful Add selects and places the node near the visible graph center.
- Failed Add keeps the diagnostic visible and offers Copy diagnostics for troubleshooting.
- The controller distinguishes discovery failures from host-description failures.
- The C host identifies the failing OpenFX lifecycle action or format-validation phase, OFX status code and, if applicable, the last unsupported suite request.
- Previous pending UI changes from the 17:25 update remain included: the title reflects the project filename, Viewer buttons show their index, and obsolete 'non-rendering' text has been replaced.

## Verification

- The C host and OFX fixture were compiled with GCC in C11 mode with `-Wall -Wextra -Werror`, AddressSanitizer and UndefinedBehaviorSanitizer; the native self-test returned `0`.
- Rust/Cargo is unavailable in the preparation environment. Windows build, real plugin initialization and GUI interaction remain to be confirmed by the operator.

## Test on Windows

1. Extract the patch into the ComposeCraft project root, preserving paths; run `scripts\build\build.cmd rebuild`.
2. Open `Layout → OpenFX Plugins`, rescan and select one installed effect.
3. Click Inspect. Confirm that the report shows either the discovered context, clips and parameters or a concrete initialization error.
4. Click Add effect node. Confirm either a selected node in Node Graph, or a persistent red failure report naming the stage and code.
5. Use Copy diagnostics to share the complete result if plugin creation fails.
6. Check the project title and the leading index on Viewer buttons from the included UI update.
