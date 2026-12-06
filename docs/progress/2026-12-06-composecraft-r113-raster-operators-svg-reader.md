# ComposeCraft R113 — New raster nodes, SVG Reader

Based on ComposeCraft R112; requires published Craft Compositor CORE R32.

Six nodes (`ChannelShuffle`, `AlphaMult`, `Flip`, `4Points`, `Symmetry`, `Line`) are added to the Image node catalog and the common Graph automation path. Their Properties editors persist operation state in the existing node JSON and pass through the same Controller and node creation command as other built-in nodes. Source/output size discovery in automation now resolves these as one-input raster operations.

Properties include channel shuffle text; alpha premultiply/unpremultiply selector; two flip flags; four normalized output corner positions; symmetry Mirror/Central selector, center, axis, reference side, sides and even-only Sway; and Line endpoints, three section enables, color, width, blend operator and width-opacity tune points. Reader Browse accepts `.svg` along with existing raster formats.

No special application IPC or new message types are introduced. The raster kernels and SVG decoder are owned solely by Craft Compositor. SVG is imported as a raster, not a source of named native curves.

Compilation, Rust tests and GUI smoke tests have not been run here. The operator should publish CORE R32 first, update the ComposeCraft and AniCraft Git dependency locks as needed, and then run ComposeCraft release build and interactive inspection.
