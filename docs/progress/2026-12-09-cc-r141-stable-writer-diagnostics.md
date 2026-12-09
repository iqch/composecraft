# ComposeCraft CC-R141 — completed Writer statistics survive Viewer cache reads

Date: 2026-12-09 (Europe/Chisinau). Baseline: CC-R140, Craft Compositor CORE-R65 or newer. No Craft Compositor change.

## Regression

CC-R138 cleared the engine’s per-frame diagnostics every time a Viewer job was submitted, including inexpensive reads from an already-cached live Writer preview. While playing, the Viewer used a detached, full-frame snapshot and the diagnostics looked complete. Stopping Play returned to the live Writer preview. That cheap path cleared the completed node statistics and replaced the GUI’s latest completed frame overlay with a map containing only cache hits such as `Write: 0 executions, cache 1`. CC-R139/CC-R140 protected against empty maps and playhead changes, but a nonempty cache-only map still replaced the statistics.

## Changes

1. `crates/composecraft-automation/src/lib.rs`: clear the global frame counters only at the start of the actual Writer preview worker, after acquiring the writer’s exclusive gate. Do not clear them when Viewer merely reads cached preview pixels. Expose `viewer_writer_preview_completed(output, frame)` to check the correct writer, frame, dependency key, finished task, and absence of errors.
2. `apps/composecraft/src/gui.rs`: leave the counters untouched in live-Writer Viewer read jobs. Commit collected Writer statistics only when the underlying Writer preview is complete. For snapshot and other Viewer jobs, continue collecting after the completed image is accepted.
3. Never replace the last completed overlay with a cache-only diagnostics map where all nodes report zero executions. Retain the previous frame’s completed statistics during pending/cancelled/cached-only reads.
4. Preserve the previous GUI result until a new completed image with substantive statistics is available. The diagnostic display is unchanged in format and is still opt-in with `COMPOSECRAFT_NODE_DIAGNOSTICS=ON`.

## Tests added/extended

- `viewer_stability_regressions_r139::cached_writer_read_cannot_replace_completed_node_statistics`
- `viewer_stability_regressions_r139::cached_writer_of_next_frame_keeps_last_finished_frame_visible`
- Existing `preview_write_pipeline_tests::viewer_drives_writer_preview_without_creating_a_file` now asserts completed/unfinished Writer preview state for the correct source and frame.

## Verification

Full replacement source files have been checked against CC-R140, archive CRC verified and baseline + patch files inspected. No Windows GUI test or Cargo compile/test was possible in this environment; the user must run their normal Windows build and confirm diagnostics after Play->Stop and after a non-playing single-frame render.
