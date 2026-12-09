# ComposeCraft CC-R138 — diagnostics per Viewer job

Base: supplied `cc.R137(1).zip`. Revision: `CC-R138`. Dependency: Craft Compositor CORE-R65 (apply and publish the core separately first).

With `COMPOSECRAFT_NODE_DIAGNOSTICS=ON`, the graph's per-node execution counters previously used a global per-process/per-frame accumulation. Reopening a frame or superseding a Viewer job could inflate totals even when the new image itself needed few evaluations. This made `23×` for 16-row ROI bands and repeat renders impossible to distinguish in the UI.

This revision clears the current frame's **GUI global** counters at the start of each Viewer render job, including ordinary previews, remote previews and Writer previews. The newly displayed counters describe work for that render job rather than the sum of prior Viewer jobs on the same frame. The reset occurs on the worker side, avoiding a clear-before-cancellation race at the GUI submission point. Other concurrently running jobs on the same frame can still add to global counters; the statistics are not isolated per job ID.

Actual elimination of repeat Push/Pull/particle work is implemented in CORE-R65, not in this GUI patch. In the supplied feedback graph, the unchanged `Particle Render` settings contain `fallback_width=1920`, `fallback_height=1080`. Those raster format settings remain the renderer's own explicit parameters and are not part of Push's missing-fallback handling.

No graph/JSON serialization change; no independent `craft-compositor-cli` source modification. Changes are pending Rust/Cargo compilation and Windows GUI verification. Once CORE-R65 is published, refresh ComposeCraft's Cargo Git lock using a local Cargo build/update rather than inventing a Git SHA.
