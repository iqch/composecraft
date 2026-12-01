# OFX descriptor array contract (R12.4)

Observed: `net.fxarena.openfx.Arc` fails in `OfxActionDescribe` with status 4 and last missing effect property `OfxImageEffectPropSupportedContexts` on R12.3. The supplied archived reference release Support implementation calls `propGetDimension` before appending contexts and pixel depths; Arena's Arc plug-in follows that path. The descriptor's array properties did not exist until first write.

Implemented typed zero-length descriptor properties with correct dimension returns; added defaults for contexts, pixel depths, clip-preference slaves, Choice options, Page children and page order. Resetting the relevant lists leaves them declared; clone retains empty arrays. Added a fixture reproducing the Support library sequence (fails against R12.3). Eleven C fixtures pass with GCC AddressSanitizer and UndefinedBehaviorSanitizer. Only active host/property/parameter files were changed. Rust and real plugin runtime were not tested.

Windows acceptance: build `scripts\build\build.cmd check` and `test`; in OpenFX Plugins test `Inspect` then `Add` for Arena Arc and Morphology. If loading reaches `DescribeInContext` or `CreateInstance` but still fails, report the new full error. Test G'MIC Sierpinski5Triangle and Viewer/Writer again after any native-host changes.
