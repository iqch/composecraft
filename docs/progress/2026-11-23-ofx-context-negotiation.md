# CC-OFX-CONTEXT-NEGOTIATION-R12.8

## Context and motivation

The operator reports that `net.sf.openfx.Card3D` in `Misc.ofx` returns status 4 at `OfxImageEffectActionDescribeInContext`, although some other effects in the same library initialize successfully. `Card3D` belongs to the separate the external OpenFX plug-in source repository; a successful DLL load is not evidence of a compatible descriptor for every effect registered by that DLL. The last absent HWndInteract suite and reference editor native overlays host property may be optional.

## Implementation

After `OfxActionDescribe`, the native host intersects the effect's declared image-effect contexts with its own supported contexts. It tries Filter, General and Generator in priority order. A rejected context is retried only when its `DescribeInContext` returns `kOfxStatErrMissingHostFeature` or `kOfxStatErrUnsupported`; other unexpected failures terminate the action. Before a retry, it releases and resets partially declared input/output clips and parameters, and restores snapshots of the effect descriptor and parameter-set properties taken after `Describe`. It never creates or advertises an unsupported OpenFX suite or graphical interaction feature.

When no compatible context succeeds, the plugin error includes the status of each attempted context and the last unresolved property found on a parameter, clip, parameter set, effect descriptor or host. The last missing property can still be an optional probe; only the failing action/status is conclusive. This is a compatibility correction and diagnostic improvement, not an assertion that all third-party `Card3D` implementations can load or render.

## Verification

Two new native fixtures exercise failure in Filter followed by success in General with correct removal of the Filter clip/parameter, and failure in both contexts with an error naming the parameter and property. The first fixture returns failure on the R12.7 host and succeeds with R12.8. All 16 native OFX fixtures pass GCC with `-Wall -Wextra -Werror`, AddressSanitizer and UndefinedBehaviorSanitizer. Rust compilation and the real Windows `Misc.ofx` were not tested in the authoring environment.

## Windows acceptance

Apply above R12.7, then run `scripts\build\build.cmd check` and `scripts\build\build.cmd test`. Try `Inspect` and `Add` on `net.sf.openfx.Card3D`, then try an effect in `Misc.ofx` that previously loaded. If Card3D still fails, provide the complete new initialization error including `attempted contexts`; it should distinguish an unsupported context from missing features in a particular parameter descriptor. Verify a G'MIC effect still works to catch regressions.
