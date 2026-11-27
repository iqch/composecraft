# GUI panels, raster information and Writer resampling

Source revision `CC-GUI-RASTERINFO-R01`.

The workspace divider is now positioned within an explicitly reserved, clipped window rectangle. Dragging it respects positive minimum widths rather than collapsing either pane invisibly. Saved collapsed inspector/workspace state is intentionally not restored, so a previously saved document always opens with its separator accessible; the Window menu still allows intentional hiding during the session.

Untouched default Viewer documents are considered clean even through subsequent automatic changes to the UI state. Editable graph content and settings still contribute to dirty state. Viewer wheel zoom is cursor-anchored, and dragging with the middle mouse button pans the raster.

Node Graph cables are direct line segments with an arrowhead immediately before each input. Output socket tooltips show optional explicit socket names and their named channels except for `dirty`. The line intersection check used by splice gestures supports diagonal cables.

Node Controls and Node Info are presented as independently bordered blocks. Selecting a node activates its block, inserts it above the others when new, scrolls to it when already present, and animates an additional 10 percent header/border brightness over two seconds. Pinned blocks survive selection changes and are saved in the GUI document. Unpinning a block that is not selected removes it. Parameter options are dropdowns, and short parameter rows are horizontal. Description remains a multiline field.

The engine adds a mandatory `raster info` typed channel to raster packets. Writer uses the same ROI-aware resampling implementation as Fit, including selectable color/clamp/periodic border handling and nearest/bilinear/bicubic interpolation. Fit's border and alignment now work within the `fit` mode letterbox as well. The optional NDC bounds are preserved in the metadata schema, but placement-driven sampling is a future extension.

Verification: Rust compilation and GUI operation require a Windows Cargo run; local static checks only. Commands: `scripts\build\build.cmd core-check`, `scripts\build\build.cmd core-test`, `scripts\build\build.cmd check` before `release`.
