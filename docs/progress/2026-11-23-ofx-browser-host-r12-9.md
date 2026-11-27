# CC-OFX-BROWSER-HOST-R12.9 — 2026-11-23

Base: `CC-OFX-CONTEXT-NEGOTIATION-R12.8`.

## OpenFX browser

The plugin catalog is presented in two independent columns. The left side contains the existing hierarchical tree and wildcard search; icon-only Previous/Next controls navigate its results. Clicking an effect name invokes the same add command formerly exposed as `Add`. The `Inspect` action still does not change the graph.

The right side shows the most recent creation/inspection outcome and scan warnings in a separate vertical scroll area. It includes the full error text and a Copy action. A large JSON inspection report or native error no longer pushes the search and tree below the visible window. The existing nonmodal floating window and graph input protections remain unchanged.

## Native-host compatibility

Card3D's `camprojection_mode` parameter caused `DescribeInContext` to return status 4 because the declared parameter lacked `OfxParamPropHint`. The standard default is the empty string, now present on all newly defined parameters.

CheckerBoardPlugin's `CreateInstance` may read `OfxImageEffectPropProjectExtent` before a frame is evaluated. Frame/project properties are now initialized immediately before `CreateInstance` rather than only after it. Dimensions come from the requested project extent.

AnaglyphPlugin's `DescribeInContext` returned status 5, `kOfxStatErrUnsupported`. This is distinct from missing-host-feature status 4. The present patch adds a synthetic fixture confirming that the host reports an unsupported context but does not claim to make this particular real plugin compatible. Its real reason still requires either plugin-side diagnostic detail or version-matched source inspection.

## Tests and limitations

Nineteen native C tests pass on Linux using GCC, AddressSanitizer and UndefinedBehaviorSanitizer, including new Card3D parameter-hint and CheckerBoard project-extent fixtures. On R12.8, both new compatibility fixtures fail; on R12.9, both pass. The unsupported-context fixture passes on both revisions by design.

No Rust toolchain or Windows OFX binaries are available in the authoring container. Build/test and live GUI behavior remain to be verified by the operator on Windows. The third-party Card3D, CheckerBoardPlugin and anaglyphPlugin effects have not been proven to load or render successfully.
