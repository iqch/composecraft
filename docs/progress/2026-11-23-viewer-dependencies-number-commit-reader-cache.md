# ComposeCraft: dependency-aware Viewer, committed numeric edits, Reader cache

Revision: **CC-VIEW-DEPS-ENTER-READER-CACHE-R10**. Applies over **CC-OFX-WRITER-SERIAL-R09.3**.

## Viewer invalidation

`Controller::output_dependency_key(output)` serializes only the output node and its upstream graph, its relevant operation/connection fields, and project render settings. Edits to nodes outside this upstream closure do not change the key. The GUI compares the current key with the last displayed key and does not initiate a new Viewer request for independent edits, including ordinary add/remove/connect/parameter changes outside the displayed path. Per-Writer preview revisions still notify the corresponding output as progressive stripes become available. A Writer preview is cancelled on an edit only if its own dependency key changes. Undo/Redo and temporary `V` previews preserve the image when the dependency signature stays the same. Reader thumbnails retain their textures when their source dependencies are unchanged.

This is dependency invalidation for GUI previews; it does not change the global project/document revision or the API's existing global render revision. Other consumers can use `output_dependency_key` and `output_preview_revision` to track one output.

## Numeric fields

Numeric fields in node Properties use a text editor with an in-memory draft. The command is submitted only after Enter. Defocusing without Enter discards the draft. Integer size parameters are clamped to their accepted ranges before the command, and non-finite floating point values are rejected. Numeric OFX scalar and vector parameters follow the same rule. Sliders, checkboxes, color pickers and on-canvas controls still update immediately.

## Reader cache

`composition-io-files::FileSource` shares a process-local decoded raster cache across independent `FileSource` and `PacketExecutor` instances. Up to eight decoded frames are retained with a budget of 256 MiB for cached pixel buffers. Entries are keyed by resolved path and validated using file length and modification time. Cache eviction uses least-recently-used order. A file that exceeds the budget can still be decoded, but is not retained. In-progress executor references can outlive eviction. `FileSource::clear()` explicitly clears the shared cache.

## Checks

Added independent-Viewer graph identity tests, shared-Reader-instance reuse, on-disk file replacement and cache capacity tests. The agent environment lacks Cargo/rustc and cannot compile or run these Rust tests. On Windows run `scripts\build\build.cmd check` and `scripts\build\build.cmd test`, then confirm that edits in a disconnected branch do not restart Viewer or Writer, Enter commits a numeric field once, and repeated refreshes reuse unchanged Reader files.
