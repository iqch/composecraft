# Node-specific inspector tabs, optional size and icon assets

The Inspector panel now consists only of selected and pinned node blocks. Every block has independent Controls/Node Info tabs, persistent per-node selection, a rounded colored full-width header, a node-color-derived outline and four-pixel exterior side spacing. Node Info no longer repeats Name and Inputs; the existing input connection list stays visible. Existing pinning and activation animations are preserved.

The automatic `size` output on every raster-producing node was removed from the output descriptor and concrete Read/Write/Background/Checkerboard/Fit/file-source packets. Raster geometry remains in mandatory `raster info`. An explicit named `size` channel may still be supplied by specialized metadata producers, including a graph connected to Fit's second input.

The new `IconAssets` utility discovers SVG/PNG icons from `CC_HOME/assets/icons`, then `CC_ASSETS` entries separated by semicolons where each entry is interpreted as an `icons` directory parent (or may already end in `icons`). Within each directory `.svg` is preferred to `.png`; the path search order is retained. Icon loading uses egui_extras image loaders and is opt-in via `IconAssets::show`. No icon names are hardcoded to buttons pending user mapping. Asset directories are read at process start or when the utility is reconstructed; there is no automatic filesystem watcher.

Validation: static file checks, source/tests inspections, ZIP contents. Rust compilation and Windows GUI runtime are not available in the patch authoring environment. The new GUI dependency may update Cargo.lock on the user's first Cargo run.
