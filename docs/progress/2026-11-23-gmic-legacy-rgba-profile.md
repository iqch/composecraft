# OFX G'MIC RGBA full-frame interoperability profile

- Revision: `CC-OFX-GMIC-RGBA-COMPAT-R09.2`
- Base: `CC-OFX-SAFE-NEGOTIATION-R09.1`
- Evidence: The operator reports that `eu.gmic.Sierpinski5Triangle` rendered under the prior evaluator; R09.1 reports `OfxImageComponentAlpha (not declared by the clip)`.

## Source comparison

The original the earlier source archive native host advertised only RGBA float32, had `SupportsTiles=0`, called `Render` with an entire frame, and did not call `GetClipPreferences`. The R09.1 host advertises RGBA/RGB/Alpha, supports tiles and invokes `GetClipPreferences` in output extent, input ROI and render calls. Accepting an unadvertised Alpha request in R09 introduced an output-buffer mismatch risk; the subsequent R09.1 guard protected memory but prevented G'MIC rendering.

## Implementation

Only plugins whose identifiers begin `eu.gmic.` receive an explicitly scoped compatibility contract: host supported components restricted to RGBA, tile support disabled, RGBA checked on every declared clip, and incompatible preference negotiation skipped. No old graph evaluator, OFX fallback renderer or output-format misrepresentation is introduced. All other OFX effects retain strict R09.1 clip preference handling.

## Verification

Native fixture tests exercised the old component paths, ROI, disconnected input, strict rejection of unsupported and unadvertised components, and a new simulated `eu.gmic.Sierpinski5Triangle` effect that would request Alpha if `GetClipPreferences` were invoked. GCC compilation used `-std=c11 -Wall -Wextra -Werror -fsanitize=address,undefined`; all seven fixture tests passed. Rust compilation, Windows GUI and native G'MIC plugin execution were not available. Any Windows process crash requires a native stack to establish fault location.
