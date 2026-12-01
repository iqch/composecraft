# R12.15 — OFX optional image-property dimensions

## Evidence

The operator's R12.14 Swirl diagnostic shows a successful `clipGetImage Source` (status 0), followed by successful reads of row bytes, pixel aspect ratio, components, depth, premultiplication, region of definition, bounds, field, identifier and render scale. Four optional transform queries fail with status 3: `OfxPropInverseDistortionFunction`, `OfxPropInverseDistortionFunctionData`, `OfxPropMatrix3x3` dimension and element. The plugin does not request `Output` and returns status 4.

The reference editor OpenFX C++ image wrapper probes optional matrix dimension and uses the count to decide if a transform matrix exists. The host used to write `-1` into the output argument on a missing property and return status 3. A nonzero dimension could be interpreted as a present matrix despite the error status. The plugin then attempts to read the absent matrix and aborts image construction.

## Implementation

`crates/former OFX crate/native/properties.c` writes dimension 0 for an absent property and still returns `kOfxStatErrUnknown`. This is a correction to the output argument of the existing interface; it does not define a fake property or offer a new image capability. `crates/former OFX crate/native/fixture.c` adds the `reference editor.fixture.optional_image_transform` scenario: fetch Source, probe absent inverse distortion and matrix, verify dimension 0, then continue to fetch Output and copy pixels. The Rust test wrapper registers this native fixture, and the GUI revision is updated to `CC-OFX-OPTIONAL-MATRIX-CONTRACT-R12.15`.

The project patch naming convention is now `cc-YYYYMMDD_HHMM.zip` at the operator's request. Previously delivered legacy application patches archives keep their historical names. Source paths inside ZIP files remain unchanged.

## Validation

- GCC C11 `-Wall -Wextra -Werror`, `-fsanitize=address,undefined`, and leak detection: 23/23 native tests pass.
- Regression verification against the previous R12.14 `properties.c`: the newly added optional transform test fails (22/23), as expected.
- Windows Cargo check, GUI runtime and real Arena Swirl DLL execution remain unverified.

## Operator acceptance

Apply this patch over R12.14, run `scripts\build\build.cmd check`, complete the normal Windows build, then reopen the existing Swirl scene and refresh Viewer with Capture OFX enabled. If the image still fails, provide the complete Render error, especially the host suite calls and image property access sequence. A successful native test is not proof that the third-party plug-in renders correctly.
