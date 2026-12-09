# ComposeCraft CC-R139 — Viewer playback and diagnostic overlay stability

Base: CC-R138; requires the existing Craft Compositor CORE-R65+ APIs. This is a ComposeCraft-only source delta.

## Fixes

1. Remove the transient `Rendering…` text from the Viewer toolbar. The toolbar no longer shifts its buttons during short jobs. When the Viewer canvas is hovered during an active render, show the progress cursor; Escape cancels the local Viewer request and leaves the last completed image visible. Refresh, a new timeline frame, or a new playback action makes rendering eligible again.
2. Persist per-frame node execution diagnostics from **completed Viewer results** in a bounded GUI cache (32 frame slots). Starting a new asynchronous job clears the engine counters but does not clear the visible completed statistics. A completed result with no diagnostics does not erase the last snapshot for the same frame. Loading a different document clears the cache.
3. While playing forward or backward, use a complete preview snapshot even when the Viewer is downstream of a Write node. Avoid the progressive-Writer band timing path during playback; advance only after the current Viewer render has completed. Normal idle Writer previews remain progressive, and do not write files during this preview.
4. Retain existing `COMPOSECRAFT_NODE_DIAGNOSTICS=ON` gate; no changes to project JSON, Rust compositor, CLI, or engine diagnostic contracts.

## Regression checks in source

- `viewer_stability_regressions_r139::playback_uses_completed_snapshot_even_when_writer_is_connected`
- `viewer_stability_regressions_r139::empty_intermediate_diagnostics_cannot_erase_last_completed_overlay`

## Changed files

- `REVISION`
- `apps/composecraft/src/gui.rs`
- `docs/progress/2026-12-09-cc-r139-viewer-playback-stability.md`

## Verification

Source baseline and ZIP CRC have been checked. No Rust/Cargo compiler is available in this environment; tests, release compilation, and Windows interaction were **not run**. The build must be validated locally against the published Craft Compositor revision used by the project.
