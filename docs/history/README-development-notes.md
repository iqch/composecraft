## R12.57 — CORE-R18 parallel rendering, background render server and portable settings

Requires craft-compositor CORE-R18 or a compatible later revision. Update the existing Git dependencies together using the normal ComposeCraft build pipeline; this delta does not vendor the engine or change Cargo manifests.

The application sets `PreparedGraph.render.workers` for ordinary Viewer, Writer preview/export, thumbnails and controller compute requests. Render > Render threads offers Auto (available logical CPUs, capped at 32) or a fixed limit. Thumbnail work uses at most two workers. All ROI execution uses CORE-R18's shared process pool rather than an application-level pool per node. An active disk render queue retains its captured thread budget until the next queue start. Diagnostics displays the engine revision and live scheduler statistics.

The local, in-process render coordinators run normal Viewer and thumbnails off the GUI thread. One running job, one replaceable pending job and one completion slot per coordinator; stale completions are rejected. The GUI uploads completed textures. No new network listener or external server process is introduced. Writer preview keeps its shared executor and progressive dirty notifications; actual display reads are handled off the GUI thread. Preparing a Writer executor may still perform metadata/OFX work on the GUI thread. Ordinary Viewer receives a completed frame, not incremental bands. Some native OFX calls and already-started raster calculations cannot be interrupted immediately by CORE-R18; cancellation suppresses stale completion and dropping coordinators does not join them. Embedded float-raster FX previews use the existing runtime branch API and its default worker limit; PhotoCraft's external composition session continues to use its existing IPC contract. The engine's conservative serial paths remain unchanged.

### Application settings

`COMPOSECRAFT_HOME` must name an existing absolute application root directory. The sole application-preferences path is `%COMPOSECRAFT_HOME%/settings.json` (or `$COMPOSECRAFT_HOME/settings.json` on Unix). There is no fallback to the executable directory, current working directory, AppData, Documents or another per-user path. If the variable is absent, the directory is invalid or the file cannot be accessed, the GUI reports a settings error and may operate with in-memory defaults. The settings file is initialized automatically on first GUI launch; no default file is included in the delta, so existing settings are not overwritten. Example:

```json
{
  "render_threads": 0,
  "recent_projects": [],
  "viewer_channels": "RGB",
  "viewer_background_rgb": [0.0, 0.0, 0.0]
}
```

`render_threads: 0` is Auto; 1–32 requests a fixed limit, clamped to available CPUs. Recent projects are limited to four. The old separate recent-project storage is no longer used; it is not automatically migrated or deleted. Project-specific graph, animation and layout state remains in project documents. Assets and node presets retain their existing independent resource paths; they are not application preferences. Writes preserve unrecognized keys, reject malformed JSON without overwriting it, and replace through a same-directory temporary file. Writes are serialized in-process, not across separate running instances. No live external-file reload is implemented; restart to read external edits.

Static integration review only. CORE-R18 build and tests were reported successful by the user; this ComposeCraft delta itself still requires Windows build, tests and interactive validation.

## R12.56 — SDF Meta contour detail compilation fix

Fixes E0308 in the SDF Meta inspector by clamping the dereferenced `u16` value rather than its mutable reference. The allowed range remains 32..256 and Enter-to-commit behavior is unchanged. All R12.55 functionality and existing engine Git dependency resolution remain intact. Static source checks only; Windows Cargo build and GUI validation pending.

## R12.55 — curve editing and field nodes

Requires published Craft Compositor CORE-R16. R12.52's normal build automatically updates all engine packages. The existing engine source revision and Cargo lockfile are resolved locally.

- PolyCurve displays separate Fill and Stroke swatches near the control bounds only when enabled. Shift-drag moves each control in the Viewer; positions are session-local, independent of the curve geometry. Shape shares the color-control widget.
- Double-click a local/edit-copy vertex to open a movable, closable color window near that vertex; RGB/alpha editing changes that control vertex, enabling Colored NURBS on first color edit when necessary. Ctrl-double-click toggles its corner flag. Ctrl-drag up/down scales the positive rational weight by 2 per 80 screen pixels, without moving the vertex. Polygon does not use rational weights/corner topology. Live Input is read-only until Edit input copy.
- PolyCurve's first output remains mixed raster and curve; second output is geometry and profiles only. Fill color is carried in the curve packet. Geometry preview/copy uses the data-only request path when available.
- Region in drawing menu: Outer and Inner closed curves, Fill and editable Feather spline, optional first-input background through Apply to input. No stroke.
- SDF Meta in drawing menu: Inputs (1..64), radius, threshold, detail, individual signed weights, output dimensions. Enter commits input count; the node expands and redistributes sockets when the count changes. Existing leading connections keep their indices. Two outputs: raster and source curve array.

