# 2026-11-21 — Read decoding cache and GUI repaint isolation

## User feedback

After loading a large source image, GUI interaction, including node dragging, became slow. The Timeline Pin button still displayed an unwanted tooltip, and an unnecessary gap appeared below the Timeline overlay. The user also requested the configuration variable for OFX plugin directories.

## Cause confirmed from source

the legacy GUI update method saves the GUI document every frame. When graph positions changed, the controller's document revision advanced. the legacy preview-update method interpreted this revision as a signal to clear image/thumbnail caches and rerender the selected output. In the render path, `decode_read` opened and decoded the source image again. Thus non-image edits could trigger expensive CPU work on the UI thread.

## Changes

- Separate `Controller::render_revision` from the general revision. Advance it on raster-affecting graph/project changes and history restore, but not on UI layout, name or style changes.
- Base Viewer invalidation on the render revision and stop marking Viewer dirty for non-pixel changes and render-queue informational commands.
- Cache successfully decoded source images using a bounded LRU of `Arc<Frame>` values, keyed by resolved file path, image dimensions, file length and filesystem modification time. Maximum: 192 MiB, four entries. Missing/broken thumbnails do not retry every frame.
- Remove the Pin tooltip, reduce Timeline overlay height and vertical spacing, keeping the thin resizable splitter.
- Document the pre-existing `OFX_PLUGIN_PATH` setting and standard Windows plugin directory.

## Tests and acceptance

Unit tests cover render revision invariance under UI edits, change on pixel edits and decoded-frame reuse. The authoring environment does not have Rust/Cargo; tests and Windows compilation remain unverified.

Acceptance scenarios: load a high-resolution PNG/TIFF/EXR, wait for initial Viewer decode, then drag a node and resize splitters repeatedly. The Viewer should remain unchanged during those interactions. Change a color correction or the frame number and confirm it updates. Close/open the document and confirm Read thumbnails work. Inspect the bottom of Viewer/Timeline in pinned and hover modes. Confirm `OFX_PLUGIN_PATH` is recognized when launching from the same command environment.

## Known limitation

The first large-image decode, image conversion and initial Viewer raster generation still happen synchronously on the GUI thread. A future asynchronous render worker and tiled/proxy rendering are needed to eliminate first-load stalls, especially for EXR and complex OFX graphs. This patch fixes redundant recomputation during layout edits, not all sources of latency.
