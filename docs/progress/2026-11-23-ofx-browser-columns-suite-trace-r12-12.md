# OpenFX Browser layout and render-call trace — R12.12

## User feedback

The operator specifically reported that the **OpenFX Plugins** floating window grew back to screen width after shrinking. Diagnostics was behaving normally. The earlier R12.11 hypothesis targeted the wrong window; its change should not be considered a fix for the Browser.

## Layout

The former browser laid out two explicit-width child UIs and a separator inside a horizontal UI. Its `panel_dimensions` allocated nearly all available width to the children and omitted actual horizontal spacing, allowing its intrinsic minimum size to exceed the manually selected window width on successive frames. R12.12 replaces this arrangement with `ui.columns(2, ...)`, which subdivides the existing content rectangle rather than contributing new width. It retains independent tree and inspector scrolling, wraps inspector detail and warning text, and uses a new window ID to avoid restoring oversized egui state. The split is now 50/50 rather than 54/46.

## OFX path

`composition-core::Frame` and the native OFX boundary were already RGBA with four `f32` samples per pixel, so no full-graph pixel-type migration was made. The native host now captures a bounded sequence of calls to `clipGetImage`, `clipReleaseImage`, `clipGetRegionOfDefinition`, `paramGetValue` and `paramGetValueAtTime` in the Render error. A render status of 4 with all observed suite calls returning 0 would indicate that the OFX plugin or its helper chose to fail, rather than proof that the last missing optional property caused the error. A suite call with a nonzero return is a concrete target for follow-up.

This tracing does not itself fix Arena Swirl. The real Arena DLL and its ImageMagick dependencies are not available in the authoring environment. It is also not a basis for implementing host-specific workarounds.

## Verification

- GCC compilation: `-std=c11 -Wall -Wextra -Werror -fsanitize=address,undefined` succeeded.
- Native fixture tests: 21/21 passed, including a new simulated `Render` failure with status 4 after valid Source/Output image requests and parameter reads.
- No Rust toolchain was available here; Cargo compilation and the Windows egui window-resize check remain to be performed.
- Windows operator check: build with `scripts\build\build.cmd check`, then confirm that OpenFX Plugins remains at a manually reduced width; enable Capture OFX, refresh Swirl, and inspect `host suite calls` in the resulting Render error.
