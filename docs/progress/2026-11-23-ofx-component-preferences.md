# OFX clip component preference negotiation — R09

- Source revision: `CC-OFX-COMPONENTS-R09`
- Base: `CC-OFX-RENDER-TRACE-R08`
- Report: `Read → eu.gmic.Chessboard → Viewer` fails with `OFX clip Output requested unsupported components 'OfxImageComponentAlpha'` even though the host implements RGBA, RGB and Alpha float32 conversion.

## Root cause

`nfx_clip_define()` initializes `OfxImageEffectPropSupportedComponents` to RGBA. The plugin may request Alpha (or RGB) for its Output clip through `OfxImageEffectActionGetClipPreferences`. `nfx_check_clip_preferences()` previously compared the requested layout with the clip's declared initial list instead of the layouts the host itself supports. Therefore it rejected a valid host-executable request before issuing a render action.

## Implementation

- Keep clip descriptors for initial component preference and native clip properties.
- Validate requested `GetClipPreferences` components against the host's own `OfxImageEffectPropSupportedComponents`, not against the clip's initial descriptor.
- Keep rejecting unknown layouts and pixel depths other than float32. Preserve support for disconnected optional clips with `OfxImageComponentNone`.
- Exercise both Alpha and RGB requests from fixtures whose clip descriptors still list only RGBA; verify packed input and unpacked output pixel values.
- Update the GUI source revision in Diagnostics/title without changing the composition graph or render API.

## Validation

- Baseline native host: existing five C tests passed; the new host-advertised/clip-unadvertised test failed at its render stage with exit code 4.
- Patched native host: six C fixture tests passed under GCC `-Wall -Wextra -Werror`, AddressSanitizer and UndefinedBehaviorSanitizer.
- Rust workspace compilation and actual G'MIC plugin execution were not available in the authoring environment. The operator should run `scripts\build\build.cmd check`, `test`, then retry Chessboard with **Window → Diagnostics… → Capture OFX → Refresh Viewer**.

If output remains empty, capture the full diagnostics trace. With the component preference error removed, the next failing OFX action or output pixel statistics will identify the remaining issue.
