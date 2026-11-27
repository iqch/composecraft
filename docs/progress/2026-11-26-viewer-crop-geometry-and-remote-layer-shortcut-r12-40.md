# R12.40 — Viewer crop geometry and AC_LAYER shortcut

Baseline: ComposeCraft R12.39. No AniCraft code or remoting file schema changes.

## Crop-aware Viewer output

The existing Viewer raster path already cropped pixel data to `raster_info.crop_bounds`, but discarded its original coordinate offset. Overlay geometry consequently used a cropped image's top-left as if it were raster origin (0,0). Also, crop metadata was queried with a separate 1×1 ROI probe; evaluating a Crop with nonzero origin against that small probe could report an invalid crop.

`PacketExecutor::view_pixels_frame_with_info` now returns pixels and the crop metadata from the same complete render request. `io_pipeline::display_with_area` exposes the absolute half-open source area along with the cropped `Frame`. Original `display`, `Controller::render_frame`, `Controller::render_transient_viewer`, and `PacketExecutor::view_pixels_frame` remain available as API-compatible wrappers.

The GUI stores the displayed source area. The Viewer still shows only cropped pixels at the correct crop dimensions; onscreen gizmos and destination-layer boundaries are mapped through the source area's offset, keeping crop positions in the original raster coordinate system. This applies to normal Viewers, remote Viewer tabs and temporary `V` preview. The prior source area is restored when a temporary preview ends. Selecting `Img` clears the crop offset.

## Remote AC_LAYER shortcut

When the pointer is in the View area during an AniCraft effect session, unmodified grave/backtick (`) switches to the already transferred `AC_LAYER` image. It clears the selected remote Viewer and temporary preview without requesting a new PNG. `Q` remains the source fetch shortcut; numeric keys and `V` retain their Viewer behavior. Editable text widgets keep keyboard focus.

## Checks

New regression tests cover cropped versus uncropped display dimensions and source rectangles, comparing copied pixel data against the upstream raster, and source-coordinate alignment of cropped Viewer overlays. Existing temporary Viewer state tests now also preserve the source-area offset.

Run:

```
cargo test -p composecraft-automation viewer_crop_geometry_tests
cargo test -p composecraft cropped_raster_onscreen_coordinates_keep_their_source_origin
cargo test -p composecraft temporary_viewer_connects_without_mutating_real_graph
scripts\build\build.cmd check
scripts\build\build.cmd
```

Windows compile and GUI behavior have not been verified in the packaging environment because Rust/Cargo are absent.
