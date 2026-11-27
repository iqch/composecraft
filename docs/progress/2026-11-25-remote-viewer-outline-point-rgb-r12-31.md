# CC R12.31 — remote Viewer raster outline, Crop handles and background RGB

This is a ComposeCraft-only GUI/core declaration patch over R12.30. AniCraft sources and the serialized graph/runtime protocol are unchanged.

- In AniCraft FX editing mode, the Viewer draws a black/white alternating dashed outline around the rectangle that will be generated through `AC_RESULT`. For ordinary output the rectangle is the complete source image. For linked Crop nodes, their half-open bounds are intersected. Disabled Crop nodes and unconnected branches do not affect the outline; Merge selects its declared A/B format branch. The border is an overlay and does not crop or recolor image data. Drawing is restricted to visible segments to keep large zoom levels responsive.
- A Crop corner's point gizmo is now the same crosshair shape and color as the existing OpenFX point gizmo. The two handles remain unnamed; crossing either corner continues to normalize `origin/size` through the same command-based graph mutation. The old solid cyan selected-Crop guide remains in standard mode but is omitted in remote mode to avoid conflicting with the output border.
- Pressing unmodified `C` while the mouse is over the remote Viewer image area opens a small RGB-only viewer-background color picker at the cursor. It changes only the backdrop behind the image; it does not change PNG/float raster alpha, the graph, the Writer, the source transfer, or AniCraft's Stage. The background defaults to black and remains session-local. In ordinary ComposeCraft mode, the background and Node Graph's existing `C` shortcut remain unchanged. The color picker is nonmodal.

## Validation and known limits

Source inspection and ZIP CRC verification were performed. GUI unit tests were added to cover connected/nested/disabled/unconnected Crop and Merge format-source behavior. There was no Rust/Cargo installation available in the authoring environment, so compilation, tests and interactive Windows behavior remain unverified for R12.31. The operator previously confirmed R12.30 installed and working.

The outline is a fast graph-derived preview for the remote source raster. Nodes such as Fit, nested Container and variable-sized OFX can change the output coordinate space, so the guide stops tracing through explicit size-changing boundaries; matching final output extents of those complex chains requires runtime RasterInfo interrogation and a subsequent test in AniCraft.
