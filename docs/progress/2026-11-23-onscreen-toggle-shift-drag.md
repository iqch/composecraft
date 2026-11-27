# 2026-11-23 — OFX toggle layout and Shift+drag

Revision: `CC-ONSCREEN-TOGGLE-DRAG-R12.1`. Base: `CC-RASTER-IO-FORMATS-R12`.

Viewer on-screen toggles (`OnscreenControlKind::Checkbox`, used by OFX JSON `"toggle"`) now display the label at the left edge, the checkbox near the right edge, and the current `On` / `Off` value aligned at the right edge of the same 248×28 row as the slider. No container background or border is drawn around the row; the checkbox outline remains an interactive affordance. This is a Viewer-only change.

With Shift held, dragging anywhere across the toggle row changes the control's normalized GUI position and never calls `graph.set_op`. A normal click still toggles the boolean via the shared command system. Each OFX parameter uses the existing `(NodeId, parameter name)` position map shared with OFX sliders. It survives node reselection during the session, like the existing OFX slider placement, but it is not yet serialized to the project file.

The slider and toggle both use one clamped normalized pointer-delta calculation. Two GUI unit tests cover fractional movement and clamping. No changes to OFX host, node parameter JSON, scene serialization, or raster rendering.

`cargo` and `rustc` were not available in the authoring container. On Windows run `scripts\build\build.cmd check`, `scripts\build\build.cmd test`, then verify that Shift+dragging an OFX `Ignore Alpha` toggle moves the control without toggling it and that clicking normally changes its value.
