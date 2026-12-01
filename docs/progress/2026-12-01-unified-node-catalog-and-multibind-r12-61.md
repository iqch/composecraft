# ComposeCraft R12.61 — unified creation catalog and multi-component bindings

Candidate patch based on R12.60. Compile/runtime validation pending.

- All local node creation lists in the graph right-click menu, a selected-node menu, Tab search, and tool palette consume `CREATE_NODE_TYPES` in `apps/composecraft/src/gui.rs`. The OFX browser remains an independent plugin discovery list.
- The PolyCurve node displays two input ports when the updated Craft Compositor is used: Source and Raster. Existing saved GUI port layouts are enlarged conservatively.
- Binding overlays parse comma-separated references and a bare node name, including context references.
- The inspector explains comma list bindings and bare-node component discovery. RGB/RGBA provider-component names are `red/green/blue/alpha` or `r/g/b/a`.
- This GUI patch requires Craft Compositor CORE-R24 simultaneously. Do not use against an older one-port core for final verification.

Validation: `scripts/build/build.cmd check`, `scripts/build/build.cmd test`, then GUI creation menus/Tab/ports/inspector. No Cargo toolchain was available when packaging.
