# CC-OFX-WINDOW-FORMATS-R06 — nonmodal OFX catalog and component negotiation

Source baseline: CC-READER-FIT-R05, assembled from the earlier source archive and successive patches up to `earlier patch from 20261122_2058.zip`.

## Symptoms and causes

- While the OpenFX Plugins window was open, `draw_graph` refused all pan and wheel zoom based on the global `show_ofx` flag. The same flag disabled graph-local U/Y commands. OpenFX window content must own only the pointer inside its own rectangle, not the entire editor. The window remains a movable floating egui window.
- G'MIC OpenFX effects could be created but Viewer displayed `OFX clip Output requires unsupported components`. The native host rejected any clip preference other than float RGBA, even though OpenFX also specifies RGB and Alpha pixel-component layouts.

## Implementation

The GUI stores the current floating OpenFX rectangle, filters graph hover and graph-local keyboard shortcuts only within that rectangle and preserves explicit blockers for other editing dialogs. The same filter protects the graph's V temporary Viewer and X bypass commands from acting behind the plugin window. Once the window closes its bounds are cleared.

The native host advertises RGBA, RGB and Alpha float32 component layouts and checks each clip's advertised supported components. `GetClipPreferences` accepts supported components and updates clip and image properties. Input buffers are packed from the internal RGBA float32 format into RGB or Alpha float32 with matching per-row byte counts before rendering; output buffers are unpacked to the internal RGBA format. RGB output is represented with opaque alpha and Alpha output with zero RGB. For disconnected optional input clips the native host accepts `OfxImageComponentNone`. Unsupported depth or components produce errors containing the precise requested format. OFX action and host structure remain distinct from the graph's `PacketExecutor`.

## Validation

- Native GCC tests the original OFX host self-test, the original OFX tile test, the original OFX components test: all pass with AddressSanitizer and UndefinedBehaviorSanitizer.
- Added a GUI geometry unit test for pointer inside/outside the floating window.
- The pinned Rust GUI fork, Windows Cargo build and installed third-party G'MIC plugins cannot be executed in this environment. Application behavior is not claimed as runtime-verified.

## Acceptance checks (Windows)

1. Rebuild and run the GUI; verify that the title or diagnostics displays `CC-OFX-WINDOW-FORMATS-R06`.
2. Keep OpenFX Plugins open, move the pointer outside it over the Node Graph; mouse-wheel zoom, middle-button pan, R/W/G/C/M and hover-based V/X must continue working. Over the dialog itself, shortcuts must not target underlying graph nodes.
3. Connect Checkerboard → `eu.gmic.Chessboard` → Viewer and inspect the rendered result. Repeat with a G'MIC generator and with an ordinary RGBA plugin. Test Viewer and Write/Output where available.
4. If a plugin still cannot render, capture the exact Viewer status and the plugin identifier. New unsupported-format errors include requested component and pixel-depth names, to distinguish unimplemented capabilities from host regressions.

## Remaining OFX limits

Only RGBA/RGB/Alpha float32 are supported for CPU pixel buffers. 8-bit and 16-bit plugins, custom channel planes, temporal source acquisition, persistent host instance state, OpenFX interact overlays and certain advanced suite features remain unsupported. Successful enumeration of an OFX binary is not proof that every effect works.
