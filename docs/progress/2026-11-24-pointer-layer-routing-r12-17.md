# Pointer ownership for floating egui windows — R12.17

**Revision:** `CC-OFX-POINTER-LAYER-ROUTING-R12.17`  
**Base:** ComposeCraft R12.16  
**Scope:** main GUI pointer input only; no engine, OFX ABI, plugins, or application-wide event filtering changes

## Report

On R12.16, the user demonstrated a normal-size floating OpenFX Plugins window overlapping the Viewer/Node Graph and reported that the mouse wheel and mouse movement on that window were still changing the Viewer underneath. They explicitly required limiting ownership to the window footprint without globally disabling ViewArea input.

## Source diagnosis

the former Viewer method used the raw `pointer_hover_pos` rectangle check for zoom and middle-button pan. Drawing the OpenFX Browser later in the egui pass does not invalidate raw `InputState` readings made in the underlying `CentralPanel`. Graph used a manual rectangle for one floating window, and global graph shortcuts also used an incomplete rectangle exclusion. The pinned `storytold/egui` revision `e9711ca9b69772f875ae0d1cef1977ff8c16234d` registers a background layer and exposes `Context::layer_id_at(position)` for topmost interactive area hit testing; it also exposes `Ui::layer_id()` and `PointerState::button_pressed`.

## Implementation

- Added a shared region/egui-layer ownership predicate and a small middle-drag state predicate in the earlier GUI source file.
- Both Viewer and Node Graph accept raw wheel/drag input only when their background layer owns the pointer. The result follows the current topmost window, including popups and other floating windows, rather than a hard-coded OpenFX Browser rectangle.
- Middle-button drag begins on a button-down event inside the eligible canvas, continues only while its layer owns the pointer and stops on release or on entering an overlay. A held button from a floating window cannot initiate pan when crossing into a canvas.
- Underlying graph moving ports, node dragging, wire connection and node splice completion are guarded when a higher-layer window is under the pointer. In-progress state is cleared normally when the button is released.
- Removed the browser-specific `ofx_window_rect` bookkeeping and geometric exception. The window's layout, plugin scanning, diagnostics and resizing behavior are not changed.
- Added two unit tests for covered/uncovered layer ownership and middle-button capture semantics.

## Verification

Static source inspection of the changed GUI passed. The pinned egui API signatures were checked against the exact Git revision. The Rust compiler, Windows build environment and the application GUI are unavailable in the authoring environment, so compilation and interactive confirmation are not claimed.

On Windows run `scripts\build\build.cmd check`, the usual GUI build, then:

1. With OpenFX Plugins overlapping the Viewer, scroll and middle-drag over its background and tree. The Viewer zoom/pan must stay unchanged.
2. Move the pointer to uncovered Viewer pixels while the Browser stays open, then zoom and middle-pan. These actions must work normally.
3. Repeat with the Browser overlapping Node Graph; background graph zoom/pan must remain unchanged under the window but work in uncovered graph areas.
4. Start a middle-button hold inside the Browser, move to uncovered canvas pixels before releasing. The background must not inherit the pan gesture.
5. Start a wire connection or node drag in Node Graph, move above a floating dialog and release. The graph must not connect/splice underneath the dialog.
6. Verify Diagnostics, Python Console and other floating windows do not allow the same kind of click-through when positioned over the canvases.