The core computes the shared Region/SDF fields; no duplicate math in the UI. A new UI regression checks the weight gesture. Full Rust/GUI validation and real-time field performance remain pending. Pan issues are deferred.

## R12.54 — adaptive Colored NURBS sampling

Requires published Craft Compositor CORE-R10, which uses the CN.003 API. In PolyCurve Controls > Stroke > Sampling quality, enable Adaptive sampling (default) and set Max segment (px) / Max deviation (px), default 2 / 0.25. Controls are shown for colored curves or live Input (the actual input may be colored). Values are committed on Enter, must be positive finite numbers, and are stored in graph parameters/presets. Disabling the mode restores the legacy 64-step sampling. Plain strokes and fills are unaffected. Values are in output raster pixels, not Viewer zoom. The existing R12.52 build script fetches the published engine automatically; the first upgrade changes the pinned CN.002 source to its main branch. Cargo.lock is resolved locally, not fabricated here.

## R12.53 — restore PolyCurve Cap GUI after external core update

The operator's R12.52 build successfully updated all 16 engine packages from `eed6c6c9` to `5a1b6a03`, then failed with E0027 at `apps/composecraft/src/gui.rs:2265`. The reported destructuring exactly matches R12.49, without the `cap` field. R12.53 reissues the complete R12.51 GUI source, including the independent Join and Cap dropdowns and their existing graph parameter update path. All other PolyCurve patterns either bind `cap` or use `..`. No engine, dependency, lockfile, or build script changes are necessary. The R12.52 automatic Git update remains in force. Local installation state is not available; Rust compilation and GUI validation remain pending.

# R12.51 — PolyCurve stroke caps

Requires published CORE-R09. Controls now presents separate Join and Cap dropdowns. Butt (default), Round and Square affect open strokes only, including Colored NURBS. The document and presets retain the cap; old documents retain the previous cut ends. Core rendering remains in craft-compositor. CN.002 sampling is unchanged: maximum spatial step requires a library-level feature. Rust/GUI validation pending.

# R12.50 - complete application manifests

Reapply all four active Cargo manifests to restore direct runtime dependencies after the external-engine migration. `composecraft-automation` must declare `composecraft-runtime.workspace = true` even when the GUI already declares it. All engine packages retain the same Git source and branch. Preserve the resolved Cargo.lock (including the ICU 2.3.x group); no engine or rendering changes. Application compilation is pending.

# R12.49 — PolyCurve / Colored NURBS UI

Requires published Craft Compositor CORE-R08. See [PolyCurve controls and Tune](../../docs/polycurve-ui.md). Apply the core delta, check/test, publish it, then deliberately update the ComposeCraft Git dependency lockfile. No engine code lives in the GUI. The UI and core have not yet been compiled in the authoring environment.

# R12.48 — published shared rendering library

