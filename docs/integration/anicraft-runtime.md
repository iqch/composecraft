# Embedding ComposeCraft in AniCraft — R12.21

`crates/composecraft-runtime` is the new GUI-independent public Rust entry point:

- `composecraft_runtime::template(width, height)` prepares a serializable editor
  graph containing one `AC_LAYER` Reader and one `AC_RESULT` Writer.
- `composecraft_runtime::validate_script(&json)` checks that the two memory
  boundaries are unique, connected, and the writer is the graph output.
- `composecraft_runtime::render(&json, width, height, frame, premul_rgba)`
  evaluates locally using `composition-engine::render_prepared_pull` with an
  `ExternalSource` exposing the AniCraft-owned input frame. It returns a new
  RGBA32F buffer, preserving HDR/alpha values. It includes OpenFX via the
  engine's standard `NodeRegistry::builtin()`.

`composecraft --anicraft-effect-file FILE --anicraft-effect-raster FRAME.png --anicraft-effect-title LABEL` is an
independent *editor process*, not another rendering engine. It loads a normal
ComposeCraft JSON project, locks the boundary nodes, and publishes the full JSON
script (graph, editor layout, render settings). The file is written atomically.
Semantic graph/settings changes publish immediately; position-only changes are
persisted on close. Only the source preview PNG and its visible layer bounds metadata cross to the editor process. The embedded RGBA32F execution buffers stay in AniCraft. Each file is owned by one host FX instance; the editor never writes
raster output for AniCraft.

The existing PhotoCraft IPC mode is untouched. This first step uses a local
script file as the control channel. The runtime library can be embedded by other
Rust applications; a C ABI or other language bindings have not been added.

Native compilation, execution with production OpenFX DLLs, and interactive GUI
verification are still required on Windows.

## R12.34 / AniCraft AC-FX-R11 viewer overlays and thumbnail exchange

The remote editor thumbnails the reserved `AC_LAYER` input from the same PNG as the Viewer and also generates regular file Reader thumbnails independently. The host places `FRAME.bounds.json` beside `FRAME.png` with `{"canvas":[width,height],"bounds":[left,top,right,bottom]}` in full-canvas integer pixels. The `bounds` rectangle encloses nontransparent source-layer pixels after preceding FX (not all future output of the edited graph), with exclusive right/bottom edges. ComposeCraft polls the sidecar when checking the source raster, including after V requests, and draws this destination rectangle as a thinner black/white dash; the former Crop-output outline is hidden while bounds metadata exists. Empty `[0,0,0,0]` metadata suppresses both outlines. Older AniCraft versions without this sidecar continue to show the Crop-output outline. Session files are removed by AniCraft when the editor closes.


## R12.36 — Stage-coordinate embedded output

`AC_RESULT` has the destination Stage canvas, but upstream branches retain their own native pixel dimensions. The embedded runtime inserts a temporary Unscaled Fit adapter with top-left anchoring and a transparent border, preserving pixel coordinates. It never applies a hidden scale or changes the saved node graph. For example, a 768×768 upstream result on a 1280×720 Stage covers only pixel coordinates `[0,768) × [0,720)`; outside that footprint is transparent. Crops retain their original pixel coordinates. To resize a source intentionally, use an explicit Fit node. Merge output size continues to depend on the authored A/B format source selection.

AniCraft R15 sends `canvas`, `layer_bounds`, and `content_bounds` in its companion `.bounds.json`; `layer_bounds` is the full layer surface in Stage pixel coordinates, not the alpha bounding box. The legacy `bounds` key mirrors `layer_bounds` for backward compatibility. ComposeCraft displays `layer_bounds`, falling back to `bounds` for older hosts. Content bounds do not clip the image.

## R12.37 — remote Viewer and source refresh

The remote editor displays `Img` as the source PNG. Selecting a saved Viewer node shows its connected graph output via a temporary render graph whose AC_LAYER reader points to the already transferred PNG. This path does not update the authored JSON. Press Q to request a refreshed PNG from AniCraft; press and hold V over a node in Node Graph for a temporary downstream preview. No AniCraft host protocol change is required. The Crop outline is visible even when `layer_bounds` is present, and its corner handles retain their diagonal orientation for the duration of an onscreen editing gesture.
