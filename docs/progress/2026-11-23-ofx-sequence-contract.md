# CC-OFX-SEQUENCE-CONTRACT-R12.6

## Symptom

`net.fxarena.openfx.Swirl` loads and provides output extent, but the first attempt to render returns status 4 despite valid source RGBA samples. R12.5 prevented repeated failed requests without resolving this error.

## Verified cause in the host contract

The supplied archived reference release OpenFX Support library `libs/OpenFX/Support/Library/ofxsImageEffect.cpp` reads `kOfxPropIsInteractive` as a mandatory property in both sequence action handlers (`beginSequenceRenderAction` and `endSequenceRenderAction`). The previous native host did not provide this property in sequence arguments, so a plugin built with OpenFX Support could return `kOfxStatErrMissingHostFeature` from `OfxImageEffectActionBeginSequenceRender`, before pixel rendering begins.

The old native host reported both this failure and a real Render failure as `OFX render returned status N`, making the stage indistinguishable in Diagnostics.

## Implementation

The same sequence properties are provided to both actions: `kOfxPropIsInteractive=0`, `kOfxImageEffectPropSequentialRenderStatus=0`, `kOfxImageEffectPropInteractiveRenderStatus=0`, plus the existing frame range, step, and scale. Native errors now identify `BeginSequenceRender`, `Render`, or `EndSequenceRender` separately, and include any last missing action property or persistent plugin message as a clue, not as proof of the root cause.

## Verification

A native OFX fixture reads these properties in both sequence actions. With the R12.5 host, it fails (exit 3); with the R12.6 host, it succeeds. A second fixture forces failure in BeginSequenceRender and checks that the exact action is reported. All 14 C fixtures pass under GCC with AddressSanitizer and UndefinedBehaviorSanitizer. Rust/Cargo and genuine third-party Arena binary execution remain unverified.

## Windows acceptance

Run `scripts\build\build.cmd check` and `scripts\build\build.cmd test`. Then refresh `Checkerboard → net.fxarena.openfx.Swirl → Viewer` with Capture OFX enabled. If the plugin still fails, copy the new stage-specific native error. Do not assume G'MIC or other plug-ins are thread safe based on this change; the R09.3 synchronization remains in place.
