# 2026-11-21 — Viewer and Node Graph interaction

## Goal

Continue the original-reference editor interaction pass using the supplied archived reference release sources and `Documentation/source/guide/_images/interface_full_02.jpg` as a reference. Maintain the PhotoCraft-compatible pinned egui fork and current command-controller boundaries.

## Changes

- Move the node-category toolbar to a narrow left-side workspace column.
- Display image content in the Viewer at the correct source aspect ratio. Add Fit and explicit zoom percentages, wheel zoom, middle-drag pan and frame dimensions.
- Generate Viewer textures from source frames with a 2048-pixel maximum dimension while leaving the full-size compositor render unchanged.
- Add a Properties Controls / Node Info tab pair with actual information from the selected graph node.
- Add output-to-input drag-to-connect on the Node Graph, retaining the two-click connection behavior. Release outside a destination to cancel a dragged wire.
- Add a right-click empty-graph creation menu and Frame All command.
- Keep the last `GuiOptions` / `NativeOptions` fix and the fork-specific `Context::egui_wants_keyboard_input` call in place.

## Boundaries

No changes to compositor-core, render queue, remote transport, or agent command API. This patch changes only GUI code and documentation. There is no claim of native Qt docking or OFX parameter parity.

## Validation

Static integrity checks and archive path checks were performed in the agent environment. Rust and Cargo are not installed in that environment, so Windows compilation and graphical interaction tests remain for the operator.

## Recommended smoke test

Run `scripts\build\build.cmd check`, then `scripts\build\build.cmd` and `scripts\build\build.cmd run`. Verify Viewer Fit/100% on a non-16:9 image, mouse-wheel zoom, middle pan, Node Graph wire drag and click-click connection, background context menu, draggable splitters, Properties Controls/Node Info, the existing keyboard shortcuts and remote toggle.
