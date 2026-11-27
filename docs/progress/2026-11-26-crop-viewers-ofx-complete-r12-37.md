# R12.37 — AniCraft Viewer previews, Crop corner orientation, complete OFX parameter listing

This revision follows CC R12.36 without changing the embedded FX pixel contract or the AniCraft session format.

## Remote Viewer

- The `Img` tab retains the PNG received from AniCraft. A remote session does not expose `AC_RESULT` as a selectable Viewer tab.
- All authored `Viewer` nodes are listed in the Viewer header. Selecting one renders its actual connected graph through a transient copy in which only the protected `AC_LAYER` is sourced from the transferred PNG path. A missing or failing Viewer reports an error instead of modifying the stored document.
- Hovering a raster-output node and holding `V` uses the same transient preview mechanism in remote and normal GUI modes. Releasing `V` restores the prior view. Hovering a Viewer node previews its connected input.
- `Q` requests a fresh AniCraft source PNG; the existing Refresh button still does so. Q does not remap the Node Graph's ordinary V preview. Raster updates trigger the selected remote Viewer to re-render.
- Editing the graph still publishes only the authored graph and settings; transient Viewer nodes and substituted reader paths are never stored.

## Crop controls

A Crop that is selected shows its dashed rectangular outline and both crosshair points, including in a remote FX session. Corner identities remain attached to their screen locations during dragging even if one passes the other horizontally, vertically or both. `x`, `y`, `width`, and `height` are normalized to valid nonnegative bounds. Rebuilding the controls from changed external Crop values resets the two corner endpoints to the canonical initial diagonal.

## OFX parameter completeness

Every declared OpenFX parameter is represented by its name and type in the inspector, even when it has no default value or unknown widget type. A missing default appears as unavailable rather than being silently synthesized and passed to the plugin. Parameters marked hidden by an authored onscreen-controls description remain visible in the inspector with an informational `hidden` label. The JSON controls-description includes every non-page/non-group declared parameter: known types may receive a control hint, and unknown types retain an empty hint. Unknown heterogeneous JSON values are displayed without silently converting them to zero-valued numeric arrays.

## Checks

- `scripts\build\build.cmd check`
- `cargo test -p composecraft crop_corner_ends_keep_their_direction_after_crossing`
- `cargo test -p composecraft remote_viewer_uses_transferred_image_without_mutating_document`
- `cargo test -p composecraft declared_parameters_without_defaults_remain_visible`
- A GUI smoke test in remote mode: `Img`, authored Viewer tabs, hover V preview/release, Q refresh, Crop marker crossing, and an OFX node with unknown/missing-default parameters

Source and archive integrity were checked in the preparation environment; there is no installed Rust compiler here. Windows compilation and live GUI behavior must be confirmed by the operator.
