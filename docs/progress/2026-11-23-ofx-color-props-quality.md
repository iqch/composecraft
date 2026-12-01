# CC-OFX-COLOR-CONTROLS-R12.7

## Baseline and scope

Built on `CC-OFX-SEQUENCE-CONTRACT-R12.6`. Supports a user-authored `"color"` entry in an OFX controls JSON description and reuses the descriptions in the Properties panel rather than leaving Properties as a second, unrelated parameter editor.

## Image effect compatibility

Arena Swirl reaches native Render with a valid RGBA input but reports `kOfxStatErrMissingHostFeature`. The Windows error last mentioned `OfxImageEffectPropRenderQuality`; this is a Vegas extension that is optional in the OpenFX Support implementation and is not proof of the cause. archived reference release supplies it as an empty string and `OfxImageEffectPropRenderQualityDraft` as integer 0. ComposeCraft now supplies those conventional values to Render and declares draft support as disabled. It does not advertise draft rendering, fabricate a suite, or change the G'MIC full-frame compatibility mode. A native fixture verifies the Render quality argument values.

## Verification

The native OpenFX host and fixtures pass GCC AddressSanitizer/UndefinedBehaviorSanitizer checks (14 of 14). Source checks cover the new enum match arms and JSON tests. Rust compilation was not available here and neither the new egui controls nor real Arena.ofx have been run on Windows. In particular, support for `OfxImageEffectPropRenderQuality` does not guarantee Swirl's next Render succeeds.

## Windows tests

Run `scripts\build\build.cmd check` and `scripts\build\build.cmd test`. Select an OFX node with numeric RGB/RGBA parameter values, set `"tint":"color"` for the actual parameter name, and inspect the color picker in Properties and Viewer. Change the color, Shift-drag the onscreen control, save/reopen the project, then check the same value. Verify that malformed JSON is retained and suppresses onscreen gizmos. Finally test `Checkerboard → Arena Swirl → Viewer` with Capture OFX to determine whether the Render return status has changed.
