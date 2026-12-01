# CC-OFX-HOST-PROPERTIES-R12.2 — OFX host capability descriptors

## Report

Windows user reports `eu.cimg.Inpaint` creation failing during `OfxActionLoad` with `kOfxStatErrMissingHostFeature` (status 4). The diagnostic also lists the last suite requested but not offered: `OfxVegasKeyframeSuite v1`.

## Evidence from the supplied archived reference release sources

- `libs/OpenFX/HostSupport/src/ofxhImageEffect.cpp`, around lines 4972–4979, has the Vegas keyframe suite branch disabled with `#if 0`.
- `libs/OpenFX/Support/Library/ofxsImageEffect.cpp`, around line 4742, requests the same suite as optional during `loadAction`.
- `libs/OpenFX/Support/Library/ofxsPropertyValidation.cpp`, around lines 343–375, specifies host properties that its `validateHostProperties` checks during plugin loading.
- `Engine/OfxHost.cpp`, around lines 295–366, populates the host properties used by the reference implementation.

This establishes that the final unavailable Vegas suite is not necessarily why the plugin returned status 4. The original ComposeCraft host omitted several host properties required by the reference OpenFX Support validator.

## Change

The native host now declares the OFX API version 1.4, the app version, supported Filter/General/Generator contexts, frame-rate and fielding capabilities (both false), parameter-animation and custom-interact capabilities (false), and truthful parameter/page limits (128 and 0). Page row/column properties are present with two integer entries. The existing float pixel layouts and G'MIC RGBA compatibility behavior are unchanged. This patch does **not** implement `OfxVegasKeyframeSuite`, parametric parameter editing, animation, custom interact, or other absent suites.

The error message explicitly says that the last unavailable suite request may have been optional and may not have caused the failure.

## Tests and limitations

A native fixture imitates required host-property checks from the supplied OpenFX Support library and makes an optional query for Vegas Keyframe. The pre-patch host fails this fixture; the updated host passes, without implementing the optional suite. Seven existing native OFX tests also pass under GCC with AddressSanitizer and UndefinedBehaviorSanitizer. Rust compilation and loading `CImg.ofx` on Windows have not been performed in the authoring environment.

On Windows, build with `scripts\build\build.cmd check` and `scripts\build\build.cmd test`, then use `Inspect` or `Add` on `eu.cimg.Inpaint`. If loading still fails, preserve its new full error report: another missing extension or plugin-specific check may remain, and the real plugin binary is not part of the supplied archived reference release source archive.
