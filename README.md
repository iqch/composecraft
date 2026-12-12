**CC-R153 source candidate (2026-12-12):** First hybrid deferred coordinate renderer, projective 4Points, Solid and Gaussian Blur. Windows / Cargo verification pending. Requires CORE-R80.

**CC-R152 source candidate (2026-12-12):** Particle Modify, mass in Diagnostics and Force X/Y. Requires CORE-R79.

**CC-R151 source candidate (2026-12-12):** Transform node and metadata-only Pan, targeting raster/curves/points per channel; no raster resampling in either node. Requires Craft Compositor CORE-R78.

**CC-R150 source candidate (2026-12-11):** Removes non-operational explanations from node Controls panels and shared parameter editors; moves usage notes to Node Info. Keeps editable parameters, error messages and Bindings controls, and moves the Center Node button into each property card header. No Craft Compositor core changes required. [Details](docs/progress/2026-12-11-cc-r150-compact-node-controls.md). Windows build remains pending.

**CC-R149 source candidate (2026-12-11):** Restores the velocity stroke center-position control (0–1) and documents asymmetric falloff toward both ends; requires CORE-R77. [Details](docs/progress/2026-12-11-cc-r149-velocity-stroke-center.md). Windows build remains pending.

**CC-R148 source candidate (2026-12-11):** Node inspector defaults collapsed Bindings, keeps pinned nodes at top, uses degrees for Particle Emit; PolyCurve no longer crops by input. Velocity strokes use a centered, antialiased, width-controlled renderer in CORE-R76; Escape cancels pending wires and clicking the Timeline frame number stops playback. [Revision notes](docs/progress/2026-12-11-cc-r148-node-inspector-and-particle-controls.md). Rust/Windows verification pending.

## CC-R145 — 2026-12-10 — Diagnostics dock layout and AniCraft geometry inspection

**CC-R147 source candidate:** File → Project Settings… sets FPS, frame range and project resolution; Particle Render exposes Circle and Velocity Strokes falloff controls. Requires CORE-R74. [Revision notes](docs/progress/2026-12-11-cc-r147-project-settings-particle-falloff.md). Windows build not yet verified.

- Diagnostics fills the existing lower dock with a resizable node legend and full-height graph (no fixed 170 px plot minimum and no wasted gap between columns). The plot draws selected node curves in their node colors.
- Hovering directly on a sampled point or a line segment displays a tooltip **at the cursor** with node name, frame (fractional when hovering between samples), and interpolated execution time in milliseconds.
- DataFilter uses the same live AniCraft context and host raster source as the render path for input-channel inspection. When the host updates `geometry:points` at the same frame, the inspector cache invalidates and shows current typed Point channels. Missing MovieClip selectors appear explicitly as `geometry:missing`.
- Adds tests for line interpolation, typed Point inspection and repeated same-frame host-context updates. No Craft Compositor CORE library change is required. Source-only; Cargo/Windows GUI verification pending.

## CC-R133 — Packet data nodes (candidate)

Point, DataFilter and DataMerge are available in the built-in Node Graph catalog. DataFilter inspects named channels and types, Point edits multiple coordinates/colors, and DataMerge has a configurable input count. Requires the R56 Craft Compositor library published on the dependency branch. Rust/Cargo and Windows GUI verification pending.

## CC-R132 — Diagnostics preview and Particle Render source options

See [R132 progress](docs/progress/2026-12-08-cc-r132-diagnostics-viewer-particle-source.md). Requires CORE-R52 in the published Git dependency.

## CC-R131 — Active Diagnostics and compact geometry summaries

Editor-only Diagnostics now acts as an independent Viewer-like evaluation sink, including frame/graph revision refresh, without becoming a saved or exported node. Reports lead with particle counts and curve names/CV counts; full arrays remain omitted. Requires the latest compatible Craft-Compositor `main` (CORE-R51). This is a source delta pending Rust and Windows GUI verification.

## CC-R130 — Particle Render blends and source birth colors

The Particle Render inspector now offers `Blend with raster` (Over / On Top / Behind / Plus / Multiply / Screen / Difference) and a second optional `Background raster` input. Emitter controls continue to provide a multiplier `Particle Color`: the actual initial particle color is the source curve/raster color times that multiplier. Particle attributes remain editable downstream. Requires compatible changes from `craft-compositor/main` (CORE-R49); no release pin is added. This is an uncompiled source change pending verification.

## Particle Emit / Particle Simulate / Particle Render (CC-R129)

The working graph nodes and temporary Diagnostics inspection of typed ParticleSystem packets are described in [particle documentation](docs/particles.md). This update requires Craft-Compositor CORE-R45 on GitHub main. Rust and Windows GUI compilation have not been verified.

<p align="center">
  <img src="assets/icons/cc-icon.png" alt="ComposeCraft app icon" width="112" height="112">
