# CC-OFX-ARENA-RENDER-GUARD-R12.5

Base revision: CC-OFX-DESCRIPTOR-ARRAYS-R12.4.

The operator confirmed that `net.fxarena.openfx.Swirl` now initializes and describes successfully, but full-frame rendering fails with `kOfxStatErrMissingHostFeature` (status 4). A separate symptom was a cascade of identical render errors while adjusting the onscreen `amount` parameter.

The supplied archived reference release OFX Support Library's `ImageBase` constructor requires `OfxImagePropUniqueIdentifier` in every image property set, before returning the image to the plug-in. The current ComposeCraft native image suite did not provide that string property. The render host now includes a nonempty source/output image identifier, unique by clip, host instance and render generation, and includes unity `OfxImageEffectPropRenderScale` on the image properties. The generation advances at the start of every native render. This avoids relying on a constant process-wide identifier when image contents can change.

The new `reference editor.fixture.image_contract` fixture mimics the relevant Support Library getters. Against the prior host with `OfxImagePropUniqueIdentifier` absent, it returns status 4; with the new host it succeeds. This is evidence of a real contract violation and its repair. It does not prove that the external `Arena.ofx` binary will render without encountering another missing OFX feature.

The GUI now protects failed Viewer computations by output id, frame and dependency key. It suppresses identical failed attempts while keeping the last successful image. After a failed request, changes to that Viewer's upstream parameters are debounced for 220 ms; successful rendering retains immediate interactive updates. Manual Viewer or Diagnostics Refresh resets the failure gate. Changes to a separate Viewer or frame are not suppressed. Temporary invalidation errors keep their existing retry behavior.

The new native test and the previous 11 fixtures passed under GCC with AddressSanitizer/UndefinedBehaviorSanitizer. Rust toolchain and real third-party Windows OFX binaries were unavailable, so Rust compilation and Arena runtime compatibility are not confirmed. Verify using `scripts\build\build.cmd check`, `scripts\build\build.cmd test`, then `Checkerboard → net.fxarena.openfx.Swirl → Viewer`; change Amount with the onscreen slider and inspect Diagnostics.
