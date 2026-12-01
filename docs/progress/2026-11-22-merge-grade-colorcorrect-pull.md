# Merge, Grade and ColorCorrect: independent pull raster kernels

This patch migrates three existing effects to the ComposeCraft pull/ROI pipeline, building on the the earlier source archive source snapshot.

## Scope

- New `composition-node-grade`, `composition-node-color-correct` and `composition-node-merge` workspace crates implement `NodeKernel`.
- `composition-core::color_ops` owns pixel-local math, reused by both the original full-frame evaluator and the new kernels. The math preserves the existing Grade, ColorCorrect and Merge parameter behavior in linear premultiplied RGBA.
- The kernels expose a named `raster` output; the output contract includes mandatory `raster info` and engine-managed `dirty`. Grade and ColorCorrect inherit input raster format and dimensions. Named non-raster metadata is passed through.
- Merge serializes `format_source: "a" | "b"`. A is input socket 0 (foreground), B is input socket 1 (background). The default is B, including projects serialized before the new field existed.
- The selected Merge source determines **the entire output raster format**, not just width and height: dimensions, pixel-aspect ratio, component description, source sample precision and color-space metadata. The output packet retains the selected source's NDC metadata when available.
- Merge requests only the intersecting ROI from each input. Pixels outside either input's dimensions are transparent; there is no automatic resizing or wrapping. The result uses the selected input's canvas. Inputs must both be connected and declare nonzero raster dimensions.
- `PacketExecutor` advertises the same effective output format and raster-info contract as the Merge kernel. `former automation crate::io_pipeline` accepts two-branch Merge graphs and detects the selected output dimensions when preparing Viewer/Writer rendering.
- Merge Properties now offers **Output Format From: A (Foreground) / B (Background)**. It is a graph operation parameter, so the existing controller command path, document save/load and Undo/Redo apply; this is not a GUI-only setting.
- Newly created Grade, ColorCorrect and Merge nodes have a primary output named `raster`. Serialized legacy output names remain readable.

The historical `Over` operation is handled by the same new Merge kernel, with B format and full Over mix, when the pull pipeline is eligible. Neither Pan nor onscreen controls were modified.

## Tests authored

1. Default Grade and ColorCorrect pixel transformations preserve neutral RGBA, including alpha.
2. Over and zero Mix retain the existing premultiplied composite semantics.
3. Old Merge JSON defaults to `format_source = b`; serialization of A is retained.
4. An ROI pipeline `Background -> Grade -> ColorCorrect -> Merge <- Background`, with a Viewer and different input resolutions, chooses B (1×1) or A (3×2) and produces transparent outside-B pixels correctly.
5. Grade and ColorCorrect output dimensions and ROI match their input source.

These are source-authored tests, **not** locally executed Rust tests. The authoring environment lacks Cargo/rustc. Run `scripts\build\build.cmd core-check`, `core-test`, `check`, then a GUI/Writer smoke test on Windows. A passed static archive/manifests check is not evidence of runtime correctness.

## Known constraints

- The file pull path currently accepts PNG/JPEG readers, supported Rust kernels and writer/viewer endpoints; it does not turn OFX nodes into pull kernels.
- Merge does not rescale input A/B to each other. Use Fit for explicit resampling or canvas changes.
- The full-frame compatibility renderer still uses the prepared canvas dimensions rather than the new Merge-format selection. An unsupported graph can fall back to that path, so selected format behavior is guaranteed only for the supported pull pipeline.
- Any Graph created manually with missing selected source dimensions will raise an explicit error rather than silently select a project-wide size.
