# Crop raster metadata — R12.28

`NodeOp::Crop` adds a single-input, single-output node. Its parameters are `x`, `y`, `width`, `height` in image pixels. Origin is top-left, and the stored region is a half-open rectangle `[left, top, right, bottom]`. A zero `width` or `height` means extend to the corresponding edge of the source raster. The default settings leave the image unchanged (full-frame crop).

Crop leaves RGBA32F pixel data untouched and stores `crop_bounds` in the existing `RasterInfo` channel. Nested Crop nodes intersect their rectangles. Invalid or empty intersections report an explicit evaluation error; no fake pixels or opaque padding are introduced.

`PacketExecutor` retains the crop field when normalizing RasterInfo. The file Writer collects the full upstream frame by rows, then crops the completed RGBA buffer before writing PNG/JPEG/TIFF/EXR and other existing file formats. The Viewer crop is applied to the final presented frame and updates its displayed dimensions. Crop metadata and pixels are not conflated; intermediate graph effects still evaluate using their existing upstream pixel coordinate system.

Examples:

- `Read (640×480) → Crop(x=100, y=40, width=200, height=120) → Viewer` displays 200×120.
- The same chain connected to `Write` writes 200×120, without destroying pixels in the upstream packets.
- Two crops intersect their half-open areas, preserving the original canvas coordinates until the output endpoint.

Install over R12.27, which adds local file Readers to embedded execution. R12.28 is a separate patch and does not change AniCraft's script-only transport. The embedded runtime revision is `CC-CROP-RASTER-METADATA-R12.28`; recompile AniCraft to incorporate it.

Validation: tests have been added for legacy RasterInfo JSON, crop validation, the unchanged intermediate 4×4 pixel buffer and 2×2 Viewer/file Writer outputs. Rust/Cargo compilation and Windows GUI run remain pending on the operator's machine.
