# R12.48 — published shared rendering library

ComposeCraft consumes the public [craft-compositor](https://github.com/iqch/craft-compositor) Git repository on `main`, as does AniCraft AC-FX-R19. The independently tested baseline is CORE-R06. Ordinary application build, check and test commands do not require a local engine checkout. Cargo records the resolved commit in each application's Cargo.lock; verify the two commits match, and commit the updated lockfiles. To upgrade both applications deliberately, update their shared Git dependency together or use the engine's `scripts/bind-consumers.py` to pin both to the same verified SHA. The `core-check` and `core-test` convenience commands are for a separate, explicitly available engine checkout (`CRAFT_COMPOSITOR_HOME`), not for building the application. Rendering changes belong only in craft-compositor. No rendering algorithms, graph formats or protocols changed in this patch. The actual Git HEAD and application compilation could not be verified in the patch-authoring environment.

# Historical R12.47 — external rendering library

The sole implementation of the composition graph, kernels, packet executor, file I/O, OFX host and shared runtime now lives in the independent **craft-compositor** repository (CORE-R01). ComposeCraft is a library consumer, just like AniCraft. The standalone Viewer/Writer pipeline and its settings have also moved into the runtime; the Controller reexports settings and calls that library. UI, presets, command registry and PhotoCraft IPC remain here. At R12.47 the extracted engine initially used a sibling local dependency; R12.48 replaced that dependency with the published Git source. Use the engine's `scripts/bind-consumers.py` to pin both hosts to the same Git revision; update lockfiles through Cargo. Use `scripts\build\build.cmd core-test` against the engine checkout, not the app workspace. Do not edit the old extracted directories. Run the engine's guarded cleanup script after verifying the migration.

This patch does not alter rendering math or graph JSON. Rust compilation and dependency resolution have not been performed in the patch-authoring environment.

## 2026-11-26 — Shared drawing generators (R12.43)

**Decision:** one optional raster input determines the full canvas; fallback dimensions are explicit; input Crop is a separate validity region. Shape follows inherited Crop when requested, while Ramp and PolyCurve use it as a clipping region. Apply uses the same compositing modes as Merge. Geometry is defined in image coordinates and saved in typed graph JSON; Ramp/PolyCurve compound objects are preset parameters. Behind and Swap are independent. Heightmap maps input linear luminance, and Circle is fitted to the two-corner bounds. Status: source prepared, build pending.

## 2026-11-25 — Node parameter presets, frame-local animation and Crop metadata (R12.32)

**Decision:** Keep parameter presets independent of GUI and render data. The shared Controller owns `preset.list`, `preset.suggest`, `preset.save`, and `preset.apply`; each node type stores all named parameter presets in one versioned JSON file, with user Documents presets winning catalog order over application and external asset folders. Collision suffixes preserve every source. Only explicitly present preset fields change when applied. Existing parameter animation tracks receive an updated or inserted key on the requested frame, while unanimated fields change their base values. Parameter-key interpolation executes within the shared composition engine. A full animation curve UI is not included.

**Decision:** `RasterInfo.crop_bounds` is a half-open rectangle of valid pixels within the unchanged output raster canvas. Pan transforms input Crop through its zoom/offset, masks invalid bilinear taps, and propagates the new extent. Merge masks both inputs and combines their extents according to its mix and output format source. A fully empty extent is not representable by the current optional positive-area Crop contract; zero-alpha pixels are emitted, but the empty-bounds sentinel remains future work.

**Decision:** `COMPOSECRAFT_HOME` and semicolon-delimited `COMPOSECRAFT_ASSETS` are canonical asset paths; `CC_HOME` and `CC_ASSETS` are recognized aliases. Installed OFX plug-ins are rescanned on GUI startup, and new OFX nodes are initialized with described parameter defaults. GLSL/Shadertoy remains an OpenFX-host compatibility path; a native WGSL GPU kernel requires a separate, portable GPU execution service and is not implemented by R12.32. **Status:** source prepared, static checks only; Rust/Windows compile and runtime validation pending.

## 2026-11-25 — Containers are executable graphs, not GUI-only groups (R12.24)

**Decision:** a Container node owns a JSON-compatible child graph and numbered `ContainerInput`/`ContainerOutput` boundary nodes. The inner boundary count is authoritative for external sockets; deleting the last output is prohibited. An embedded executor evaluates the child graph through normal kernels including OpenFX and shares the same controller/Undo/serialization model. The GUI owns per-level layout and navigation, never a separate rendering implementation. The current full-frame boundary implementation is correct but not yet ROI-efficient; nested OFX kernels must not share instance state keyed only by local IDs. **Status:** source patch prepared and regression tests added; Windows build and runtime verification pending.

## 2026-11-23 — OFX descriptor lists are declared even when empty (R12.4)

Descriptor properties accessed with `propGetDimension` must exist before a plug-in appends the first supported context, bit depth or UI option. Store the declared property and its type separately from its current value count; a zero-dimensional list is valid and is not equivalent to an unknown property. Preserve the list across reset and clone. Do not hide the absence of optional OFX suites or relax component-buffer safety checks to bypass a descriptor failure.

# Architecture and implementation decisions

This log records accepted project design choices; open questions remain in the roadmap. Each entry states intent and implementation status, not a claim of completed work.

## 2026-11-20 — Single shared Rust evaluator

**Decision:** implement one `compositor-core` crate serving ComposeCraft and, eventually, PhotoCraft's layer FX. Avoid copying the evaluator into each application. Keep the crate in the ComposeCraft workspace at first and extract it when both applications consume it. **Status:** crate created; PhotoCraft adapter pending.

## 2026-11-20 — Independent implementation and licensing boundary

**Decision:** build new compositor algorithms without transplanting the GPLv2-or-later reference editor C++ implementation into the shared crate. Keep the project code intended for MIT OR Apache-2.0 distribution; verify each dependency independently. **Status:** core written independently; future plugin/library licensing review remains mandatory.

## 2026-11-20 — PhotoCraft GUI family

**Decision:** use native Rust egui/eframe/wgpu and match PhotoCraft's pinned egui fork to simplify shared concepts and maintenance. Do not reuse PhotoCraft's entire UI crate or its document model. **Status:** GUI bootstrap implemented, first patch broke with fork-specific API differences; corrective patch supplied for testing. The fork uses root `Ui` instead of stock panel APIs.

## 2026-11-20 — Uniform command-based mutations

**Decision:** GUI controls, Python, headless tools and future agents must call the same registered commands. Application state is not maintained in parallel. **Status:** implemented for current graph operations; command metadata, richer session model and external transports pending.

## 2026-11-20 — Python near the beginning, modeled after AniCraft

**Decision:** embed CPython 3.14 via PyO3, provide a command bridge, startup script, user menu and Python console early. Do not initialize PySide6 or run `QApplication.exec()` during startup. **Status:** bootstrap implemented, native Qt widget attachment pending.

## 2026-11-20 — PhotoCraft-like agent capabilities with secure transport

**Decision:** use PhotoCraft's architectural pattern (command registry, headless access, live control, MCP, access policy). Do not confuse the first local JSON-lines reader with MCP. **Status:** command controller and JSON-lines implemented, secured MCP/live services not yet implemented.

## 2026-11-20 — Operator-driven patch workflow

**Decision:** agent delivers full changed source files via `composecraft-*.zip` and, separately when needed, `photocraft-*.zip`. ZIP paths are project-root-relative, without an enclosing project directory. Operator compiles and reports feedback. Chat responses in archive mode also include `turn_*.zip`. **Status:** active.

## 2026-11-20 — Source clarity without comments

**Decision:** avoid inline comments and documentation strings in source, including Rust and Python. Favor self-explanatory types/names and put technical prose in Markdown files. Require `AGENTS.md` for continuity across systems and agents. **Status:** source policy applied in this patch; future changes must preserve it.

## 2026-11-20 — Repair to eframe's mutable-Ui lifecycle

**Decision:** adapt to the pinned egui fork's actual `App::ui` and layout API instead of changing the GUI toolkit or replacing the fork. **Status:** replacement source supplied; compilation and GUI smoke test pending operator feedback.

## 2026-11-20 — ComposeCraft UX and Read/Write remoting policy

Accepted from operator feedback: define a coherent ComposeCraft menu hierarchy, shortcuts and panel layout; PhotoCraft provides reusable Rust GUI/automation techniques, not the ComposeCraft product requirements. Read/Write must be designed for agent and socket transports as well as files. Implement a remoting ON/OFF control in the top menu and a command-line opt-in. The current listener is loopback-only and token-protected with an explicit non-filesystem allowlist; binary image streaming and scoped filesystem access are separate future milestones. Read/Write file operations and the render queue remain in `composecraft-automation`, not in the shared pure frame evaluator. See [ComposeCraft editor contract](editor-contract.md) and [I/O transports](io-transports.md).

## 2026-11-21 — Document-owned GUI state and ComposeCraft interaction

Node connector positions, node coordinates, primary panel orientation and sizes, and the overlay Timeline pin belong to the project document in the optional `ui` object. They are not stored in the independent compositor graph. The only source of rendering semantics remains the graph; visual placement must never change evaluation. `graph.duplicate` duplicates upstream links and the GUI copies the node's port layout. This also provides a future place for agent-visible layout state, without coupling PhotoCraft to the reference implementation's UI.

Use documented sequence filename pattern semantics for common file patterns as a source of intended behavior. Implement a clean-room Rust subset. Native file chooser behavior does not authorize remote filesystem operations. The first EXR implementation preserves linear float channels, not advanced multilayer or OCIO metadata.

The PhotoCraft color picker and AniCraft REPL are useful reference implementations but should not be copied blindly or claimed as embedded when their current implementation is not verified. A consistent native egui RGBA picker and an improved Python console provide immediate value; exact parity is a follow-up task requiring integration evidence and tests.


## 2026-11-21: metadata, connection editing and plug-in catalog

Decision: keep per-node description and color in the shared serializable graph because they are part of node identity and must survive duplication, project exchange and agent operations. Keep connector locations in GUI-specific project metadata because they are solely a layout preference. Make insertion a single validated graph command rather than a GUI sequence of speculative connects. Present the legacy archival reference documentation's plug-in catalog as an explicitly unsupported inventory for nodes that have no Rust implementation; do not invent OFX runtime behavior.

## 2026-11-22 — ComposeCraft and independently consumable composition crates

**Decision:** rename the user-facing ComposeCraft application to **ComposeCraft** without renaming existing source files or legacy executable entrypoints. Move shared graph/evaluator ownership to `composition-core` and progressive execution to `composition-engine`. Retain `compositor-core` and `composecraft-render` as forwarding compatibility crates so existing clients continue to compile against the same types.

**Inputs:** a `GraphInputAdapter` normalizes JSON now and other graph schemas later. The resulting `PreparedGraph` contains the calculation graph, output, canvas, frame/range, FPS and scheduling settings. `ui` is serializable editor state, ignored by computation. The engine takes this prepared graph and a host-supplied pixel source. USD-inspired composition is a future adapter/semantics layer, not a dependency on a USD SDK.

**Rollout:** ComposeCraft GUI and headless tests first, then PhotoCraft, AniCraft and VectorCraft once APIs stabilize. Do not move PhotoCraft rendering responsibilities into a running GUI process.

## 2026-11-22 — Timeline event channel and runtime evaluation frame

**Decision:** treat the live GUI frame as an invisible `timeline.frame` channel, not a graph node. Each node UI chooses whether to subscribe; subscriptions are removable, immediately expose the latest frame and broadcast only actual changes with timestamp and revision. Time-dependent evaluation uses a typed `composition-engine::EvaluationContext` frame parameter, independent of the saved graph and cached per frame. Keep old frame-based APIs as compatibility wrappers while the engine migration proceeds.

## 2026-11-22 — Independently optimized Invert and Exposure kernels

**Decision:** the first interactive pull pipeline comprises Reader, Invert, Exposure, Writer and Viewer. Invert and Exposure are separate workspace crates rather than one shared color crate, enabling per-node optimization within Cargo dev builds. Both preserve alpha, operate on premultiplied linear color, accept ROI pull requests and propagate named auxiliary channels; the engine reserves `dirty`. Supported PNG/JPEG chains run through `PacketExecutor` from the GUI controller, while unsupported nodes retain the legacy CPU/OFX path. This revision is source-authored, not Rust-compiled locally.

## 2026-11-22 — Optional `size` metadata and external UI icon assets

**Decision:** raster-producing nodes advertise mandatory `raster info` for dimensions and format; do not invent or attach a general `size` channel on every output. `size` remains an opt-in typed `int[2]` channel for dedicated metadata producers and Fit consumers. Node inspector tab selection is UI-only and persists by node ID with the project layout. GUI icon asset discovery is separate from graph execution, with `CC_HOME/assets/icons` first and `CC_ASSETS` semicolon-list fallbacks; SVG precedes PNG per root. Mapping icon names to controls is deferred until selected by the operator.

## 2026-11-22 — Writer resolution override is optional

**Decision:** keep Writer's explicit output resolution as the backward-compatible default, but make it optional through `force_resolution: bool`. Disabling it makes the input `raster info` dimensions authoritative for both interactive preview and disk export; previously entered explicit dimensions are retained in the graph for later reactivation. Missing raster dimensions are an error, not an implicit return to the project default. File encoders and engine output contracts must agree with the graph's effective dimensions. The `size: int[2]` channel is not a replacement for `raster info`.

## 2026-11-22 — Merge chooses the raster format of A or B

**Decision:** Implement Merge, Grade and ColorCorrect as independent raster-producing pull kernels. Merge's serialized `format_source` selects input `a` (foreground) or `b` (background, default and compatibility value). The selected input's full raster format and dimensions control the output; the other input is composited in unscaled pixel coordinates and is transparent outside its bounds. Require dimension declarations from both inputs rather than guessing from the prepared global canvas. Reuse the same pure pixel math in the legacy evaluator to prevent formula divergence. Status: source patch and tests authored; local Cargo/Windows runtime checks pending.


## 2026-11-22 — V-hold preview is a transient Viewer and raster formats propagate across both engines

**Decision:** do not add/delete transient Viewers through graph Controller commands: this would create unwanted saved document state, history entries and render invalidations. Instead create a real, connected Viewer node in a temporary snapshot of the graph and render it through a read-only Controller method, then drop the snapshot at key release. Preserve the previously active ViewPanel state. Both the pull engine and the legacy renderer should honor raster output dimensions declared by their inputs, including Merge's selected A/B format source. Unknown formats are not inferred from unrelated graph branches. See `docs/progress/2026-11-22-v-hold-raster-size.md`. Revision `CC-VIEW-HOLD-RASTER-R03`, source-only, pending Windows checks.

## 2026-11-22 — CC-OFX-PULL-R04: one pull/ROI graph executor

**Decision:** `composition-engine::PacketExecutor` is the sole execution path for both ordinary ComposeCraft graph rendering and the PhotoCraft Composition session. The legacy evaluator implementation has been removed from `composition-core`; the old compatibility crates are no longer workspace members. OFX is a separately compiled registered `NodeKernel`, and its native host remains a plugin adapter rather than a second graph renderer. Typed output resolution is computed from the graph, including OFX RoD and Merge A/B format source.

**Execution:** for tiled OFX effects, the host negotiates input Regions of Interest and requests only those source rectangles from upstream. Nontiled effects receive full input rasters and render once per node/frame/revision, then return clipped cached results. Native V1 supports 32-bit floating RGBA only. Temporal requests outside the current frame are explicitly rejected rather than receiving incorrectly timed input. Actual Windows Cargo/GUI compatibility tests and real installed OFX effects remain required. See `docs/progress/2026-11-22-ofx-pull-unification.md`.

## 2026-11-22 — OpenFX browser must not block graph input; standard RGB/Alpha are native format adapters

**Decision:** Keep the OpenFX browser nonmodal and make graph event exclusion spatial, based on the browser window rectangle rather than a global open flag. Keep plugin effects inside `composition-node-ofx`, and adapt standard float32 RGB and Alpha clip buffers at the native OFX ABI boundary instead of silently treating them as RGBA. Reject unknown components or unsupported depths with explicit diagnostics. This preserves the internal RGBA raster contract and the single pull executor. Rev `CC-OFX-WINDOW-FORMATS-R06`, tested in native C fixtures but not on the operator's Windows/G'MIC installation.

## 2026-11-22 — Opt-in OpenFX execution tracing

**Decision:** observe OFX execution at the kernel boundary through an optional, bounded in-memory journal and surface it in the existing GUI diagnostics window. Keep the shared core and evaluator free of GUI dependencies; avoid writing tracing details into project files. **Status:** source patch `CC-OFX-RENDER-TRACE-R08` prepared; Windows verification pending.

## 2026-11-23 — Serialize native OFX lifetimes and Writer background tasks

**Decision:** Until OFX threading declarations and plugin lifecycle guarantees are fully enforced, a process-wide mutex serializes loading, initialization, callbacks, rendering, destruction and unloading of OFX plugin libraries. The controller separately serializes background Writer previews and disk exports through a shared per-controller gate. Superseded previews are cancelled cooperatively, never joined from the GUI; a new worker checks cancellation after acquiring its gate. Native plugin code cannot be interrupted safely once a callback has started. Preserve R09.2 G'MIC RGBA/full-frame behavior; do not use speculative clip-component negotiation to address `libstdc++-6.dll` crashes. This is an interim in-process safety barrier, not a native plugin sandbox. Revision `CC-OFX-WRITER-SERIAL-R09.3`.

## D-Viewer-Dependency-Cache — 2026-11-23

The rendered output has its own dependency identity. Unrelated graph mutations must not invalidate a Viewer or its Writer preview. Numeric text edits are committed only by Enter; slider and on-screen interactions remain live. Reader decodes are cached across executor instances, bounded by a small process-local memory budget and invalidated when the source file changes. Do not restore global revision-driven Viewer rerenders in the GUI.

## 2026-11-23 — OFX host descriptions must match actual capabilities

**Decision:** Match mandatory OFX host property schemas observed in the archived reference release OpenFX Support implementation, but do not advertise unimplemented animation, custom interactivity or pixel depths. `kOfxStatErrMissingHostFeature` and a last missing suite reference do not establish that the suite is required; the upstream optional `OfxVegasKeyframeSuite` remains deliberately unavailable rather than being replaced by unsafe placeholder functions. Existing G'MIC-specific full-frame RGBA profile remains intact. Any further missing mandatory suite should be implemented against its published ABI and tested with the actual plugin, not fabricated. Revision `CC-OFX-HOST-PROPERTIES-R12.2`.

## 2026-11-23 — OpenFX Arena host descriptor and messaging compatibility

**Decision:** Provide the standard effect-descriptor default property schema and functional OpenFX Message Suite V2 persistent messages, rather than manufacturing dummy optional HWnd/Interact suites. Keep host multithreading conservative and sequential while honoring callback count and indices. When `OfxActionDescribe` fails, include the last failed property request as diagnostic evidence, never as automatic proof of the cause. Preserve the verified G’MIC full-frame RGBA profile and shared `PacketExecutor`. Revision `CC-OFX-ARENA-COMPAT-R12.3`. The real installed Arena binary is not present in this environment, so Windows runtime compatibility remains unverified.

## 2026-11-23 — Viewer errors must not create an unbounded OFX retry cascade

Viewer caches the failure of an output dependency key for a given frame until graph content changes or the user presses Refresh. After a failed output, edits to that chain are debounced briefly; successful renders stay interactive. Native OFX host image identity follows the required OFX image property contract and is not faked as a constant string for the entire application. This policy is UI-only and does not change Writer/export error handling.

## 2026-11-23 — OFX image ownership and extension probes

**Decision:** keep OFX image handles alive until explicitly released by a plug-in, but reclaim any remaining handles after the render action sequence returns, including error/exception exits. Unknown optional property probes are not grounds for synthesizing undocumented capabilities. Record the first failing request and an ordered access trace before extending the host contract. The native host remains responsible for frame-memory lifetime; the Rust renderer retains its float32 RGBA frame representation.

## 2026-11-25 — Initial loaded-document layout is not a user edit

**Decision:** keep the saved graph/settings fingerprint separate from the saved full graph/settings/UI fingerprint, and accept only the first automatic GUI-layout synchronization following a successful project load as baseline when graph/settings still match the loaded document. Real post-load layout changes and content edits must continue to trigger save confirmation. Embed ComposeCraft's application icon directly from `assets/icons/cc-icon.png` at runtime and from a generated ICO as a Windows executable resource.

## 2026-11-25 — Remote raster outline and display-only Viewer color

**Decision:** AniCraft FX remoting presents the source raster without rewriting its pixels, and displays the graph-derived output Crop bounds as a clipped black-and-white dashed Viewer overlay. Keep point gizmos uniform across built-in Crop and OpenFX controls. `C` in the remote Viewer area opens a session-local RGB picker for the display background; do not persist or publish that color to the graph or add an alpha channel to it. Preserve `C` for ColorCorrect creation when the pointer is in Node Graph and the normal black Viewer background outside remoting.

## 2026-11-26 — Separate drawing data from raster output

**Decision:** Keep raster output at index zero; add Curve and Ramp packet channels on additional sockets and reject incompatible raster connections. Curve data is ordered vertices and closure; Ramp data is mode and gradient geometry/colors. Evaluate angular Conical stops periodically, and use a 12-logical-pixel edge snapping threshold for PolyCurve with open-end extension outside nearby edge interiors. Automatic UI cleanup following deletion and history restore is synchronization, not a distinct undoable user action.

## 2026-11-26 — Packet outputs, not typed sockets

**Decision:** Supersedes the R12.44 separate drawing-output decision. Curve, Ramp, Raster and arbitrary other channels can share a socket. Channel contracts describe individual data fields; connections do not impose a single socket data type. Embedded and remote previews share graph evaluation and an exact float32 source transfer. `craft-nurbs` is a sibling path dependency in the core, with geometry adoption deferred.

## 2026-11-26 — Independent craft-nurbs Git dependency (R12.46)

**Decision:** Supersedes the sibling VectorCraft path dependency in R12.45. Resolve `craft-nurbs` from `https://github.com/iqch/craft-nurbs` through Cargo. The core continues to inherit the workspace dependency. No explicit branch or revision is selected; Cargo resolves the default branch and records the actual commit in Cargo.lock. The repository manifest and lockfile resolution could not be verified in this environment. Geometry adoption remains deferred.

## 2026-12-01 — Environment path contract, superseding R12.32 aliases

The canonical environment variables are `COMPOSECRAFT_HOME`, `COMPOSECRAFT_ASSETS`, and `COMPOSECRAFT_SCRIPTS_DIR`. Earlier references in this decision log to `CC_HOME` / `CC_ASSETS` describe superseded behavior: those aliases are no longer read. For asset-root lookup, `<COMPOSECRAFT_HOME>/assets` is primary and the `;`-separated `COMPOSECRAFT_ASSETS` list follows in order. For Python startup, all distinct `userSetup.py` files in the `;`-separated script roots and fallbacks execute once in discovery order, while all existing roots remain importable.


### Python menu and Qt window API parity (R12.69, candidate)
Expose the same public menu methods and PySide window helper names as AniCraft under the `composecraft` module. Keep Python callbacks inside the host GUI thread, separate Python callback references from egui menu rendering via data snapshots, and keep Win32 native Qt event pumping opt-in to avoid reentrant window dispatch. Use `COMPOSECRAFT_ASSETS`/`COMPOSECRAFT_HOME` without legacy `CC_*` aliases. Windows validation required before marking accepted.

## 2026-12-04 — Remove separate node catalog and simplify categories

**Decision:** No separate static Node Catalog window. The graph context menus and Tab search use the same built-in node definitions. Image owns Pan and Merge, Other owns AnimCurve and ExternalSource. There is no empty Merge category. Keep OpenFX Browser for installed plug-in discovery. The old reference-only plug-in inventory is not part of the GUI or compiled application.

## 2026-12-06 — CORE-R26 Merge and ChannelMath

**Decision:** Keep RGB/alpha compositing and per-channel operations exclusively in Craft Compositor; ComposeCraft only presents NodeOp parameters. ChannelMath has A, B and Mask inputs; all RGBA operations are independent, with an optional source-space mask. Multiply must multiply alpha and premultiplied RGB. On Top is A-over-B color confined to A alpha. Existing Mix continues interpolating against B. Validation and Git dependency refresh are required before accepting the ComposeCraft R108 candidate.
