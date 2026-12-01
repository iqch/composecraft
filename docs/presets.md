# Node parameter presets — CC R12.32

Preset data is managed by `composecraft-automation::Controller`, and the same commands are available to the GUI, scripting/control, and headless workflows.

## Search and storage

- `COMPOSECRAFT_HOME` identifies the application directory containing `assets`. If unset, the application searches ancestors of the running executable for an `assets` directory. `CC_HOME` is no longer recognized.
- `<COMPOSECRAFT_HOME>/assets` is the primary application asset root. `COMPOSECRAFT_ASSETS` is a semicolon-separated list of additional roots, searched afterwards in order; `CC_ASSETS` is no longer recognized. Icons are looked up in each root's `icons` subdirectory, SVG before PNG.
- Presets are searched in this order: the user's **Documents/.composecraft/presets**, the application's **COMPOSECRAFT_HOME/assets/presets**, then additional roots' **presets** directories. The `COMPOSECRAFT_DOCUMENTS` environment variable may override the user Documents folder for portable installations/tests.
- Each node type has one JSON file; OFX types are distinguished by their full plug-in identifier. File names contain a stable slug and a hash to avoid collisions. Each file contains a version, node type and an array of named presets with parameter-value maps.
- User presets are always written to the user's Documents folder, never into application assets. New presets are listed immediately after saving. `Rescan presets` rereads all configured paths.
- Duplicate names from different sources are displayed with numeric suffixes, preserving search priority. New preset names are suggested uniquely across every available source, case-insensitively.

## GUI

Node Info shows a plain list of named presets; double-click a name to apply it at the current frame. Rescan presets and Save preset remain separate actions. The save dialog prompts for a name and shows a collision-safe suggested name. All parameters are selected initially; Select all and Clear all change the checkbox selection in bulk. At least one parameter must remain selected to save.

## Controller API

- `preset.list` — `{ "id": NODE_ID }`, returns `{ "presets": [...], "warnings": [...] }`.
- `preset.suggest` — `{ "id": NODE_ID, "name": "Desired name" }`, returns `{ "name": "Unique name" }`.
- `preset.save` — `{ "id": NODE_ID, "name": "Desired name", "frame": CURRENT_FRAME, "selected": ["parameter", ...] }`, writes a JSON preset and returns the final name.
- `preset.apply` — `{ "id": NODE_ID, "name": "Stored name", "source": "absolute/file/path", "frame": CURRENT_FRAME }`, applies only the specified parameters; other values remain unchanged.
- `node.keyframe.set` — `{ "id": NODE_ID, "name": "parameter", "frame": CURRENT_FRAME, "value": NEW_VALUE }`, creates or replaces a key.

For a parameter with an existing animation track, applying a preset inserts or replaces the key at the current frame while preserving earlier and later keys. A parameter without an existing track changes the base value, and does not gain an unsolicited animation track. Numeric keyframes interpolate; discrete values hold their preceding key. Node animations are serialized in the project graph and evaluated for the requested frame by the composition engine.

This feature does not yet provide a full graphical curve editor; frame-local preset application works independently of a dope sheet. The current parameter-animation model treats scalar and homogeneous numeric-array values as interpolatable and other values as held. Special handling of size-changing animations and shader uniforms remains future work.
