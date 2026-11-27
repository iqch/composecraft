# R12.48 — published shared rendering library

ComposeCraft consumes the public [craft-compositor](https://github.com/iqch/craft-compositor) Git repository on `main`, as does AniCraft AC-FX-R19. The independently tested baseline is CORE-R06. Ordinary application build, check and test commands do not require a local engine checkout. Cargo records the resolved commit in each application's Cargo.lock; verify the two commits match, and commit the updated lockfiles. To upgrade both applications deliberately, update their shared Git dependency together or use the engine's `scripts/bind-consumers.py` to pin both to the same verified SHA. The `core-check` and `core-test` convenience commands are for a separate, explicitly available engine checkout (`CRAFT_COMPOSITOR_HOME`), not for building the application. Rendering changes belong only in craft-compositor. No rendering algorithms, graph formats or protocols changed in this patch. The actual Git HEAD and application compilation could not be verified in the patch-authoring environment.

# Historical R12.47 — external rendering library

The sole implementation of the composition graph, kernels, packet executor, file I/O, OFX host and shared runtime now lives in the independent **craft-compositor** repository (CORE-R01). ComposeCraft is a library consumer, just like AniCraft. The standalone Viewer/Writer pipeline and its settings have also moved into the runtime; the Controller reexports settings and calls that library. UI, presets, command registry and PhotoCraft IPC remain here. At R12.47 the extracted engine initially used a sibling local dependency; R12.48 replaced that dependency with the published Git source. Use the engine's `scripts/bind-consumers.py` to pin both hosts to the same Git revision; update lockfiles through Cargo. Use `scripts\build\build.cmd core-test` against the engine checkout, not the app workspace. Do not edit the old extracted directories. Run the engine's guarded cleanup script after verifying the migration.

This patch does not alter rendering math or graph JSON. Rust compilation and dependency resolution have not been performed in the patch-authoring environment.

# ComposeCraft architecture

## Independent graph preparation and execution

ComposeCraft is the user-facing graphical editor for an independent Rust composition engine. The first portable implementation lives in two Cargo crates in this repository; their crate names will remain stable when they become independently distributable:

```text
JSON project / future format adapters
               |
               v
  composition-core::GraphInputAdapter
               |
               v
 composition-core::PreparedGraph
   graph + render + optional ui metadata
               |
               v
 composition-engine::RenderEngine
   RegionSource  ->  workers / stripes  ->  RenderEvent
               |
               v
     GUI Viewer / headless sink / host application
```

`composition-core` defines the model and graph data. Pixel execution belongs exclusively to `composition-engine::PacketExecutor` and registered kernels. It validates the graph and all known render parameters, and can normalize legacy project JSON or an explicit standalone script. New adapter formats must produce this representation instead of teaching the execution engine about JSON, files, USD or host documents. Render width/height, output node, frame/range, frame rate, stripe size and worker count are properties of `PreparedGraph::render`; execution APIs do not need separate copies of these settings.

`composition-engine` owns per-region scheduling, progressive events, bounded worker batches and cancellation. It accepts a prepared graph and a `RegionSource` to access incoming pixels, then emits an image through a callback/event stream or a synchronous headless renderer. It must not depend on egui, filesystem permissions, Python or the Natron/PhotoCraft GUI process. External input bytes and destination file paths are host responsibilities, not graph execution parameters.

As of `CC-OFX-PULL-R04`, the original `compositor-core`, `composecraft-core` and `composecraft-render` compatibility crates have been removed from the active workspace and all executable targets use `composition-core` and `composition-engine` directly. Graph processing runs only through `PacketExecutor` and registered node kernels.

## ComposeCraft GUI (cgui)

`apps/composecraft` retains its historical filenames, binary names and Cargo package name during this migration. Its visible name is **ComposeCraft GUI**. The GUI, Python host and CLI operate on a shared `composecraft-automation::Controller`, which maintains graph and document UI state through validated commands. Editing positions, connector anchors and docking preferences persists in the `ui` data; the engine ignores those details.

The GUI can submit a graph for in-process calculation, monitor the output, and invoke headless CLI rendering. The standalone Viewer and Write paths use the common engine for the currently supported pixel-local native nodes. Enabled OpenFX effects remain on an explicitly separate full-frame host path until a correct OFX ROI/tile adapter is available. The PhotoCraft editor session also submits through the new common engine; the IPC protocol is unchanged for backward compatibility.

## Schema separation

The portable script envelope contains:

- `graph`: graph nodes, typed parameters and links.
- `render`: output node ID, dimensions, frame/range, FPS, stripe size and workers.
- `ui`: optional visual layout, not involved in evaluation.

The current JSON adapter can read this envelope and the existing Natron/ComposeCraft saved project (`graph`, `settings`, `ui`). Raw graphs without render settings cannot be submitted. Future USD-inspired composition adapters can expand references, sublayers, namespaces, variant selection, and layered opinions into the normalized graph. No USD SDK or guarantee of USD interchange exists today.

## Migration and unresolved work

First develop and test `composition-core` and `composition-engine` with ComposeCraft GUI plus library-only regression tests. Only after the kernel stabilizes should PhotoCraft, AniCraft and VectorCraft link it directly through their own resource and output adapters. Avoid making runtime rendering depend on a separate GUI process.

The initial engine is correct only for pixel-local nodes. Spatial ROI expansion, temporal dependency scheduling, animated parameters, tile-capable OFX, GPU implementation, persistent caches and true progressive repaint in the standalone Viewer remain separate engineering tasks. The existing PhotoCraft session streams 16-row regions, but this is not yet a universal backend for every node.

For the active scope and commands, see [composition-core-engine](composition-core-engine.md), [render-engine](render-engine.md), and [decisions](decisions.md).

## Structured drawing packets

R12.44 adds `Curve` and `Ramp` channel contracts to `composition-node-api`. They are separate from `Raster` and carry immutable data independent of ROI. The same `PacketExecutor` dispatches these outputs and applies per-output dirty stamps; `request_data_frame` requests structured data without asking a caller for an image rectangle. Graph JSON automatically adds missing drawing outputs while preserving raster socket zero. Raster-only nodes cannot consume these types until compatible input kernels are introduced.
