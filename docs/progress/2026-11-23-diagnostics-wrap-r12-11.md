# CC-DIAGNOSTICS-WRAP-R12.11 — 2026-11-23

## Issue

The floating Diagnostics window expanded after being manually resized because OFX trace entries were drawn using unwrapped, long monospace labels. The vertical-only ScrollArea could scroll down but did not constrain the horizontal intrinsic size of those labels.

## Change

Diagnostics lines are now monospace RichText labels with explicit wrapping. Existing vertical scrolling, automatic scroll-to-bottom, logging, controls, and window dimensions are preserved. No source or binary of ComposeCraft or an OFX plugin was modified.

## OFX follow-up evidence

Arena Swirl source (`Magick/Swirl/Swirl.cpp`) calls `Magick::Image::swirl` through `MagickPluginHelper`. The helper requests Source and Output images as float RGBA and checks bounds, render scale and field. The reported final `OfxImageEffectPropRenderPlanes` read is optional in reference editor OpenFX Support: `inArgs.propGetDimension(..., false)`. The status-4 error cannot therefore be attributed to that read alone. No speculative RenderPlanes workaround was added.

## Verification

Static source assertions and changed-file check passed. Rust toolchain and Windows GUI runtime were not available in the authoring environment. Test with `scripts\build\build.cmd check`, then `scripts\build\build.cmd run` and drag the Diagnostics window smaller while it contains long OFX lines.
