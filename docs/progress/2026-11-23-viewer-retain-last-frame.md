# Viewer: retaining the last valid image

Revision: `CC-VIEWER-PAN-UI-R10.2` (consolidated Viewer and Pan patch). Base: `CC-VIEW-DEPS-ENTER-READER-CACHE-R10.1`.

## Behavior

The Viewer retains its last successfully displayed texture and raster dimensions until a complete render result is available. In particular, a temporarily invalidated pull request, a failed request, an output with no raster data, or a missing graph output does not replace an existing image with the empty-state prompt.

When an evaluation reports `render invalidated` or `preview invalidated`, GUI retains the previous image and schedules a retry after 80 ms; it does not erase the texture. Successful render clears a stale Viewer error in the status line. On-screen controls and navigation continue to use the displayed image dimensions while a replacement render is pending.

Writer starts with an internal black progress buffer. This is not an authored raster: `PacketExecutor::has_writer_preview_data()` reports true only after the first stripe has been committed. `Controller::viewer_has_writer_preview_data()` checks the active Writer, requested frame and dependency signature. A Writer frame is presented only if completed data was already present when the GUI requested the frame. This avoids the race in which the first stripe arrives between capturing an all-black placeholder and inspecting Writer progress. Completed strips continue to trigger dirty events and progressive Viewer updates.

The first Viewer in a new project still displays its usual prompt when there has never been a successful image. Other project actions and selection changes retain the last good image until a new raster can be presented.

## Checks

Extended Writer preview tests in `composition-engine` to verify that completed pixels, rather than initial black placeholder data, determine preview readiness. Extended the retired automation crate preview integration tests to verify writer readiness by frame and a non-Writer output. Updated two existing temporary Viewer tests to pass the current string dependency-key argument.

Windows validation: test the chain `Read → Pan / OFX → Merge → Write → Viewer` while dragging a Pan gizmo and changing connected node parameters. The previously displayed image should remain visible during cancellation, incomplete Writer output, and transient evaluation errors, then be replaced by new results without a black Viewer prompt. Also verify switching outputs, the held `V` preview and a Viewer that never had an input.

Static source and ZIP checks were performed in the patch-authoring environment; Cargo/rustc are unavailable there, so the Rust build and runtime GUI behavior remain unverified.
