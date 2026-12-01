# CC R12.32 — assets, presets, OFX startup, cropped Pan/Merge

Base: CC R12.31 from the supplied `cc.050.zip` plus the three source-patch archives R12.29–R12.31. AniCraft is unchanged.

- `COMPOSECRAFT_HOME`, `COMPOSECRAFT_ASSETS`, and local icon search are routed through a common asset directory resolver, keeping `CC_HOME` and `CC_ASSETS` compatibility aliases.
- OFX plug-ins are scanned on GUI startup. The existing `ofx.add` command loads the native effect description, parameter layout and defaults automatically at node creation. Scan success does not imply the plug-in is render-compatible.
- Each node type gets named parameter presets in JSON, one file per type, stored in user/Documents/.composecraft/presets or asset roots. Node Info supports rescan/apply/save with name collision resolution and a checkbox dialog.
- Preset actions run through the shared Controller. Parameter animation is serialized with the node and evaluated by the pull engine at the requested frame. Preset application modifies only specified fields and preserves or adds frame keys when a track exists.
- Pan masks bilinear samples outside upstream Crop and maps the valid rectangle through zoom and translation. Merge masks both inputs outside their crop bounds and publishes the bounding union, with the source B crop used exclusively when `mix=0`. Both preserve the output canvas size. Merge probes a 1×1 input tile for metadata when a requested ROI does not overlap that input, avoiding tile-dependent extent changes. An explicit empty crop extent remains unsupported; transparent pixels are still emitted when the valid area is empty.
- Shadertoy GLSL and a possible native WGSL GPU node are discussed in `docs/shaders.md`. No native shader-execution backend is claimed in this patch.

## Validation

Pan and Merge include unit tests of crop masking and transformed extents plus kernel-level mock upstream tests. `node.keyframe.set` checks the typed operation with its proposed key, rejecting malformed values before committing them.

The source change set was compared against a reconstructed CC R12.31 baseline, and Python-based source/ZIP checks were performed. Rust/Cargo is unavailable in the authoring environment; compile, test and Windows runtime status are therefore unverified. The operator previously confirmed CC R12.30 and AC-FX-R10 compiled, but this does not validate R12.32. Windows builds should resolve all errors and warnings before the patch is accepted as complete.

Suggested checks:

- `scripts\\build\\build.cmd check` and ordinary GUI build.
- `cargo test -p composition-node-pan -p composition-node-merge -p composition-core -p former automation crate`.
- Test `Read → Crop → Pan → Merge → Viewer/Write`, with positive/negative Pan shifts and differing input crop rectangles, including `mix=0`.
- Verify OFX catalog after startup; add an OFX node and inspect the initial parameter values.
- Save a preset with all, then only some parameters; use the collision suffix, rescan and apply on a keyed and an unkeyed parameter at different frames.
