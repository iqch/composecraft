# ComposeCraft: Reader / Invert / Exposure / Writer / Viewer pull pipeline

The experimental pull engine now covers five nodes: Reader, Invert, Exposure, Writer and Viewer. The standard GUI rendering controller routes a supported PNG/JPEG chain through this executor; unsupported nodes retain the previous renderer. All five kernels live in independently compiled crates, with Invert and Exposure separated so individual optimization choices are possible.

## Crates

- `composition-node-api`: named multi-channel packets (`raster`, `dirty`, static, animated and binary channels), raster format contracts, ROI requests, external source/sink APIs, and dirty timestamp/revision.
- `composition-node-io`: Reader, Writer and Viewer kernels. Viewer has **zero output ports**. Read and Writer each expose a named `raster` output and a reserved `dirty` channel.
- `composition-node-invert`: independently compiled premultiplied-linear RGB inversion over the requested ROI; alpha unchanged.
- `composition-node-exposure`: independently compiled linear RGB exposure using `2^stops` over the requested ROI; alpha unchanged.
- `composition-node-registry`: registrations for the five node types (plus the existing `ImageInput` compatibility source).
- `composition-io-files`: PNG/JPEG reader and writer adapters, independent of GUI. Reader caches the decoded frame and returns requested ROIs. Writer receives scanline chunks and commits the PNG/JPEG file after the final required row.
- `composition-engine::pull`: pull-based ROI evaluation, bounded packet cache, execution contexts, Writer preview image and subscriptions.

## Execution and contracts

`Reader -> Invert -> Exposure -> Writer -> Viewer` is valid. Invert and Exposure are pixel-local pull kernels: they request exactly the supplied ROI, propagate named non-raster channels except the reserved `dirty` channel, and emit an updated `raster`. The engine assigns a new `dirty` stamp when invalidated. Both kernels accept legacy input channel `RGBA` while always emitting `raster`. Reader reports the available raster format, dimensions and source precision independently from pixel retrieval. Writer's output contract reflects its requested `RasterFormat`, rather than copying the source automatically; however the current PNG/JPEG adapter emits 8-bit PNG RGBA or JPEG RGB. Conversion to arbitrary output precision and resampling are not yet implemented.

`Reader` may request a named ROI from its source. `Writer` pulls the input one stripe at a time; its `roi_rows` parameter defaults to **16**, and the output path extension selects `.png`, `.jpg` or `.jpeg`. A file is **only written** when execution context is `DiskExport`. `Preview` and `Compute` contexts cannot invoke export. JPEG cannot be incrementally encoded as an independently valid file with this first-stage adapter: chunks are accepted and accumulated, then encoding finishes when all rows have arrived. PNG currently follows the same scheme.

Viewer is a terminal consumer without outputs. It requests `raster` from its incoming connection for the visible ROI and passes it to `ViewerSink` for display; there is no file operation in Viewer.

Each output has a **`dirty` named channel** whose value is `DirtyStamp { timestamp_unix_ns, revision }`. Subscriptions to a specific node output, and subscriptions to Viewer's input, receive propagated `OutputDirty` events. During export, Writer's output raster begins black; each completed stripe is copied into its preview and triggers an event after the sink accepts it. Cache invalidation currently propagates conservatively to all downstream outputs when a source changes; exact dependency ROI mapping is future work.

All evaluation parameters for a prepared execution are in `PreparedGraph.render` and in node parameters. Runtime `ExecutionContext` controls side effects, and external file adapters are supplied by the host; these are not graph render quality settings.

## Verification on Windows

From the root of the reference editor / ComposeCraft source tree, after extracting this patch **over the previously delivered core split patch**:

```cmd
scripts\build\build.cmd core-check
scripts\build\build.cmd core-test
```

These commands include the new IO, Invert and Exposure crates. The `composecraft-automation` integration test also exercises a five-node PNG pipeline and Viewer progress; run `scripts\build\build.cmd check` to verify the application controller and GUI. No `clean`, `rebuild` or full release GUI build is necessary for this check. Do not run a release build until the two checks pass.

**Verification status at packaging:** Manifest and archive checks only; `rustc`/Cargo are unavailable in the packaging environment. Compilation and integration are not verified. The GUI has a routed pull path for supported PNG/JPEG Reader → optional Invert/Exposure → optional Writer → Viewer chains, while other graph operations still use the legacy path. External OFX kernels, arbitrary output resizing, true streaming file encoding, and non-image channels' evaluation semantics are not part of this stage. Invert and Exposure operate in linear premultiplied RGBA and do not automatically scale a raster from Reader dimensions to Writer dimensions; out-of-source areas are transparent.

## Additional pull kernels: Grade, ColorCorrect and Merge

The registry now includes separate Grade, ColorCorrect and Merge kernels, alongside Invert/Exposure/Pan and the existing I/O and generator kernels. Grade/ColorCorrect are pixel-local and preserve incoming dimensions, alpha processing and named auxiliary channels. Merge is a two-input kernel that pulls independently bounded regions from A and B, composites in linear premultiplied RGBA, and emits a raster of the selected A/B input format. See `docs/progress/2026-11-22-merge-grade-colorcorrect-pull.md` and `docs/raster-info.md`. Rust build/test verification on Windows remains pending.
