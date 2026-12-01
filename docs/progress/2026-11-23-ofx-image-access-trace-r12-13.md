# R12.13 — Early Source image access diagnostics for Arena Swirl

## Windows report

ComposeCraft revision: `CC-OFX-BROWSER-COLUMNS-SUITE-TRACE-R12.12`

Effect: `net.fxarena.openfx.Swirl`, native DLL `Arena.ofx`.

Reported sequence: Viewer requests the full 1920 × 1080 region at frame 1; input is populated; Render returns `status 4`; the sole recorded host suite event is `clipGetImage Source=0`. This status equals `kOfxStatOK`. There is no recorded `clipGetImage Output`. The last missing action property is `OfxImageEffectPropRenderPlanes`, which may be an optional query.

## Analysis and scope

Public Swirl sources in external source repository/openfx-arena show the Source image is obtained and inspected before the Output image is obtained and the ImageMagick `swirl` function executes. The OFX C++ support library reads image properties while constructing a Source image wrapper, and might exit early if it detects a mismatch. The available Windows trace does not show which property read, if any, fails. The exact failure is still unknown.

The internal frame is already RGBA float32. Altering bit depth, making up suite responses or reworking ImageMagick is not justified by this trace.

## Implementation

Image-property access tracing is recorded at the Property Suite read call, not at image release. The trace stores the most recent request and most recent non-successful read, with type, index and returned status. On an OFX Render failure, ComposeCraft appends these diagnostics to its existing host-suite call log without changing the render result or advertising any additional capability. `clipReleaseImage`-time aggregation remains as supplementary information.

New native fixture reproduces successful Source acquisition, failed Source property read and Render failure before Output is requested. The fixture checks the exact failure text and ensures Output was not acquired. Existing image-property test now verifies immediate reporting before image release. Rust test registration covers the added native fixture.

## Verification and next step

- Native C fixtures: 22 of 22 successful on Linux GCC with AddressSanitizer, UndefinedBehaviorSanitizer and `-Wall -Wextra -Werror`.
- Windows Rust compiler checks and GUI execution: not run in this environment.
- Real Arena Swirl binary: not run in this environment; the effect is not claimed to work.

On Windows, apply the source patch and run `scripts\build\build.cmd check` and the regular build. With `Capture OFX` enabled, refresh the Swirl Viewer. Report the full failure line, especially `image property failure` and `image last read`. A missing `image property failure` would redirect diagnosis toward valid property values, render-scale/field checks and plugin-side validation rather than a failed property read.