ComposeCraft consumes the public [craft-compositor](https://github.com/iqch/craft-compositor) Git repository on `main`, as does AniCraft AC-FX-R19. The independently tested baseline is CORE-R06. Ordinary application build, check and test commands do not require a local engine checkout. Cargo records the resolved commit in each application's Cargo.lock; verify the two commits match, and commit the updated lockfiles. To upgrade both applications deliberately, update their shared Git dependency together or use the engine's `scripts/bind-consumers.py` to pin both to the same verified SHA. The `core-check` and `core-test` convenience commands are for a separate, explicitly available engine checkout (`CRAFT_COMPOSITOR_HOME`), not for building the application. Rendering changes belong only in craft-compositor. No rendering algorithms, graph formats or protocols changed in this patch. The actual Git HEAD and application compilation could not be verified in the patch-authoring environment.

# Historical R12.47 — external rendering library

The sole implementation of the composition graph, kernels, packet executor, file I/O, OFX host and shared runtime now lives in the independent **craft-compositor** repository (CORE-R01). ComposeCraft is a library consumer, just like AniCraft. The standalone Viewer/Writer pipeline and its settings have also moved into the runtime; the Controller reexports settings and calls that library. UI, presets, command registry and PhotoCraft IPC remain here. At R12.47 the extracted engine initially used a sibling local dependency; R12.48 replaced that dependency with the published Git source. Use the engine's `scripts/bind-consumers.py` to pin both hosts to the same Git revision; update lockfiles through Cargo. Use `scripts\build\build.cmd core-test` against the engine checkout, not the app workspace. Do not edit the old extracted directories. Run the engine's guarded cleanup script after verifying the migration.

This patch does not alter rendering math or graph JSON. Rust compilation and dependency resolution have not been performed in the patch-authoring environment.

## R12.44 — Curve and Ramp data outputs, angular stops and Undo

PolyCurve supports nearest-edge insertion with screen-space snapping and endpoint extension. PolyCurve and Ramp now have independent typed data outputs beside raster. Conical Ramp interpolates color stops by angle. Deletion layout synchronization no longer adds an extra Undo operation. See [R12.44 progress](../../docs/progress/2026-11-26-curve-ramp-data-undo-r12-44.md). Windows verification pending.

## R12.43 — Shape, Ramp, PolyCurve and Merge

New CPU drawing nodes support optional raster input, crop-aware output, presets and Viewer editing. Merge has Swap and Behind. See [R12.43 progress](../../docs/progress/2026-11-26-drawing-nodes-r12-43.md) for controls and limitations. Windows validation pending.

## R12.36 — remote layer outline and unscaled embedded output

Embedded FX output now retains native pixel coordinates. The temporary `AC_RESULT` adapter uses Unscaled positioning with transparent pixels outside the upstream dimensions rather than anisotropically stretching a Reader, Merge output, or OFX result to match a rectangular AniCraft Stage. To resize intentionally use an explicit Fit node. The remote Viewer prefers AniCraft's `layer_bounds` metadata and no longer substitutes the alpha bounds for the layer surface. See `docs/integration/anicraft-runtime.md`.

## R12.34 — AniCraft remoting and long plugin menus

The remote editor now displays previews for ordinary Read nodes as well as the reserved AC_LAYER input (the latter is thumbnailed directly from the host's PNG, also refreshed by V). AniCraft AC-FX-R11 publishes the visible layer output area to a `.bounds.json` companion file; ComposeCraft displays it as a thinner black/white dashed destination border and suppresses its graph-derived Crop border while these metadata are available. `--control`, `--composition-session` and `--anicraft-effect-file` windows are always on top; the normal standalone window is unaffected. OpenFX context menus split long lists into `More…` / numbered range submenus to keep each popup page within screen height.


## R12.33 — ComposeCraft package naming and preset list

The active Rust application and workspace crates have ComposeCraft names: `apps/composecraft` (`composecraft.exe`, `cc.exe`, `composecraft-cli.exe`), `crates/composecraft-automation`, `crates/composecraft-composition`, and `crates/composecraft-ofx`. Internal Rust imports, native OFX bridge symbols, Python's `composecraft` module, command-line targets, build environment variables, and source-fingerprint paths follow the new names. Use `COMPOSECRAFT_PYTHON_HOME`, `COMPOSECRAFT_ENABLE_PYTHON`, `COMPOSECRAFT_CONTROL_TOKEN`, and `COMPOSECRAFT_SCRIPTS_DIR` rather than the former names. Set AniCraft's `COMPOSECRAFT_EDITOR_EXE` to the new `target\release\composecraft.exe` if it previously targeted the former GUI executable. Old project JSON and OFX plug-in IDs remain unchanged.

After extracting the full-file patch into the workspace root, run `powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build\prune-legacy-names.ps1` to remove the four obsolete workspace directories. The cleanup checks the old files against the provided baseline and refuses to delete unrecognized changes. This is a one-time source migration, not part of the normal build. The historical progress notes and third-party OFX headers preserve their original attribution.

In Node Info, preset names are displayed as a compact list without a separate Apply button. Double-click a name to apply that preset to the current frame. Rescan and Save preset remain available.

## AniCraft remote FX source preview — R12.29

Launch with `--anicraft-effect-file SCRIPT.json --anicraft-effect-raster FRAME.png`. The image is loaded immediately into the Viewer. Press `V` to request a fresh image from AniCraft. Crop has two unlabeled draggable corner handles and passes its bounds to the embedded runtime; see `docs/progress/2026-11-25-ac-source-onscreen-crop-r12-29.md`.

# ComposeCraft

ComposeCraft is an independently developed Rust node-graph compositor and editor. Since R12.33, the GUI, CLI and workspace crate names use ComposeCraft identifiers. Legacy reference editor remains a UX reference; its GPL C++ implementation is **not** copied into the shared libraries.

**Current core split:** `composition-core` owns the independent graph model, input adapters and CPU evaluator; `composition-engine` owns region rendering, execution and cancellation. GUI and controller are clients. Legacy compositor facades are retired and excluded from the active workspace. See [`docs/composition-core-engine.md`](../../docs/composition-core-engine.md).

## Current functional scope

- `Read`: decode PNG/JPEG files or image sequences with frame-boundary behaviour.
- `Background`: generate uniform RGBA frames.
- `Merge`: Over, Plus, Multiply, Screen, Difference with Mix.
- `Grade`, `ColorCorrect`, `Exposure`, `Invert`: CPU color operations, using linear float pixels.
- `Viewer`: display an evaluated node's frame.
- `Write`: render PNG output or image sequences using a first/last frame range and frame increment.
- Render Queue: enqueue Write nodes, run in a worker, inspect progress and failures.
- Projects: save and load session graph/settings as JSON.
- Python 3.14/PyO3: `legacy execute entry point`, metadata, menus, script startup and interactive console.
- Live control: optional authenticated loopback JSON-lines socket command service, opt-in by menu or `--control` argument. This is **not MCP**.

The GUI uses the same pinned egui/eframe/wgpu fork as PhotoCraft. Major panel positions, menu order and early shortcuts now follow legacy reference editor. See [ComposeCraft editor contract](../../docs/editor-contract.md) for fidelity gaps.

## Project organization

| Path | Responsibility |
|---|---|
| `crates/composition-core` | Graph model, JSON input adapter, render settings and CPU evaluator |
| `crates/composition-engine` | Headless progressive executor and frame composition |
| `crates/compositor-core`, `crates/composecraft-render` | Compatibility re-exports of the new crates |
| `crates/composecraft-core` | Compatibility re-export |
| `crates/composecraft-automation` | Controller, file I/O, render jobs, command registry, local control server |
| `apps/composecraft` | Native GUI, command-line entrypoint, Python host |
| `scripts/build` | Windows build/test/run and terminal + diagnostic logging |
| `scripts/python` | Python startup and example |
| `docs` | Architecture, compatibility contracts, protocols, tests, roadmap and handoff |
| `AGENTS.md` | System-independent operating instructions for coding agents |

## Windows commands

Install the Rust MSVC toolchain. Python-enabled builds expect `C:\Python\3.14.6`, configurable using `COMPOSECRAFT_PYTHON_HOME`. Unzip patches directly in the project root. Run:

```cmd
scripts\build\build.cmd check
scripts\build\build.cmd test
scripts\build\build.cmd
scripts\build\build.cmd run
```

The build script records full terminal output in a UTF-8 file under `scripts/build/logs/` on failure, regardless of the invocation directory. `COMPOSECRAFT_KEEP_BUILD_LOG=1` retains successful logs there as well. For GUI-only compilation set `COMPOSECRAFT_ENABLE_PYTHON=0`.

## GUI workflows

1. Create a `Background`, `Read`, `Merge`, `Grade` or `ColorCorrect` node using **Tools**, the node palette or **Tab** search.
2. Click a source output port and then a target input. Connect a `Viewer` node to a result, or select a node in the Viewer toolbar.
3. Select a node, edit its parameters in Properties, and adjust the frame under Viewer.
4. Add `Write`, connect its input, set `render.####.png` and first/last/increment in Properties.
5. Choose **Render → Render All Writes...**, review the queued jobs and click **Start Rendering**. PNG frames will be written relative to the application's working directory unless an absolute output path is supplied.

The initial shader is CPU-based. The GPU draws the egui interface; image rendering has no GPU acceleration yet.

## Live control

Start directly via:

```cmd
target\release\composecraft.exe gui --control --control-port 50495
```

Alternatively click **API: OFF** on the top menu bar. Remoting binds to `127.0.0.1`, requires a 64-hex token and is off by default. An ephemeral token is generated when none is configured; click **Remote → Copy Access Token** to use it. Optionally supply `COMPOSECRAFT_CONTROL_TOKEN` before launch. Each client authenticates as the first JSON-lines message:

```json
{"id":1,"method":"auth","params":{"token":"<64-hex>"}}
```

The socket currently supports a restricted, **non-filesystem** subset of graph commands, and intentionally refuses remote Read/Write file operations, render starts, project file I/O and arbitrary Python. Standard GUI, Python and stdin JSON-lines control can work with files. Frame streaming over sockets remains planned; see [I/O transports](../../docs/io-transports.md) and [control protocol](../../docs/control-protocol.md).

## Limitations

The current Grade and ColorCorrect models and parameter panels are not complete implementations of ComposeCraft OFX nodes. There is no advanced multichannel/deep EXR or OCIO, native OFX, compositing GPU path, pixel-socket streaming, tiles/ROI, interactive roto, full timeline animation, real docking or working Curve Editor and Dope Sheet. Remoting is only an early local protocol, not an MCP endpoint. The source patch requires local Windows compilation and GUI feedback; no cargo toolchain is available in the author's container.

Begin with [AGENTS.md](../../AGENTS.md), then [project status](../../docs/project-status.md), [architecture](../../docs/ARCHITECTURE.md), [I/O transports](../../docs/io-transports.md), [compatibility](../../docs/editor-contract.md), [control protocol](../../docs/control-protocol.md), [GUI](../../docs/gui.md), [Python](../../docs/python.md), [testing](../../docs/testing.md), [decisions](../../docs/decisions.md) and [roadmap](../../docs/roadmap.md).

## Current GUI workflow update (2026-11-21)

The UI patch adds an AniCraft-style far-right API status widget, live Ctrl-drag socket relocation, document-persistent node layout and panel orientation, duplicate-node layout preservation, native image browse buttons, alpha-checkered Read thumbnails and Background swatches, a unified RGBA color picker, a Python InteractiveConsole REPL, Viewer-edge hover/pinned timeline, and retry/pause/remove controls for Write renders.

Supported first-pass Read/Write formats are JPG/JPEG, PNG, TIFF, BMP, TGA, WebP and EXR. File paths accept sequence-style `####`, `%d`/`%04d`, `%v`/`%V` placeholders; actual sequence discovery occurs when browsing numbered neighboring files. The legacy reference editor code is a behavior reference, not code copied into `compositor-core`.

The earlier 2026-11-21 patch required a rebuild. For the current ComposeCraft split, start with `core-check` and `core-test`; do not force a rebuild without evidence. Refer to `docs/gui.md` and `docs/progress/2026-11-21-ux-ports-io-render-queue.md` for functionality and known limitations. Rust compilation in the patch-authoring environment was unavailable.

## GUI: timeline, node wiring and reference catalog

The experimental GUI shows a real frame ruler over the bottom of the Viewer, can pin it open, and scrubs by clicking or dragging on the ruler. Playback advances even when the overlay is hidden. A Viewer node displays its number prominently; while the pointer is over the Viewer panel, press `1`–`9` or `0` for the first ten Viewer nodes.

Node wires take an orthogonal route at every socket. Ctrl-drag relocates sockets while normal wire-end drags can detach or reconnect existing connections. Drop an unconnected, single-input node over a wire to insert it into that pipeline. Every node supports a saved description and a header color override; the outline is derived from that color.

**Catalog vs implemented processors:** **Layout → Node Catalog** lists 572 documented plugin entries from the legacy reference editor 2.6 source archive. Working entries can be created. Other entries are deliberately disabled: no OFX plug-in host or equivalent Rust processor has yet been implemented for them. See `docs/node-catalog.md` and `docs/gui.md`.


## Current UI/document interaction

File menu operations use native Open/Save/Save As/Import dialogs, with Revert and Exit. `scripts/start.json` can seed the graph on startup; otherwise the empty project contains a single Viewer. Edit commands and the shared JSON control API expose Undo/Redo through document snapshots. The Timeline is a slim hover/pinned ruler and transport bar; the native layout remembers collapsed/positioned panels. The latest Windows build and runtime acceptance still need operator verification; see `docs/gui.md` and `docs/project-status.md`.

## Reference and plugin roadmap (2026-11-21)

Project references, missing-node placeholders, typed auxiliary output ports and installed OpenFX plugin discovery are documented in [docs/references-and-ofx.md](../../docs/references-and-ofx.md). **OpenFX effects cannot render yet**; the missing host suites and runtime lifecycle are a separate workstream. Auxiliary outputs are structurally supported but only primary RGBA is evaluated. The current revision is awaiting a Windows build.

## Basic OpenFX CPU image effects

The independent compositor supports a host-supplied external effect callback, while the ComposeCraft workspace provides a native OpenFX V1 CPU processing host in `crates/composecraft-ofx`. A compatible installed filter can receive premultiplied float RGBA image clips, parameter values and render into the graph. `ofx.scan`, `ofx.describe`, `ofx.add` and `ofx.parameter.set` are available through the local command API. This is not yet full OpenFX interoperability; consult `docs/ofx-host.md` for supported suites, safety requirements, limitations and test instructions.

## Windows application and CLI entry points

The GUI binary `target\release\composecraft.exe` uses the Windows GUI subsystem; opening it directly no longer opens a separate console window. Commands that need terminal output use `target\release\composecraft-cli.exe` instead (`demo`, `check`, `agent`, `python FILE`). The Windows build wrapper continues showing Cargo diagnostics in its own terminal. `scripts\build\build.cmd run` runs the GUI from that terminal, so the build terminal itself remains present.

## Python Console and Render Queue workspace tabs

Python Console and Render Queue normally live in a shared bottom panel below Viewer and Node Graph. Switch between them using their tabs, resize the dock by dragging the thin divider, or use **Float** to open one as a separate resizable window. Layout and Render menus restore panels to the dock. The Python code input is multiline and uses the available area rather than a single-line field. Dock placement and tab visibility are retained in the project JSON. See `docs/gui.md` for details.

## Standalone progressive renderer

The `crates/composition-engine` library calculates pixel-local graphs in 16-row stripes, supports parallel stripe batches and cancellation when a newer revision arrives. Run `cargo run -p composition-engine --example scanlines` for a headless demonstration. Regular GUI Viewer/Write and the PhotoCraft editor session now use this engine for supported native nodes, but the standalone Viewer does not yet repaint every stripe. OpenFX tile integration is **not implemented**; the existing full-frame OFX adapter remains available. See [`docs/render-engine.md`](../../docs/render-engine.md).

## Core-only development and headless render

The core and engine build without the egui/Python application. The first test commands are `scripts\build\build.cmd core-check` and `scripts\build\build.cmd core-test`. A separate native CLI command can validate a script (`composecraft-cli compose-check examples\basic-composition.json`) or render an embedded pixel-only graph (`composecraft-cli compose-render examples\basic-composition.json result.rgba32f`), producing headerless little-endian linear premultiplied RGBA32F. Normal projects with `settings`/`graph`/`ui` are accepted by the JSON adapter. External Read inputs, the full OFX adapter, USD-inspired composition and a GUI selector for out-of-process execution require subsequent work.

## Windows application icon and project loading

The ComposeCraft GUI loads its window icon from the compiled-in `assets/icons/cc-icon.png`; a derived `assets/icons/cc-icon.ico` is embedded into the Windows executable by the `composecraft` build script. Both are part of the source tree; the obsolete `CC_HOME`/`CC_ASSETS` aliases are not used for the application icon. `winres` is a Windows-only build dependency.

Opening an already saved project can initialize node positions and splitter defaults without making that untouched document unsaved. After this first initialization, edits to the graph, settings or saved node layout still require saving.

## AniCraft FX remote Viewer — R12.31

When the editor is launched by AniCraft, Viewer immediately displays the source PNG. The alternating black/white dashed outline shows the output bounds of the connected Crop chain, and the two Crop point handles use the same crosshair appearance as OpenFX points. Press **C** over remote Viewer to show a nonmodal RGB-only background picker. This color affects preview background alone; exported pixels and AniCraft Stage are unchanged. See `docs/progress/2026-11-25-remote-viewer-outline-point-rgb-r12-31.md`.

## Asset directories, presets and shader compatibility — R12.32

`COMPOSECRAFT_HOME` points to the application root; `<COMPOSECRAFT_HOME>/assets` has **first priority**. `COMPOSECRAFT_ASSETS` supplies additional resource roots in `;`-separated order (entries may themselves name an `icons` directory). `CC_HOME` and `CC_ASSETS` are no longer recognized. `COMPOSECRAFT_SCRIPTS_DIR` is also an ordered `;`-separated list: every existing directory is importable, and **all distinct `userSetup.py` files execute once each**, in discovery order. An error in one is logged without suppressing subsequent startup scripts. The user's `Documents/.composecraft/presets` is searched before the application and extra asset roots. One JSON file holds the named parameter presets for each node type. Node Info offers `Rescan presets` and `Save preset...` with selected parameter checkboxes; applying a preset affects the current frame and preserves existing animation keys. See [presets](../../docs/presets.md).

OFX libraries are automatically scanned at GUI startup and OFX parameters/descriptors are populated upon node creation through `ofx.add`. Pan and Merge now mask upstream raster Crop metadata and propagate resulting bounds. reference editor Shadertoy uses GLSL, whereas a native GPU WGSL node is a separate future implementation; see [shader notes](../../docs/shaders.md).



### R12.35: Embedded AC_RESULT output format

The embedded AniCraft runtime now applies the AC_RESULT Writer's Fill output-format adaptation in memory before requesting the full Stage ROI. Smaller Reader/OFX/Merge outputs are therefore sampled at their native sizes, while the in-memory output remains the exact Stage canvas. The authored composition script is not modified. Fit transforms Crop raster-info bounds to the final raster coordinates. Rebuild AniCraft after applying this ComposeCraft patch to link the updated runtime.

## R12.37: remote Viewer navigation and OFX parameters

AniCraft FX sessions show `Img` for the transferred source raster, and the Viewer tabs for authored Viewer nodes. Select a Viewer tab to render its branch, or hold **V** over a node in Node Graph to preview its output temporarily. **Q** refreshes the source raster from AniCraft. The saved graph and AniCraft protocol are not altered. Selected Crop nodes draw a dashed rectangle, and their crosshair handles keep their orientation while crossing. Every declared OFX parameter is visible in Controls, including parameters lacking a default or supported widget. See [R12.37 progress](../../docs/progress/2026-11-26-crop-viewers-ofx-complete-r12-37.md).

## R12.52 — automatic Craft Compositor Git updates

Every application build/check/test/run mode that calls `VERIFY_SOURCES` first resolves the latest published `main` of `iqch/craft-compositor` with `cargo update -p composition-core`. All workspace dependencies from that Git source are resolved together by Cargo. A missing lockfile is generated once. This does not run an unrestricted `cargo update`; the resolver may still change other packages when required for compatibility. The lockfile is included in the existing source fingerprint, so dependency changes are visible before compilation. No automatic clean or local engine checkout is required. A failed update stops the build and is captured in its usual diagnostic log.

Set `COMPOSECRAFT_UPDATE_CORE=0` to skip the update and retain the locked revision (Cargo can still download missing dependencies or resolve changed manifests). For a fully offline build with previously cached dependencies, also set `CARGO_NET_OFFLINE=true`. Unset these variables to resume the default behavior. The `clean`, `core-check`, and `core-test` modes do not update the application's Git dependency; the latter two still operate on a local engine checkout. Direct Cargo invocations outside the wrapper are unchanged. Keep and commit the resulting `Cargo.lock` for reproducibility. API changes or incompatible dependency updates may require a coordinated application patch; automatic update does not guarantee compatibility. AniCraft is unchanged. Windows execution remains to be verified.
