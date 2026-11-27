# R12.14 — OFX image access chronology and exception-safe image lifetime

## Windows observation

ComposeCraft revision `CC-OFX-IMAGE-ACCESS-TRACE-R12.13`; `net.fxarena.openfx.Swirl` in `Arena.ofx` on Windows, frame 1, 1920 × 1080, Source connected to a generated Checkerboard. `clipGetImage Source=0` confirms success. No Output acquisition is recorded. The last image-property request is `Source.OfxPropMatrix3x3 double[0] status=3`; four image-property reads failed. The plug-in's Render returns status 4 (`kOfxStatErrMissingHostFeature`). The last missing Render action property is `OfxImageEffectPropRenderPlanes` (may be optional). The image is RGBA float32 and nonempty.

`status=3` is `kOfxStatErrUnknown`: the named property is absent. The available public OpenFX image-property specifications and OpenFX C++ Support Library `ImageBase` constructor do not identify `OfxPropMatrix3x3` as a required image property. A final unsuccessful read cannot prove which request made the plug-in return status 4. This patch does not manufacture an undocumented extension or advertise it as supported.

## Changes

- The native Property Suite records the first and last unsuccessful read plus an ordered, bounded chronology of image property access (including successful reads). Existing per-call status records are preserved.
- The host includes unavailable Suite name/version when requested during a failed Render, if such a request occurred.
- The host tracks every allocated `clipGetImage` result. Following the Render/EndSequenceRender actions, all image handles not released by the plug-in are reclaimed, including those abandoned by a C++ exception while constructing an image wrapper. The host also cleans up on destruction, ROI and RoD probe completion.
- Rust render-error capacity increased from 1024 to 4096 bytes, to include chronology without truncating the actionable beginning of the native error message.
- The native fixture for a failed Source image-property read deliberately leaves the image un-released, then verifies the host has reclaimed it and that the error includes the chronological record and first failure.

## Verification

22/22 native C fixtures passed locally, compiling with GCC `-std=c11 -Wall -Wextra -Werror -g -O1 -fsanitize=address,undefined` and running with leak detection. No Rust toolchain or Windows DLL execution was available in the authoring environment. A Windows GUI build and a real Swirl Render remain to be checked by the operator.

This version fixes exception-path image leaks and provides sufficient chronological diagnostic evidence for the next OFX compatibility decision; it does not certify Swirl as fixed. The correct next diagnostic is the first failure and the ordered `image access sequence`, not just the most recent optional property probe.
