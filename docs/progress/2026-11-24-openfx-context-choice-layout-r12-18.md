# ComposeCraft OpenFX context menu and parameter metadata — R12.18

Base: R12.17. This patch changes only ComposeCraft. All source files are complete replacements, preserving their repository-root paths.

## Node Graph

The right-click empty-canvas menu receives an OpenFX submenu backed by the in-memory catalog last populated by `ofx.scan`. It uses the same `ofx.add` command as the OpenFX Browser. Successful creation leaves the Browser closed; a failure opens Browser with its diagnostic. Rescan and OpenFX Browser commands remain available from that menu. No additional plugin scan occurs merely because the menu is opened.

Input sockets show labels in the graph and tooltips. Single-input nodes default to Source; Merge/Over/Fit two-input nodes use A/B; OpenFX uses the actual input names returned by the plugin description. Older projects without stored names fall back to a generic label. Names are stored as presentation metadata and do not change connection indices or rendered pixels.

## Parameter description

OpenFX Page and Group declarations are layout containers, not editable numeric fields. The Page marker begins a new collapsible section and lasts until the next Page marker. Group provides a nested collapsible section. Explicit `OfxParamPropParent` associates a field with its group; when absent, current fallback groups following fields beginning with the group name. `OfxParamPropPageChild` is extracted for future full OFX page layout negotiation.

Choice options are read directly from the OFX property set during effect description using `OfxParamPropChoiceOption`. The host also exposes the optional display order from `OfxParamPropChoiceOrder` without changing stored integer indices. The dropdown is driven from the parameter descriptor; it does not synthesize choices and does not depend on a user-authored onscreen-controls JSON entry. Values and layout metadata remain serialized in the OFX node; old projects default absent metadata to empty vectors/strings.

The `Load Controls` action refreshes description metadata, with existing parameter values preserved. Page and Group pseudo-parameters are removed from the editable parameter values. Hidden markers continue to hide only UI fields, leaving actual values available to the effect.

## Checks and known limitations

All 24 native fixtures passed under GCC with AddressSanitizer and UndefinedBehaviorSanitizer; native C files compiled with `-Wall -Wextra -Werror`. New coverage tests choice metadata crossing the native host boundary, selected-option display order, explicit group parenting, legacy OFX node deserialization, and OFX input names. The Rust workspace cannot be compiled in this environment; Windows GUI behavior must be verified by the operator.

This release does not claim full support for OpenFX 1.5 StrChoice parameters, arbitrary PageChild grid layouts, or dynamic choice lists updated by a plugin after initial description. These remain separate capabilities. Do not change third-party plugins or upstream code.

Windows acceptance: `scripts\build\build.cmd check`, then normal build. Rescan libraries, right-click empty Node Graph, open OpenFX hierarchy, create Swirl with the Browser remaining hidden on success. Check error-open behavior with a plugin known to fail. Load Controls for an OFX node with Choice/Page/Group descriptors and verify dropdown labels, numeric-index persistence, field grouping and the input labels on sockets. Reopen a saved project and verify metadata and links.
