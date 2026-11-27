# References, output sockets and OpenFX integration

## Project references

`File → Import Reference…` accepts another ComposeCraft JSON project or a standalone serialized graph. Choose a namespace, for example `shotA`. Import copies that graph into the active graph, remaps all internal NodeIds and connections, and exposes the names as `OriginalName:shotA`.

The imported nodes carry `reference` metadata containing the canonical source path, namespace and original source NodeId. Their operations, names, styles and connections can be edited locally, but `graph.remove` rejects deletion of a referenced node. Duplicating a referenced node creates an independent local copy. The reference metadata is serialized in the current JSON project.

On `project.load` or `project.reference.refresh`, the controller checks original source IDs. A missing referenced ID (or missing source file) turns the corresponding local node into a `Placeholder` with the same input slots and output ports. Its primary image output is opaque black. Connected downstream nodes remain connected to the placeholder. The source is not automatically copied from a newer revision: existing local edits take priority. A placeholder can restore its original operator when the source reappears on a later refresh; this does not replace unrelated local edits. Nested projects are not recursively merged.

Command example:

```json
{"method":"project.reference.import","params":{"path":"C:\\assets\\source.json","namespace":"shotA"}}
```

`project.reference.refresh` returns the number of missing referenced nodes. `project.load` reports `missing_references`.

## Multiple outputs

`Node.outputs` is an ordered set of typed output descriptors. Output zero is always the primary `rgba_image` result. Additional outputs can describe images, scalar values, geometry or metadata. The upstream output index is stored per consumer input in `Node.input_outputs`; old graphs without this field default to output zero.

`graph.outputs.set` changes output descriptions. `graph.connect` accepts optional `output` (default `0`). The UI shows additional output sockets and connections use their output indices. The compositor presently evaluates only output zero. Requesting another output is a descriptive error rather than a substitute image. The type model is available for later GPU, auxiliary channel, mask, tracking and agent transports.

## OpenFX discovery (first implementation)

`crates/composecraft-ofx` scans `OFX_PLUGIN_PATH` and standard OFX plugin directories for `.ofx` binaries, then dynamically loads each library to enumerate `OfxGetNumberOfPlugins` and `OfxGetPlugin`. The results include the Image Effect API ID, plugin identifier and version, and installed binary path. `ofx.scan` exposes the inventory through the local command API, and `Layout → OpenFX Plugins…` displays the results. `ofx.add` stores the chosen plugin ID and path as a graph node. The node does not render; evaluation returns an explicit error.

Loading an OFX binary runs native code in the application process. Only scan **trusted** installed plugins. Do not expose OFX loading through unauthenticated remoting or permit arbitrary network-provided library paths. The remoting allowlist deliberately excludes `ofx.scan` and `ofx.add`.

Full rendering support is a separate, substantial workstream: the OFX host must supply property, parameter, image effect, memory, multithreading, messaging and other suites as needed; implement descriptor and instance actions; handle clips, time, regions of definition, image ownership, tiles, color data types, thread safety and plugin lifecycle. Do not claim that plugin enumeration alone makes the application a functioning OFX host.

Official API references: https://openfx.readthedocs.io/en/latest/Reference/ofxCoreAPI.html and https://openfx.readthedocs.io/en/latest/Reference/ofxPackaging.html.

## GUI behavior in this patch

Tab opens the node chooser at the current pointer position. A contextual menu on a node offers implemented node classes: click to append below the node, or hold Ctrl while selecting to replace the node without changing its NodeId or downstream connections. Existing incoming connections are retained by their input index where possible.

File New, Open, Revert, Import and Exit all go through the unsaved-changes confirmation when the project document differs from its last saved state. The application's system-window close event is intercepted using the egui viewport close-cancellation mechanism. Save/Discard/Cancel are explicit choices; a cancelled Save As leaves the action pending.

The vertical Properties divider remains visible as a small clickable recovery handle even when Properties or the workspace is collapsed. Hovering the frame ruler highlights the candidate frame number and the play controls are centered.

## Verification

On Windows, build and run:

```cmd
scripts\build\build.cmd rebuild
scripts\build\build.cmd test
scripts\build\build.cmd run
```

Test a reference import from another JSON project, save/reopen, remove a source node in the referenced file and reopen the dependent project. Try deleting a reference node (must fail), replacing a node from its context menu, making a two-output node through `graph.outputs.set`, undo/redo, and an OFX scan with a trusted installed plugin. No compile or runtime verification has been performed in the patch-authoring environment.

## 2026-11-21: CPU Image Effect host

`composecraft-ofx` now has a working native OFX host ABI for basic float-RGBA image effects; the earlier discovery-only status above describes the previous revision. `compositor-core` delegates OFX execution through an injected external-effect processor rather than linking the plugin loader. See [docs/ofx-host.md](ofx-host.md) for current suites, example commands, regression tests, ownership, unsupported features and safety requirements.
