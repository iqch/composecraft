# ComposeCraft CC-R140 — stable Node Graph statistics across frame transitions

Base: CC-R139 with Craft Compositor CORE-R65 or newer. This change belongs solely to the ComposeCraft GUI; no compositor kernel, CLI, image format, or graph JSON is modified.

## Remaining R139 defect

R139 stores the diagnostics for completed Viewer renders by frame, but the Node Graph renderer looked them up using `timeline_channel.frame()` (the current playhead). During playback or scrubbing, the playhead advances immediately while the new Viewer frame is still rendering. The previously completed image remains visible, yet the statistics of that image vanish because the next frame has not populated the GUI cache. Once rendering finishes, the counters appear again. Thus R139 retained statistics in memory but did not make their *display selection* stable.

## R140 behavior

- Keep the per-frame bounded GUI diagnostic cache.
- Track `node_diagnostics_visible_frame` separately from the Timeline playhead. Update it only when a completed Viewer result contains nonempty diagnostics.
- Draw stats from the tracked completed frame, not from the new playhead until the new image has completed.
- Do not switch the tracked completed frame on a zero-stat result, cancelled render, or while ROI bands are still in progress.
- Clear the tracked frame whenever a new document resets its GUI diagnostic cache.
- Leave the `COMPOSECRAFT_NODE_DIAGNOSTICS=ON` gate, underlying engine counters, playback frame pacing, and Writer behavior unchanged.

## Source changes and tests

- `REVISION`: `CC-R140`.
- `apps/composecraft/src/gui.rs`: completed-frame selection in GUI state; corrected graph overlay lookup; frame-switch regression test; adapted empty-result regression test.
- `docs/progress/2026-12-09-cc-r140-stable-node-diagnostics.md`: this record.

Regression tests in the source:

- `viewer_stability_regressions_r139::empty_intermediate_diagnostics_cannot_erase_last_completed_overlay`
- `viewer_stability_regressions_r139::changing_timeline_frame_does_not_hide_last_completed_diagnostics`

## Verification

The source modification is checked against the exact full CC-R139 GUI file from `cc-R139-20261209_2147.zip` and the complete CC-R137 snapshot. ZIP CRC, expected source paths and revision labels checked. Rust/Cargo and interactive Windows GUI tests cannot be run in this environment; the patch is a candidate for local build and user smoke test. Confirm that diagnostics stay visible when playing from frame 18 to 19 and when rapidly scrubbing several frames, while fresh numbers replace the old only after each finished Viewer image.
