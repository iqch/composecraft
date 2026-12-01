# CC-OFX-BROWSER-RESIZE-TRACE-R12.10 — 2026-11-23

Base: CC-OFX-BROWSER-HOST-R12.9. Native OpenFX and GUI layout patch; the OFX runtime and graph evaluation model are unchanged.

## Browser resizing

The OpenFX browser previously opened with a 1080×680 default size and allowed child pane height to grow beyond the window's usable space. The default size is now 790×520, with a 500×310 minimum, and the old persisted window identity is replaced to reset oversized remembered bounds. The tree and inspection panel use explicit bounded allocated regions, independently scroll, and share the available width. Extremely large reported available heights are capped, rather than forcing the window to expand with long inspection output. Changing the window size should redistribute the two pane widths while preserving access to Add-by-name, Inspect and search.

## OFX render diagnostics

archived reference release OpenFX Support reads OfxImageEffectPropRenderPlanes with throwOnFailure=false; absence of this optional extension does not establish the cause of Swirl's status 4. No fake multi-plane extension has been added.

OFX image property sets now record missing-property probes against Source and Output on release; after a failed native render, diagnostics include the relevant image probe, and missing clip/effect/parameter properties collected during that render. These are diagnostic observations and may represent optional probes. The existing G'MIC RGBA/full-frame compatibility behavior is unchanged.

## Validation

The native C fixture suite passes 19/19 under GCC -Wall -Wextra -Werror and AddressSanitizer/UndefinedBehaviorSanitizer. A new fixture checks that a missing Source image property is retained after clipReleaseImage. Browser layout has a Rust unit test covering multiple sizes and nonfinite initial available dimensions. Rust compilation, interactive GUI resizing and real Arena Swirl execution on Windows remain unverified.

Windows verification: run scripts\build\build.cmd check and test. Open Window → OpenFX Plugins, resize the floating window horizontally and vertically, Inspect a long result, and verify both panels scroll without enlarging the window. Re-run Checkerboard → Arena Swirl → Viewer with OFX Capture and send the new native render error if status 4 remains.
