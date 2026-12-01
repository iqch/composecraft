# CC-OFX-PULL-R04 — OFX in the unified pull/ROI engine

Date: 2026-11-22. Base: `CC-VIEW-HOLD-RASTER-R03` (legacy reference source snapshot plus earlier raster and held-viewer patches). Revision: `CC-OFX-PULL-R04`.

## Implemented

- New `composition-node-ofx` registry kernel, full-frame nontiled cache keyed by node, frame and render generation, and direct output ROI rendering for tiled plugins.
- The Rust/C host bridge negotiates output RoD, input RoIs and output render windows using individually dimensioned clip planes, allowing plugins to request an expanded or shifted input region. Clipped input data carries correct physical buffer offsets, row strides and whole-image RoDs.
- OFX `GetClipPreferences` rejects unsupported component/depth formats, and `GetFramesNeeded` rejects temporal requests beyond the current frame rather than supplying incorrect pixels. Source/sink ownership stays with the pull engine.
- `Output` and missing-reference `Placeholder` nodes execute via registered kernels. Writer preview dirty events retain unchanged upstream OFX full-frame caches; true source changes invalidate them.
- the retired automation crate render preview, temporary Viewer, pixel sampling, inspection and render queue all dispatch through the shared registry and `PacketExecutor`.
- `composition-engine` streaming and prepared facade now delegate to `PacketExecutor`, and `composition-core` no longer has a separate evaluator. Active `earlier editor application`, the earlier composition bridge crate and `composecraft-ofx` crates import `composition-core`/`composition-engine` directly. Old wrapper crates are absent from workspace and dependencies; the source patch includes deletion guidance for the now-dead directories.
- `composition-io-files` enables the corresponding image crate codecs for PNG, JPEG, BMP, TIFF, TGA, WebP and EXR. File Writer encodes EXR using float32 and ordinary formats using encoded 8-bit buffers.

## Checks performed

- `gcc -std=c11 -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer ...` built and ran the native OpenFX fixture with exit code zero. It covered gain processing, output RoD, input RoI returned by plugin, tiled output, and buffer stride/bounds handling.
- Updated `scripts/build` core-check/core-test targets to include OFX and the full registered node set; the content fingerprint excludes retired compatibility directories.
- Parsed all workspace Cargo TOML files and the updated Cargo.lock and checked the new workspace member/dependency graph.
- Compared the patch against the supplied assembled R03 source tree to package complete replacements.
- Cannot run `cargo check`, `cargo test`, or Windows GUI/third-party plugin checks because `cargo` and `rustc` are absent here.

## Windows acceptance

Run `scripts\build\build.cmd core-check`, `scripts\build\build.cmd core-test`, `scripts\build\build.cmd check`, then `scripts\build\build.cmd test` and a GUI/PhotoCraft Composition smoke test with a known float RGBA-compatible OFX plugin. Verify both an effect advertising tiles and one without tiles; compare output format with input dimensions and test nonzero origin and Merge selection. Report full diagnostics if compilation or a plugin action fails. A third-party effect may require unimplemented OpenFX extensions.

## Still outside this revision

Long-lived OFX instances, parameter keyframe animation, arbitrary frame fetching, host-managed color-depth conversion, different component families, fielding, optional advanced suites, proper asynchronous abort, plugin isolation/security, and complete OFX 1.5 coverage. Full-scale performance and memory measurements await Windows runtime verification. Existing PhotoCraft IPC protocol limitations remain independent of the graph engine.
