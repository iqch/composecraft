# ComposeCraft R12.39 — Viewer number shortcuts and thinner overlay outlines

Based on CC R12.38; source changes are limited to `apps/composecraft/src/gui.rs`.

## Changes

- Shortcuts `1`–`9`, `0` while hovering inside the Viewer image area select the first through tenth *authored Viewer nodes*, in graph order, skipping other node types. In an AniCraft remote session they change `remote_selected_viewer` (rather than the regular `viewer_node`) and request a fresh render of that Viewer output. The `Img` tab is not counted as a numbered Viewer. Non-remote sessions still change the regular `viewer_node`.
- The shortcut is ignored if text editing requests keyboard input or if Ctrl, Alt, Shift, or Command is held. The Viewer must be under the pointer.
- Remote layer-frame black/white dashed stroke: `1.0 → 1/3` screen px. Fallback cropped-output stroke: `1.5 → 0.75` screen px. Interactive Crop outline: `1.25 → 0.625` screen px. Rectangles, positions, dash lengths and crosshair point sizes are unchanged.
- Added a regression test for numbered Viewer selection and exclusion of non-Viewer nodes.

## Checks

`cargo test -p composecraft numbered_viewer_shortcuts_skip_nonviewer_nodes_and_preserve_order`

`cargo check -p composecraft`

The patch was statically checked against the source file delivered as R12.38 and was not compiled in the packaging environment. Windows GUI verification is still required.
