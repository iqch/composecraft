# CC-R150: compact node controls

Date: 2026-12-11
Base: CC-R149; no changes to Craft Compositor CORE-R77.

## Changes

- `Controls` now presents editable parameters, meaningful parameter/section labels, actions, bindings and connections without long inline prose or duplicate node descriptions.
- Relevant usage instructions are available in the `Node Info` tab, including stroke-center and falloff behavior, pattern settings, channel semantics, data/particle processing and node connection requirements.
- Non-operational captions were removed across built-in nodes, shared pattern, mask and spline editors, and OpenFX parameter metadata rows. User-facing errors and genuine state alerts remain visible.
- Node ID and plugin metadata remain in `Node Info`; plugin path and declared input count are displayed there for OpenFX nodes.
- The Center Node command moved into the parameter card's title bar next to Pin, saving one full row on every Controls panel.
- Writer's output dimensions only appear when Force resolution is enabled; other functional controls remain intact.
- PolyCurve geometry editing remains gated when using a live input curve. This is the same behavior as CC-R149.

## Validation

Static checks verify that all existing editable parameter widgets and setter calls remain, informational text is absent from Controls, node help is available in Node Info, and the R149 velocity-stroke center controls are unchanged. Cargo and Windows interactive runtime tests were not available in this environment.
