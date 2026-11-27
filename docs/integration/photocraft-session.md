# ComposeCraft Composition editor session — PhotoCraft IPC

## Scope and version

The editor-side Composition session is activated by `cc.exe --composition-session` from `%COMPOSECRAFT_HOME%`, with the executable's working directory set to `COMPOSECRAFT_HOME`. The `cc` binary shares all source code with `composecraft` but uses the Windows GUI subsystem. Standard ComposeCraft GUI and JSON-lines CLI continue to work independently.

PhotoCraft owns one local listener and one random token per layer session. ComposeCraft reads `PHC_COMPOSECRAFT_ENDPOINT`, `PHC_COMPOSECRAFT_TOKEN` and `PHC_COMPOSECRAFT_TITLE` from its process environment. On Windows, the supported endpoint is `tcp://127.0.0.1:<ephemeral-port>`; on Unix, `unix://<socket-path>` is preferred. The token must be 64 hexadecimal characters. ComposeCraft sends `hello` first, and PhotoCraft responds with `session.init` containing an optional serialized graph.

## Protected graph

On initialization, ComposeCraft validates or constructs the graph and ensures:

- `PHC_LAYER`: a protected source Reader, with `$PHC_LAYER` as its special path.
- `PHC_RESULT`: a protected Writer connected to the graph's output (or to the Reader for an empty graph).
- `Viewer1`: a Viewer connected to the Writer.

Deletion and operation replacement on the protected Reader/Writer are rejected by the command controller. The Writer's input may be connected to a different node. The default Viewer is not protected. A graph without nodes is accepted as the empty PhotoCraft template. Graph mutations are serialized immediately into `graph.changed` messages with increasing revision numbers; no explicit ComposeCraft project save is required for the session. Closing the GUI does not trigger ComposeCraft's usual unsaved-document dialog for Composition mode; changes still follow the ordinary save lifecycle of the owning PhotoCraft document.

## Progressive raster transport

PhotoCraft streams `reader.strip` messages (a JSON line followed by little-endian RGBA32F) after receiving `reader.request`. Each row has exactly `width * 4` float32 values, with no intermediate image files. ComposeCraft validates payload size, dimensions, token and revision. The main protected Reader feeds a synchronized, bounded stripe source for `composecraft-render`.

The render engine evaluates actual 16-line image regions in a bounded worker batch. As each region completes, ComposeCraft sends `writer.strip` to PhotoCraft. A new graph revision cancels the previous job and restarts the Reader request. Incoming stripes and output stripes with stale revisions are ignored. The ComposeCraft Viewer receives a progressive, downscaled RGBA preview; only its display texture is downsampled, not the Writer's output.

## Current compatibility limitations

This is the first ComposeCraft-side editor bridge. The supported progressive path is for pixel-local Rust nodes (Background, Merge, Grade, ColorCorrect, Exposure, Invert, pass-through, etc.). Active OFX nodes require a real ROI/tile-capable adapter and are rejected rather than returning misleading output. Other `Read` nodes referencing `$PHC_DOC.<layer-name>` are not yet routed to independently identified PhotoCraft source streams: the existing v1 wire header lacks a source identifier. The protected main Reader works. `$PHC_DOCPATH` expands to the PhotoCraft document folder for file Readers when the parent document has been saved; otherwise it returns a path-resolution error.

PhotoCraft's current bridge has no notification for input layer edits or resizes after the initial request. ComposeCraft therefore cannot yet react to such changes without another graph revision; the controller protocol must add `source.changed` and source identifiers. PhotoCraft currently stores received output stripes in a separate session buffer but does **not** yet composite the buffer into a layer's final image. That change belongs in the next PhotoCraft patch. Do not describe integration as complete or fully headless in PhotoCraft until that compositor connection is delivered and tested.

The transport uses a local authenticated connection and rejects oversized headers/payloads. It does not yet support reconnect/restart, full plugin sandboxing, robust per-session resource quotas or multi-source concurrent transfers. No native networking permission beyond loopback is needed.

## Verification

1. On Windows install this ComposeCraft patch and run `scripts\build\build.cmd rebuild` plus `scripts\build\build.cmd test`.
2. Verify `%COMPOSECRAFT_HOME%\target\release\cc.exe` exists after the build.
3. In PhotoCraft apply `photocraft-20261121_1856.zip`, set `COMPOSECRAFT_HOME`, add a Composition FX to a raster layer, and click Open ComposeCraft.
4. Confirm window title `remoting - <photocraft document> . <layer>`, one session per layer, no second ComposeCraft process on reopen and no save confirmation when closing ComposeCraft.
5. Verify the protected Reader/Writer/Viewer graph, a `Background -> Grade -> PHC_RESULT` chain and progressive 16-row output events. Confirm no permanent filesystem images are created for the special Reader/Writer.
6. Confirm ordinary ComposeCraft still opens with only Viewer, Node Graph and Properties; open Python Console / Render Queue manually through the menu.
7. With the OpenFX window open, spin the mouse wheel over the plugin list and verify that the Node Graph behind it does not zoom.

Compilation and integrated runtime testing must be performed on the user's Windows system; the preparation environment does not have Rust/Cargo installed.

## CC-OFX-PULL-R04 update

The progressive session now dispatches its graph evaluation through the shared `PacketExecutor` (via `RenderEngine`); active OFX nodes are no longer rejected for lacking a tile adapter. OFX plugins advertising tiles can request input RoIs through the native host; plugins without tile support render complete images once per node/frame/revision for subsequent stripe reads. The PhotoCraft wire protocol and compositor integration constraints documented above have **not** changed. Validating an installed OFX effect in the IPC session still requires a Windows integration test. Earlier paragraphs describe historical limitations before this revision.