</p>
<h1 align="center">ComposeCraft</h1>
<p align="center"><strong>Node-based compositing, procedural drawing and visual effects — built in Rust.</strong></p>
<p align="center">
  Compose images and effects in a visual graph. Explore curves, raster processing and OpenFX
  in a native desktop editor backed by portable rendering libraries.
</p>
<p align="center">
  <img alt="Status: active development" src="https://img.shields.io/badge/status-active%20development-555555?style=flat-square">
  <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust-b7410e?style=flat-square&logo=rust&logoColor=white">
  <img alt="License: MIT or Apache 2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-555555?style=flat-square">
</p>
<p align="center">
  <a href="#explore-the-editor">Explore the editor</a> ·
  <a href="#what-you-can-do">What you can do</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#project-status">Project status</a> ·
  <a href="#documentation">Documentation</a>
</p>

<p align="center">
  <img src="docs/images/image(20261201-030541).png" alt="ComposeCraft Viewer displaying a textured Colored NURBS curve with its control points and timeline" width="100%">
  <br><sub><strong>Working with Colored NURBS:</strong> a raster-driven curved form, editable directly in the Viewer. Development screenshot; interface and rendering remain in progress.</sub>
</p>

> [!IMPORTANT]
> **ComposeCraft is an experimental desktop compositor under active development.**
> The functionality shown here is in active development; particular OpenFX plug-ins,
> large documents and integrations may need additional work or host-specific testing.

## Explore the editor

ComposeCraft brings the image, the node graph and parameter editing into one workspace.
The viewer has on-screen manipulation tools; the graph describes how images and structured
curve data flow through processors. Panels, previews and render jobs are managed inside the desktop UI.

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/image(20261201-144228).png" alt="On-screen editing of a white curved shape over a red background, including fill and stroke controls" width="100%">
  <p><sub><strong>On-screen editing.</strong> Adjust curve controls, fills and strokes directly over the composition.</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/image(20261201-005946).png" alt="ComposeCraft Node Graph and node-creation menu" width="100%">
  <p><sub><strong>Node graph.</strong> Build and connect processing chains using the editor and creation menu.</sub></p>
</td>
</tr>
</table>

*Screenshots are from development builds and are not promises of final UI or universal feature support.*

## What you can do

**Build compositions visually.** Connect `Read`, `Background`, `Merge`, `Grade`, `Exposure`,
`ColorCorrect`, `Viewer` and `Write` with a node graph. Preview the result and send
frame ranges to the render queue. Reader, writer, canvas size and crop behavior are
separate concerns in the render pipeline.

**Draw and process shapes.** Use `Shape`, `Gradient (Ramp)`, `PolyCurve`, `Region` and `SDF Meta`
experiments alongside raster effects. `PolyCurve` includes editable NURBS control
points, weights, stroke profiles and raster-assisted colored curves. Its newer
multi-curve and JSON/Debris workflows are still being validated in the application.

**Diagnose a graph without changing it.** Use the temporary `Diagnostics` node from Other or Tab search to inspect one connected output, including raster and named geometry data. It logs once when connected and has a `Log Input Now` button. The node is editor-only and is not saved, rendered or sent to AniCraft. See [Diagnostics node](docs/editor-diagnostics-node.md).

**Work at the current frame.** Use the viewer timeline, selected parameter controls,
curve animation and parameter bindings. The Curve Editor and Dope Sheet are evolving;
not every animation workflow is complete.

**Extend and automate.** The project has a Python 3.14/PyO3 bridge, script startup,
a Python console, menu and PySide6 integration work, and an optional authenticated
local JSON-lines control port. OpenFX discovery and a CPU host support compatible
plug-ins, but not every installed OFX effect or suite is implemented.

## A typical workflow

1. Create a `Read` or `Background` node, then connect it to a processor such as `Merge` or `Grade`.
2. Connect the result to `Viewer` and inspect the image at the desired frame.
3. Select a node to adjust its Properties, or manipulate supported parameters directly in the Viewer.
4. Connect `Write`, select a destination and frame range, and submit a render job.
5. Save the composition graph as a JSON project to continue working later.

For interface details, see the [GUI guide](docs/gui.md),
[on-screen controls](docs/onscreen-controls.md) and
[render engine notes](docs/render-engine.md).

## Quick start

The actively used development setup is **Windows with the Rust MSVC toolchain**.
Python-enabled builds use Python **3.14**; the normal Windows wrapper defaults to
`C:\Python\3.14.6`, which can be changed with `COMPOSECRAFT_PYTHON_HOME`.
Other platforms are not claimed as verified here.

```cmd
 git clone https://github.com/iqch/composecraft.git
 cd composecraft

 set "COMPOSECRAFT_HOME=%USERPROFILE%\ComposeCraft"
 if not exist "%COMPOSECRAFT_HOME%" mkdir "%COMPOSECRAFT_HOME%"
 set "COMPOSECRAFT_PYTHON_HOME=C:\Python\3.14.6"

 scripts\build\build.cmd check
```

