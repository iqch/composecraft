# CC-OFX-ARENA-COMPAT-R12.3 — OpenFX Arena integration

## Operator report

`net.fxarena.openfx.Morphology` node creation fails inside `OfxActionDescribe` with status 4 (`kOfxStatErrMissingHostFeature`); last unavailable suite request is `OfxHWndInteractSuite v1`.

## Source analysis

The user supplied the 269-file `openfxarena.zip` snapshot. The `Magick/Morphology/Morphology.cpp` factory describes General/Filter contexts, float support, non-tile rendering and non-frame-threaded behavior. The supplied archived reference release OpenFX Support C++ implementation requests the Windows HWnd interact extension as optional. Its effect descriptor validation checks a set of standard default properties before calling each plugin factory's `describe` method. The reported optional suite alone does not identify the missing host feature.

## Implemented

- Populate standard default OFX effect-descriptor properties, including labels, grouping, render-thread safety, single-instance and host frame threading, overlay interact V1 pointer, temporal access, field rendering, default tiles and multi-resolution.
- Supply a complete `OfxMessageSuiteV2` with persistent and clear operations, preserving V1 callbacks and logging the formatted message.
- Make serial `MultiThreadSuite` call all requested callback indices rather than invoking only index zero.
- Capture and expose the most recent failed host/effect property access in a plugin-initialization failure, with a warning about optional probes.
- Add two self-contained fixture tests, one for descriptor properties/MessageV2/multiThread and the other for the failure diagnostic; preserve all earlier tests.

## Verification

Native host compiled with GCC (`-std=gnu11 -Wall -Wextra -Werror`) and executed 10 of 10 C fixtures under AddressSanitizer and UndefinedBehaviorSanitizer. Rust Cargo/rustc and the operator's Windows Arena DLL were unavailable. The actual Morphology failure may persist if an additional required feature is missing; in that case the new error report should identify a property request when the error follows an unknown property lookup.

## Compatibility boundary

No GPL source from Arena was copied into the independently authored host. No fake `OfxHWndInteractSuite` or Vegas suite is exposed. Existing G’MIC RGBA/full-frame behavior is unchanged. The operator should build and test `net.fxarena.openfx.Morphology` in the Windows installation and report the new complete error if any.
