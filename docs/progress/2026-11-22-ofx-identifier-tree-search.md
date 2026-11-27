# OpenFX namespace browser and wildcard navigation

Revision: `CC-OFX-TREE-SEARCH-R07`. Parent revision: `CC-OFX-WINDOW-FORMATS-R06`.

## Scope

The OpenFX Plugins floating window no longer lists every discovered effect in a flat list with repeated binary paths. It constructs a hierarchical tree directly from the period-delimited `identifier` field of the live `ofx.scan` response. Root groups are initially expanded; deeper groups preserve their expanded state while the browser remains open. A rescan updates the available effects and reconstructs the hierarchy.

The Find field supports case-insensitive substring search without wildcard characters, explicit `*` and `?` wildcard patterns, and searches both the full identifier and final leaf name. Visible group counts show the number of matching effects. Prev/Next and Enter/Shift+Enter cycle through matches in identifier order and expand/scroll to the active effect. Add still invokes `ofx.add`, while Inspect invokes `ofx.describe` and does not mutate a graph. The plugin identifier and binary path appear on hover, and previous diagnostic reporting is retained.

## Modified source files

- `apps/natron-rust/src/gui.rs`: render the OpenFX tree and wire search to scan results and existing actions.
- `apps/natron-rust/src/ofx_browser.rs`: namespace grouping, wildcard matching, match navigation, GUI drawing and unit tests.
- `apps/natron-rust/src/diagnostics.rs`: revision marker.

The OFX host, compositing engine, command registry, graph and save-file format are unchanged.

## Verification

Static inspection of the root-relative source ZIP, relevant imports, pattern matching logic, and no-new-source-comments requirement is possible in the authoring environment. Rust toolchain and Windows GUI are unavailable here. Run `scripts\build\build.cmd check`, `scripts\build\build.cmd test`, then launch the GUI and test the browser with G'MIC and fxarena identifiers. Verify wildcard patterns (`*Blur*`, `eu.gmic.*`, `??*`) and navigation with both controls and keyboard, and verify Add/Inspect work after filtering.

## R07.1 compilation repair

Revision `CC-OFX-TREE-SEARCH-R07.1` applies on top of R07. The `egui 0.37` method `CollapsingHeader::open` takes `Option<bool>`, not `Option<&mut bool>`. The tree now passes the copied boolean and records header clicks explicitly in the browser's `expanded` set. This retains manual expand/collapse and automatic reveal during Prev/Next search navigation. `apps/natron-rust/src/diagnostics.rs` reports the updated revision.

This repair is statically checked against the reported type error; Rust compilation and Windows GUI behavior must still be verified by the operator.