To build directly with Cargo, without the wrapper's optional dependency-refresh,
runtime-packaging and publishing behavior:

```cmd
 set "PYO3_PYTHON=C:\Python\3.14.6\python.exe"
 cargo check --workspace --all-targets
 cargo build --workspace --release
```

For the project-maintained Windows wrapper, use
`set "COMPOSECRAFT_AUTO_PUBLISH=0"` before `scripts\build\build.cmd` if you want
**a local release build without Git publication**. In the maintained release workflow,
a successful wrapper build may commit and push source changes to `origin/main`.
Use direct Cargo for a normal local build that must not change Git history.
The wrapper is also responsible for preparing the Python runtime used by its packaged executable.

When Python is not required, use `COMPOSECRAFT_ENABLE_PYTHON=0` with the wrapper;
with direct Cargo, select the `gui` feature without default features.
See [development instructions](docs/development.md) for the current build modes and environment settings.

### Runtime paths

- `COMPOSECRAFT_HOME` — existing absolute application directory; settings are stored in `<home>/settings.json`.
- `COMPOSECRAFT_ASSETS` — additional asset directories in an ordered **semicolon-separated** list; `<home>/assets` is searched first.
- `COMPOSECRAFT_SCRIPTS_DIR` — ordered **semicolon-separated** Python module directories. All distinct `userSetup.py` files discovered in the configured search order are executed once.
- `COMPOSECRAFT_PYTHON_HOME` — Python installation directory for the Windows wrapper.

The former `CC_HOME` and `CC_ASSETS` aliases are not supported. Failed build logs are
kept under `scripts/build/logs/`; `COMPOSECRAFT_KEEP_BUILD_LOG=1` retains successful logs.

## Architecture

ComposeCraft separates the **editor** from the **rendering engine**:

```text
              ComposeCraft
     GUI · node editor · Python · automation
                      │
                      ▼
          Craft Compositor (Git main)
     graph · packets · CPU render · OFX host
                      │
                      ▼
           Craft NURBS (Git main)
       curves · geometry · color · paths
```

The GUI and document workflows belong to this repository; rendering code is developed
in the independent [Craft Compositor](https://github.com/iqch/craft-compositor) library,
which consumes [Craft NURBS](https://github.com/iqch/craft-nurbs) for native geometry.
The separation allows shared compositor functionality to be integrated into other hosts,
including AniCraft and PhotoCraft, with host-specific compatibility work.

Git dependencies follow their upstream `main` branches. `Cargo.lock` records the
resolved Git commits for a specific build; running Cargo directly does not
necessarily refresh those commits. See the
[architecture overview](docs/ARCHITECTURE.md),
[shared-engine contract](docs/composition-core-engine.md) and
[AniCraft integration notes](docs/integration/anicraft-runtime.md).

## Project status

**Active development.** Native editing, node connections, supported CPU image effects,
image I/O, preview and initial automation work exist. Broad OFX compatibility,
complex curve/debris evaluation, some animation tools, external-window behavior,
render performance and host integrations still require validation and refinement.

A successful `cargo check` proves that the source compiles against resolved dependencies;
it does **not** prove that all effect plug-ins, GUI interactions or render paths work.
Some Rust unit tests and targeted checks exist in the source tree, but the normal
release-build path has **not been treated as a comprehensive test suite**.
This README does not claim a fully tested application.

The detailed engineering history was moved out of the landing page to
[historical development notes](docs/history/README-development-notes.md).
Follow the [project status](docs/project-status.md),
[roadmap](docs/roadmap.md) and [development notes](docs/development.md) for more detail.

## Documentation

| Topic | Start here |
| --- | --- |
| Using the editor | [GUI guide](docs/gui.md), [on-screen controls](docs/onscreen-controls.md) |
| Working with curves | [PolyCurve editor](docs/polycurve-ui.md), [context bindings](docs/context-bindings.md) |
| Reading/writing and rendering | [Render engine](docs/render-engine.md), [I/O transports](docs/io-transports.md) |
| OpenFX plug-ins | [OpenFX host](docs/ofx-host.md), [editor and integration contracts](docs/editor-contract.md) |
| Automation and Python | [Python integration](docs/python.md), [control protocol](docs/control-protocol.md) |
| Engineering | [Architecture](docs/ARCHITECTURE.md), [development](docs/development.md), [testing notes](docs/testing.md) |
| History and plans | [Development history](docs/history/README-development-notes.md), [roadmap](docs/roadmap.md) |

## License and credits

ComposeCraft is distributed under **MIT OR Apache-2.0**; see
[LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).

ComposeCraft is an independent project with its own visual workflow, Rust rendering engine,
and reusable libraries for compositing and native curve geometry.


**CC-R124 source candidate:** [AniCraft geometry Context exchange and live preview](docs/geometry-context.md) (named points, frames, curves without baking values into the authored graph).
