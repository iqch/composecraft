# Raster file formats: Reader / Writer

Revision: `CC-RASTER-IO-FORMATS-R12`, based on `CC-OFX-AUTO-CONTROLS-R11`.

The file adapter remains `composition-io-files` and still implements the existing `ExternalSource` / `ExternalSink` contracts, preserving pull/ROI rendering, scanline Writer accumulation, sequence patterns and the bounded Reader cache. The `image` 0.25 dependency already included decoders and encoders for PNG, JPEG, TIFF, BMP, TGA, WebP and OpenEXR; this change does **not** require a new Cargo dependency or a parallel evaluator.

## Behavior

- Reader explicitly selects the decoder from `.png`, `.jpg`, `.jpeg`, `.tif`, `.tiff`, `.bmp`, `.tga`, `.webp` or `.exr`, case-insensitively. Image dimensions are obtained with the same selected decoder, avoiding mismatches between metadata and actual pixel decode. Sequence substitution and caching remain as before.
- Decoded LDR RGB and alpha channels become premultiplied linear RGBA float pixels; encoded LDR RGB is converted back to sRGB-like transfer while alpha remains linear. There is no embedded ICC/OCIO color management yet.
- Writer PNG, BMP, TGA and lossless WebP use RGBA8; JPEG uses RGB8 and discards alpha. TIFF uses RGBA16 to reduce quantization; all are exported with an sRGB-like RGB transfer curve. EXR uses linear RGBA32F, preserving HDR pixel values rather than clipping to 0–1.
- Writer still commits a complete image only after every requested scanline has arrived. An interrupted export does not create a successfully finalized image.
- The GUI Read/Write file picker already included these extensions. The stale Reader caption referring only to PNG/JPEG has been corrected.

## Tests

Two regression tests were added to `composition-io-files`: case-insensitive format recognition, and a scanline write/read round trip for PNG, JPEG, BMP, TGA, WebP, TIFF (both extensions) and EXR. The latter checks dimensions, rendered pixels, expected TIFF 16-bit / EXR float sample formats and unclipped HDR values. The original PNG scanline test remains. They require actual `cargo test` on Windows; they have not been executed in this authoring environment.

## Deferred output format controls

Writer currently selects the container from the filename extension and uses a fixed default pixel/sample format for each encoder. Explicit user selection of encoding, channel layout, compression and bit depth (where supported) is planned, but is intentionally **not implemented in R12**. This revision does not add new UI parameters or change the existing Writer schema.

## OpenImageIO decision

The Rust crates `oiio` and `oiio-sys` now provide bindings to OpenImageIO 3.1. They require the native OIIO C++ development libraries and, on Windows, runtime DLL deployment (usually with vcpkg/MSVC). Introducing them into the default workspace would complicate the current build for capabilities already provided by `image`, so this revision does not switch backend. A future optional OIIO file adapter is appropriate for multilayer EXR, deep images, per-channel types, image windows, metadata and richer production color workflows. It must be a separate backend behind the same `ExternalSource` / `ExternalSink` API, not a second graph renderer.

## Build verification

Run `scripts\build\build.cmd core-check`, `scripts\build\build.cmd core-test`, `scripts\build\build.cmd check` and `scripts\build\build.cmd test` on the Windows checkout. Test Read → Write for the listed formats, TIFF 16-bit output and EXR values above 1.0. This revision was only statically checked in the authoring container; Rust compilation and runtime behavior are not confirmed.
