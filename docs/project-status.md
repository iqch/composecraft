- 2026-12-06 / R108 candidate: `ChannelMath` Image node integrated with 3 inputs, independent RGBA modes and mask settings; Merge On Top exposed. Requires CORE-R26 on Git main and lockfile refresh before build. See [R108 progress](progress/2026-12-06-composecraft-r108-channel-math-merge.md).

## 2026-12-04 — ComposeCraft R103 document metadata (prepared)

In-process Python document metadata now follows AniCraft's `get_metadata()`, `set_metadata(value)`, and `update_metadata(dict)` contract and persists in project JSON as `user_metadata`. The Controller owns the data and exposes the same commands to GUI/Python/headless clients; undo/redo, dirty tracking and document snapshots cover it. It is not a rendering input and does not invalidate raster caches. Rust/Cargo and Windows GUI validation are pending; see `docs/progress/2026-12-04-composecraft-r103-document-metadata.md`.

## R95 — more usable Grade/ColorCorrect and consistent Node Graph menus

ComposeCraft GUI now exposes interactive Grade RGB values with linked additive sliders, and ColorCorrect sliders alongside exact fields. The right-click menu on nodes and empty graph space uses one shared category hierarchy and command layout, preserving the clicked-node attach/replace semantics and canvas placement. Changes are UI-only and do not change Craft Compositor's grading algorithms, graph schema or new-node availability. Static source checks and test cases added; Windows GUI/Cargo execution remains pending. See [R95 progress](progress/2026-12-03-grade-colorcorrect-context-menus-r95.md).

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

Requires published Craft Compositor CORE-R08. See [PolyCurve controls and Tune](polycurve-ui.md). Apply the core delta, check/test, publish it, then deliberately update the ComposeCraft Git dependency lockfile. No engine code lives in the GUI. The UI and core have not yet been compiled in the authoring environment.

# R12.48 — published shared rendering library

ComposeCraft consumes the public [craft-compositor](https://github.com/iqch/craft-compositor) Git repository on `main`, as does AniCraft AC-FX-R19. The independently tested baseline is CORE-R06. Ordinary application build, check and test commands do not require a local engine checkout. Cargo records the resolved commit in each application's Cargo.lock; verify the two commits match, and commit the updated lockfiles. To upgrade both applications deliberately, update their shared Git dependency together or use the engine's `scripts/bind-consumers.py` to pin both to the same verified SHA. The `core-check` and `core-test` convenience commands are for a separate, explicitly available engine checkout (`CRAFT_COMPOSITOR_HOME`), not for building the application. Rendering changes belong only in craft-compositor. No rendering algorithms, graph formats or protocols changed in this patch. The actual Git HEAD and application compilation could not be verified in the patch-authoring environment.

# Historical R12.47 — external rendering library

The sole implementation of the composition graph, kernels, packet executor, file I/O, OFX host and shared runtime now lives in the independent **craft-compositor** repository (CORE-R01). ComposeCraft is a library consumer, just like AniCraft. The standalone Viewer/Writer pipeline and its settings have also moved into the runtime; the Controller reexports settings and calls that library. UI, presets, command registry and PhotoCraft IPC remain here. At R12.47 the extracted engine initially used a sibling local dependency; R12.48 replaced that dependency with the published Git source. Use the engine's `scripts/bind-consumers.py` to pin both hosts to the same Git revision; update lockfiles through Cargo. Use `scripts\build\build.cmd core-test` against the engine checkout, not the app workspace. Do not edit the old extracted directories. Run the engine's guarded cleanup script after verifying the migration.

This patch does not alter rendering math or graph JSON. Rust compilation and dependency resolution have not been performed in the patch-authoring environment.

# Current source patch: CC-NURBS-GIT-DEPENDENCY-R12.46 — 2026-11-26

R12.45 graph evaluation and packet changes retained; craft-nurbs now resolves from its independent Git repository instead of the sibling VectorCraft checkout. Cargo resolution and Windows build pending. See [R12.46 progress](progress/2026-11-26-nurbs-git-dependency-r12-46.md) and [R12.45 progress](progress/2026-11-26-packet-parity-nurbs-r12-45.md).

# Current source patch: CC-DRAWING-NODES-R12.43 — 2026-11-26

Source patch adds Merge Swap/Behind, Shape, Ramp and PolyCurve with shared crop-aware raster generation, Viewer geometry and presets. Rust/Windows build and GUI verification pending. See [R12.43 progress](progress/2026-11-26-drawing-nodes-r12-43.md).

# Current source patch: CC-SRGB-VIEWER-R12.41 — 2026-11-26

Exact sRGB display transfer in Viewer and Reader thumbnails, and direct alpha display. Pair with AniCraft AC-FX-R16 for consistent linear processing across the embedded runtime and remote editor. See [R12.41 progress](progress/2026-11-26-srgb-viewer-r12-41.md). Windows build pending.

# Current source patch: CC-CROP-VIEWER-OFX-COMPLETE-R12.37 — 2026-11-26

R12.37 makes the remote Viewer tabs render their authored graph branches from the transferred AniCraft raster, moves fresh-raster fetch to Q, enables hover V preview inside remote Node Graph, draws a visible Crop outline with stable corner identities, and lists all declared OFX parameters including unavailable defaults and unknown widget types. R12.36 pixel format semantics remain unchanged. Static source and archive checks only; Windows Cargo build remains unverified. See [R12.37 progress](progress/2026-11-26-crop-viewers-ofx-complete-r12-37.md).

# Current source patch: CC-REMOTE-THUMB-AREA-MENU-R12.34 — 2026-11-25

R12.34 re-enables file Read thumbnails inside AniCraft editing sessions, generates the reserved AC_LAYER thumbnail from the transferred PNG, reads a separate selected-layer visible bounds sidecar to draw a thinner destination outline instead of the graph-derived output Crop outline, sets remote/session windows topmost, and paginates long OpenFX menus with More… and bounded range submenus. The source transfer metadata is introduced in AniCraft AC-FX-R11; install both together to see the layer destination boundary. Rust/Cargo and Windows GUI checks are pending. See [R12.34 progress](progress/2026-11-25-remote-thumbnails-destination-menu-r12-34.md).

# Current source patch: CC-RENAME-PRESET-LIST-R12.33 — 2026-11-25

Renames the active ComposeCraft GUI/CLI and three workspace crates from legacy package names, updates native OFX bridge symbols, embedded Python and build scripts, and replaces per-preset Apply buttons with a simple double-clickable list. JSON graph content remains unchanged. A one-time verified migration removes obsolete directories after extracting the patch. R12.32 functionality is retained. Static checks only; Windows compilation still needs confirmation. See [R12.33 progress](progress/2026-11-25-composecraft-renames-preset-list-r12-33.md).

# Current source patch: CC-ASSETS-PRESETS-CROP-R12.32 — 2026-11-25

R12.32 combines application asset paths, OFX GUI startup scanning, one-file-per-node-type JSON parameter presets and frame-key preservation, plus Pan/Merge Crop metadata handling. Native WGSL rendering is not yet implemented. Static validation only; Windows compilation and integration tests pending. See [R12.32 progress](progress/2026-11-25-assets-presets-pan-merge-r12-32.md), [presets](presets.md), and [shaders](shaders.md).

# Current source patch: CC-REMOTE-RASTER-BOUNDS-R12.31 — 2026-11-25

R12.31 adds a black/white dashed overlay for the AC_RESULT raster bounds in AniCraft remoting, uses the same crosshair point appearance for Crop as for OpenFX Point, and opens an RGB-only Viewer background picker on C while the pointer is over remote Viewer. No change to render, Crop metadata, graph serialization, or AniCraft source. The operator confirmed R12.30 is installed and works; R12.31 still requires Windows compilation and live GUI validation. See [R12.31 progress](progress/2026-11-25-remote-viewer-outline-point-rgb-r12-31.md).

# Current source patch: CC-ICON-OPEN-CLEAN-R12.30 — 2026-11-25

R12.30 assigns the supplied ComposeCraft PNG to the native window and embeds a derived multi-size Windows ICO in the executable. Opening an existing project now accepts its initial GUI layout synchronization without flagging user changes, while subsequent UI and graph edits remain dirty. Windows build and UI checks are pending. See [R12.30 progress](progress/2026-11-25-icon-and-open-layout-r12-30.md).

# Current source patch: CC-AC-RASTER-ONSCREEN-CROP-R12.29 — 2026-11-25

See [R12.29 progress](progress/2026-11-25-ac-source-onscreen-crop-r12-29.md). Initial raster transfer, V-refresh, onscreen Crop corners, and Crop metadata for AniCraft are added over the Windows-built R12.28 source baseline. Windows compilation and GUI verification of R12.29 are pending.

# Current source patch: CC-NESTED-CONTAINER-INDEX-FIX-R12.26 — 2026-11-25

After the R12.25 import fix, the Windows GUI build reaches `apps/composecraft/src/gui.rs` and fails with two E0369 errors: the editable `NodeOp::ContainerInput` and `NodeOp::ContainerOutput` variants bind `index` as `&mut usize`, which cannot be added directly to an integer. R12.26 dereferences both indices when formatting their 1-based labels. The patch does not change container evaluation, port structure, automation, or runtime algorithms. GUI and embedded runtime revision identifiers were updated. Rust/Cargo validation and Windows GUI tests are pending. See `docs/progress/2026-11-25-container-index-inspector-compile-fix-r12-26.md`.

# Current source patch: CC-NESTED-CONTAINER-IMPORT-FIX-R12.25 — 2026-11-25

The first Windows build of R12.24 fails with `E0252`: duplicated `Pixel`, `Channel`, and `Raster` imports in `crates/composition-engine/src/pull.rs`. R12.25 removes only those duplicates and updates revision metadata; nested graph evaluation, GUI and OFX implementation remain unchanged. The two related unused-import warnings are addressed by the same removal. Compile and runtime validation are pending the operator's Windows rebuild. See `docs/progress/2026-11-25-container-import-compile-fix-r12-25.md`.

# Current source patch: CC-NESTED-CONTAINER-GRAPHS-R12.24 — 2026-11-25

The current patch adds graph-level nested containers with typed Input/Output boundaries and a JSON-contained inner graph, scoped automation/Undo, in-memory execution with nested OFX, and a Node Editor breadcrumb path with double-click and A-to-parent navigation. Embedded AniCraft runtime publishes a source revision. Validation, UI integration and large-canvas ROI optimization still require Windows Cargo tests. See `docs/progress/2026-11-25-nested-container-graphs-r12-24.md`.

# Latest source patch: CC-EMBEDDED-WRITER-INPUT-R12.23 — 2026-11-25

AniCraft's Stage diagnostics show successful ComposeCraft FX execution with zero sampled RGB and nonzero alpha, including for a transparent operation `AC_LAYER → AC_RESULT`. Script persistence and editor synchronization are working and unchanged. The runtime previously asked `render_prepared_pull` for the Writer's output, which is a black preview raster until the separate Writer operation has filled its progressive buffer. Embedded processing does not use the disk Writer action.

R12.23 keeps the serialized `AC_RESULT` Writer and its output identity intact but renders from the node and socket connected to the Writer's primary input using `PacketExecutor::rgba_region_frame`, the existing GUI-independent registered engine with OFX support. Pixel data stay entirely in AniCraft. New tests cover direct float32 passthrough, Invert, preservation of transparent areas outside the layer content, and multiple render stripes. No AniCraft, third-party source, editor session, synchronization or script storage changes. The editor's black Viewer without an image source is expected in script-only mode. Cargo and real Windows Stage/OFX testing are still required. See [runtime output note](progress/2026-11-25-embedded-writer-input-r12-23.md).

# Latest source patch: CC-EMBEDDED-RUNTIME-COMPILE-FIX-R12.22 — 2026-11-24

The operator's first Windows build of R12.21 failed in `composecraft-runtime::validate_script` with E0505: the returned `script` was moved while node references were still accessed to obtain boundary IDs. R12.22 materializes a `Boundaries` value before moving the prepared script and removes the unused `GraphInputAdapter` import. No API shape, serialization, OFX behavior or AniCraft host integration changes. Source-level verification passed; Rust compilation remains unverified here because no toolchain is installed. See [the compile-fix note](progress/2026-11-24-embedded-runtime-compile-fix-r12-22.md).

# Latest source patch: CC-NODE-CONTEXT-INSERT-LINKED-DRAG-R12.20 — 2026-11-24

The per-node context menu now offers the same hierarchical scanned OFX catalog as the empty Node Graph context menu. `ofx.add` atomically accepts optional `after`/`replace` arguments, preserving the command registry and Undo behavior. Insertion below a node uses a gap of 25% of standard node width, reflowing existing downstream nodes only when they would conflict, and leaving unrelated nodes fixed. Shift/Alt modifier dragging moves reachable downstream/upstream nodes respectively; both modifiers move the union without duplicated displacement or cross-branch capture. The existing shake-to-detach and drag-splice behaviors are disabled only for modified group drags. Native OFX host unchanged. Source-level tests added; Windows Cargo build and GUI runtime are not locally verified. See [the implementation note](progress/2026-11-24-node-context-ofx-linked-drag-r12-20.md).

# Latest source patch: CC-OFX-RUST-COMPILE-FIX-R12.19 — 2026-11-24

The operator's Windows R12.18 Cargo build reports one E0277 for the pinned egui ComboBox ID salt and two E0308 errors for hidden OFX parameter membership types. R12.19 adds the Debug bound required by egui's AsIdSalt and consistently accepts BTreeSet for parameter names in the OFX inspector group and field functions, matching composition_core::ofx_hidden_parameters. No UI, graph persistence, rendering or plugin scan logic changed. Rust compilation remains unverified in the agent environment because no Rust toolchain is available; rerun scripts\build\build.cmd check followed by the normal build. All eight reported egui::Id::new deprecation warnings are addressed by switching to egui::Id::unique; the two additional occurrences in GUI tests are also updated. See [the compile-fix note](progress/2026-11-24-ofx-rust-compile-fix-r12-19.md).

# Latest source patch: CC-OFX-CONTEXT-CHOICE-PAGES-R12.18 — 2026-11-24

The new R12.18 patch adds the OpenFX plugin catalog to the Node Graph right-click menu and returns failures to the OpenFX Browser, shows source names on node input sockets, treats Page/Group OFX descriptors as layout containers, and extracts Choice options from OFX descriptor properties to build an integer-backed dropdown. See [the change note](progress/2026-11-24-openfx-context-choice-layout-r12-18.md). The last verified real OFX render is Swirl in R12.15; R12.18 native fixtures passed (24/24) on Linux, while Rust build and Windows GUI have not been checked here.

# Latest source patch: CC-OFX-POINTER-LAYER-ROUTING-R12.17 — 2026-11-24

The operator reported that wheel and mouse input inside the floating OpenFX Plugins window passed through to the Viewer below it after R12.16. The source confirmed that Viewer zoom and pan used global `pointer_hover_pos` and `smooth_scroll_delta` without verifying the owning egui layer; Node Graph had a window-specific rectangle exception rather than a general ownership check. R12.17 makes both canvases accept pointer-driven operations only when egui reports their background layer as the topmost interactable area under the pointer. The same rule guards graph history shortcuts and direct rewire/drag gesture finalization. Middle-button pan is armed only by a button press originating on the eligible canvas, so a drag begun in an overlay cannot activate the background canvas when entering its rectangle. Input outside floating windows continues working normally; the OpenFX Browser, Diagnostics, the underlying viewer render code and the global event stream are not disabled. No third-party source is modified.

The pinned egui fork's `Context::layer_id_at`, `Ui::layer_id` and `PointerState::button_pressed` APIs were inspected at their exact Cargo revision. Added GUI unit regression tests for covered/uncovered regions and middle-button gesture ownership. Static source checks passed, but Rust compilation and Windows interaction testing remain pending; see `docs/progress/2026-11-24-pointer-layer-routing-r12-17.md`.

# Latest source patch: CC-OFX-BROWSER-WIDTH-HIDDEN-R12.16 — 2026-11-24

The operator confirmed that Arena Swirl renders successfully with R12.15, but the separate OpenFX Plugins window still expands unexpectedly toward screen width after displaying the Sapphire `LoadLibraryExW failed` warning. The long binary path in the warning and other inspector reports can increase the intrinsic minimum width of egui child layouts, and this fork's `Resize` auto-expands to the preceding content minimum after manual resizing. The browser now inserts near-invisible Unicode break opportunities into **display-only** versions of long path/error tokens, constrains each column to its allocated width, and explicitly reserves the two navigation buttons in the search row. Original diagnostic strings remain unchanged for Copy and programmatic use. A new window ID avoids restoring the previously inflated width. OFX node JSON descriptions now support `"hidden"` to omit individual parameters from Properties and Viewer overlays without deleting or changing their values. The native OFX API and plugin-provided secrets are unchanged.

Native OFX rendering, image ownership, plugin loading, scan semantics and Diagnostics layout are unchanged. GUI source and regression tests were statically examined; there is no local Rust compiler or Windows GUI here. On Windows, run `scripts\build\build.cmd check`, then test repeated resize with the same missing Sapphire DLL warning and with long Inspect/Create failure text. See `docs/progress/2026-11-24-ofx-browser-width-contract-r12-16.md`.

# Latest source patch: CC-OFX-OPTIONAL-MATRIX-CONTRACT-R12.15 — 2026-11-24

The R12.14 Windows Swirl trace shows successful required Source image properties, but a missing `OfxPropMatrix3x3` is exposed to the reference editor OpenFX C++ wrapper with an invalid negative dimension (`-1`). That wrapper uses the count to decide whether an optional image matrix exists, and could attempt to read an absent matrix before requesting Output. The native property suite now writes zero into the dimension output when a property is absent, while still returning `kOfxStatErrUnknown`, preserving the failure status. A regression fixture checks the same lookup pattern, proceeds to fetch Output and renders the expected pixels. It fails against R12.14 and passes against R12.15. All 23 native C fixtures pass with GCC ASan/UBSan. Windows Cargo check and the installed Swirl DLL have not been run here. See `docs/progress/2026-11-24-ofx-optional-matrix-contract-r12-15.md`.

# Latest source patch: CC-OFX-IMAGE-ACCESS-TRACE-R12.13 — 2026-11-23

The R12.12 Windows Swirl trace shows `clipGetImage Source=0` (successful Source image acquisition), followed by Render status 4 with no Output image request. Existing image-property diagnostics were collected on image release, which can occur too late if the plug-in fails while constructing the source image. R12.13 records every Source/Output image-property read immediately, including the property name, requested type/index, return status, last failure and last read; these are appended to Render failures. It does not modify pixel format, render results, OFX feature advertisement, or the GUI browser. The actual cause remains unconfirmed. The new C fixture recreates Source success and failure before Output; 22/22 native fixtures pass under GCC with ASan/UBSan. The Windows Rust build and actual Swirl binary have not been tested. See `docs/progress/2026-11-23-ofx-image-access-trace-r12-13.md`.

# Latest source patch: CC-OFX-BROWSER-COLUMNS-SUITE-TRACE-R12.12 — 2026-11-23

The user clarified that the window expanding to the screen width was **OpenFX Plugins**, not Diagnostics. The browser had allocated two panes whose total width consumed the parent width without reserving the layout's separators and internal spacing. The browser now uses bounded, equal-width egui columns, with separately scrolled content and wrap-safe inspector text; the browser state id is updated to avoid inheriting the old enlarged size. The prior R12.11 Diagnostics line wrapping is preserved but is not claimed to resolve the browser problem.

The compositor already stores RGBA f32 internally and supplies 32-bit float OFX image planes. The native OFX host now records recent clip image acquisition/release, RoD queries and value queries in failed Render messages to distinguish a failed host suite call from the plugin's own error. No unsupported OFX feature is advertised or faked. The precise cause of Arena Swirl returning status 4 is still unknown until the real DLL is run against this build. Native C fixtures pass 21/21 under GCC ASan/UBSan. Rust GUI compilation and Windows runtime are not verified here. See `docs/progress/2026-11-23-ofx-browser-columns-suite-trace-r12-12.md`.

# Latest source patch: CC-DIAGNOSTICS-WRAP-R12.11 — 2026-11-23

Diagnostics log lines now use explicit wrapped monospace labels inside the existing vertical scroll area. The previous one-line labels enlarged the floating egui window after manual resizing when a long OFX diagnostic arrived. This patch changes presentation only; OFX rendering and the unresolved Arena Swirl status 4 are untouched. Source-level verification passed; Windows Rust build and GUI runtime remain unverified. See `docs/progress/2026-11-23-diagnostics-wrap-r12-11.md`.

# Latest source patch: CC-OFX-BROWSER-RESIZE-TRACE-R12.10 — 2026-11-23

OpenFX browser dimensions now remain bounded and user-resizable, with independent scrolling and a reset of the old oversized window state. The native OFX host records missing image/clip/parameter properties during failed rendering; these are probes, not a proven cause of Arena Swirl status 4. No multi-plane support is advertised. See `docs/progress/2026-11-23-ofx-browser-resize-trace-r12-10.md`. Native fixtures 19/19 passed with GCC ASan/UBSan; Rust/Windows GUI and Arena validation pending.


# Latest source patch: CC-OFX-BROWSER-HOST-R12.9 — 2026-11-23

The OpenFX browser separates its tree and searchable catalog from a scrolling results/diagnostics panel. Card3D parameter descriptors now provide an empty `OfxParamPropHint`, and project extent is available before `CreateInstance` for CheckerBoard. Status 5 from Anaglyph remains a separately diagnosed unsupported context, not a confirmed host property defect. Nineteen native C tests pass under GCC ASan/UBSan; Windows Rust build and live OFX tests have not been run. See `docs/progress/2026-11-23-ofx-browser-host-r12-9.md`.

# Latest patch: CC-OFX-CONTEXT-NEGOTIATION-R12.8 — 2026-11-23

Native OpenFX initialization now matches a plug-in's declared contexts against the host contexts, attempts Filter, General, and Generator in that order, and retries with a clean descriptor only when `DescribeInContext` declines a context with missing-host-feature or unsupported status. Partial clip and parameter declarations from a declined context are discarded before the next attempt. If every context declines, the error now names each attempted context, action status, and last unknown parameter/clip/descriptor property where available. Missing-property probes can be optional and are not independently proof of root cause. All 16 native fixtures pass GCC ASan/UBSan; the two new context tests fail with the previous R12.7 host and pass with R12.8. No Windows Rust compilation or live Card3D binary validation performed. Existing G'MIC full-frame behavior is untouched. See `docs/progress/2026-11-23-ofx-context-negotiation.md`.

# Latest patch: CC-OFX-COLOR-CONTROLS-R12.7 — 2026-11-23

OFX controls JSON supports RGB/RGBA `"color"`, movable with Shift in Viewer, and valid JSON descriptors also configure Properties widgets. Unspecified fields keep previous editors; invalid JSON is preserved and disables onscreen controls. Host supplies standard RenderQualityDraft=0 and optional Vegas RenderQuality empty string to improve Arena compatibility; real Arena Swirl status remains unverified. Native C tests pass 14/14 under GCC sanitizers; Windows Rust build and GUI test pending.

## Current candidate: CC-OFX-SEQUENCE-CONTRACT-R12.6 (2026-11-23)

Fixes a missing mandatory property in OpenFX sequence-render action arguments and distinguishes errors at BeginSequenceRender, Render and EndSequenceRender. The previous reported Arena Swirl status 4 might have originated in BeginSequenceRender; the source confirmed the missing property in archived reference release OpenFX Support. Red/green C fixture confirms this contract defect, and all 14 native fixtures pass under sanitizers. Actual Arena.ofx and Windows Rust compilation are unverified.

## CC-OFX-DESCRIPTOR-ARRAYS-R12.4 — Arena descriptor array compatibility

Corrects the reported `OfxActionDescribe` status 4 for `net.fxarena.openfx.Arc` at the property-store contract: `OfxImageEffectPropSupportedContexts` must exist as an initially empty string array. `SupportedPixelDepths`, choice options and page children have the same semantics. A regression fixture reproduced the failure on R12.3; 11 native tests pass with ASan/UBSan after the patch. Actual Arena.dll loading on Windows and Cargo tests are pending; the established G'MIC profile is unchanged.

## CC-OFX-ARENA-COMPAT-R12.3 — descriptor defaults, Message V2 and failure trace

The installed Arena `Morphology` plugin reports `kOfxStatErrMissingHostFeature` at `OfxActionDescribe` after successfully loading. The last reported unavailable `OfxHWndInteractSuite v1` is optional in the supplied archived reference release OpenFX Support implementation and must not be implemented as a dummy. The independently authored C host now initializes standard OpenFX effect-descriptor defaults (labels, grouping, thread-safety, instance/host-frame-threading, overlay pointer and other schema fields), exposes real Message Suite V2 persistent-message functions, and executes every requested multithread callback index sequentially. A failed Describe reports the last unknown host/effect property, if any, explicitly warning that optional probes may also appear. G’MIC's working RGBA/full-frame profile is untouched. Ten native C fixtures pass on Linux under GCC ASan/UBSan. Loading the actual Windows `Arena.ofx` binary and building Rust are still unverified. See `docs/progress/2026-11-23-ofx-arena-descriptor.md`.

## CC-OFX-HOST-PROPERTIES-R12.2 — native OFX host contract

The user-supplied archived reference release source reveals that VegasKeyframeSuite is optional for the OpenFX Support Library and is disabled in the reference reference editor host. The current `eu.cimg.Inpaint` `OfxActionLoad` status 4 may instead be caused by incomplete required host properties. The native C host now fills those properties conservatively, with a regression fixture that fails before the fix and passes after it. All eight native C fixtures passed ASan/UBSan; real CImg and Windows Rust compilation remain unverified. See `docs/progress/2026-11-23-ofx-host-properties.md`.

## 2026-11-23 — CC-ONSCREEN-TOGGLE-DRAG-R12.1

The Viewer onscreen toggle now uses the same compact label-left / value-right layout as the slider, with a centered checkbox indicator near the value. Shift+drag moves each toggle independently through the existing OFX onscreen-control position map without modifying its parameter value or invoking render commands. Ordinary click toggles the parameter as before. Shared normalized drag calculations are covered by GUI unit tests. This patch is based on R12; Rust compilation and interactive Windows checks remain pending. See `docs/progress/2026-11-23-onscreen-toggle-shift-drag.md`.

## 2026-11-23 — CC-RASTER-IO-FORMATS-R12

The file Reader/Writer now use explicit per-extension decoding for PNG, JPEG, TIFF, BMP, TGA, WebP and EXR; Writer exports RGBA16 TIFF and linear float RGBA EXR, with 8-bit LDR output for the other formats. Regression tests cover scanline write/read round trips and HDR/sample format behavior. OIIO Rust bindings exist but are not linked: they require a separate native OIIO installation and DLL packaging. Writer encoding/bit-depth selection is intentionally deferred; format is inferred from the filename for now. Rust compilation and GUI/CLI runtime verification on Windows remain pending. See `docs/progress/2026-11-23-raster-io-formats.md`.

## 2026-11-23 — CC-OFX-AUTO-CONTROLS-R11

OFX nodes now retain a JSON onscreen-controls description; Load Controls fills the dictionary of parameter names with blank descriptions. Parsed slider, point, toggle, dropdown and area controls bind to loaded OFX parameter values and write through the shared controller. Layout-only metadata does not invalidate rendered frames. This source revision is uncompiled in the authoring container; Windows Cargo checks and UI/OFX testing remain pending. See `docs/progress/2026-11-23-ofx-auto-controls.md`.

## 2026-11-23 — CC-PAN-MOVE-SOURCE-CENTER-R10.3

The Pan `move` onscreen point is now centered on the **input raster** instead of the Viewer/Writer canvas. The marker follows Pan zoom about `zoom_origin`, and dragging subtracts the transformed source-center anchor so that zero move still means zero translation. The source extent uses the compositor's existing node-output size resolver and a GUI cache keyed by the upstream dependency graph and frame. Pan pixel execution, serialization and stored move values are unchanged. Source and unit checks were added; Rust compilation and Windows GUI testing remain pending. See `docs/progress/2026-11-23-pan-move-source-center.md`.

## 2026-11-23 — CC-VIEW-DEPS-ENTER-READER-CACHE-R10

Viewer invalidation is now based on the selected output's upstream dependency signature rather than every global graph revision. Writer progress remains output-scoped; the background task survives unrelated edits. Numeric Properties controls commit only on Enter and Reader decoding uses a bounded shared cache (8 frames / 256 MiB, file timestamp and length validation). See `docs/progress/2026-11-23-viewer-dependencies-number-commit-reader-cache.md`. Windows compilation and runtime verification are pending.

## Latest source revision: CC-OFX-WRITER-SERIAL-R09.3 (2026-11-23)

The Windows operator confirmed G'MIC rendered in R09.2 but reported a hang and native `0xC0000005` access violation inside `libstdc++-6.dll` after adding a Writer. This patch serializes all native OFX library lifetimes, including scan, describe, extent/ROI, render and plugin destruction, through a process-wide mutex. The automation controller also serializes Writer background previews and disk-queue jobs, cancels stale preview tasks after render-affecting commands, and checks cancellation immediately before a queued worker starts. This avoids overlapping native plugin use without blocking the GUI while waiting for a cancelled render to finish. The existing G'MIC RGBA/full-frame compatibility path remains unchanged. New Rust concurrency and cancellation regression tests are included. Windows Rust builds, real G'MIC/Writer tests and leak/stack diagnostics remain pending; the event log does not prove the crash cause. See `docs/progress/2026-11-23-ofx-writer-serialization.md`.

## Latest source revision: CC-OFX-SAFE-NEGOTIATION-R09.1 (2026-11-23)

The R09.1 safety hotfix reintroduces per-clip validation of `GetClipPreferences`. R09 could accept Alpha requested by a plugin whose clip declared RGBA only; the host would then allocate a one-channel buffer despite a component contract mismatch. The Windows operator reported a hang and eventual process crash after R09, without a dump. The new safety gate rejects such requests before rendering. This is a rollback of unsafe negotiation, not a fix for G'MIC Chessboard compatibility. See `docs/progress/2026-11-23-ofx-safe-negotiation.md`.


OFX clip preference negotiation now accepts host-supported RGBA/RGB/Alpha float32 layouts even when a plugin's clip descriptor advertises a narrower initial component set. This fixes the validation failure `OFX clip Output requested unsupported components 'OfxImageComponentAlpha'` seen with G'MIC Chessboard; it does not guarantee the subsequent plugin render succeeds. A regression fixture for RGBA-advertised/Alpha-requested and RGB-requested variants failed on the former host and passes with the fix, alongside existing native C tests under ASan/UBSan. Windows Rust compilation and third-party G'MIC runtime checks remain pending. See `docs/progress/2026-11-23-ofx-component-preferences.md`.

## Latest source revision: CC-OFX-WINDOW-FORMATS-R06 (2026-11-22)

The OpenFX plugin browser no longer disables Node Graph wheel zoom, middle-button pan, V/X hover shortcuts or graph-local history shortcuts outside its floating window. Browser-owned pointer events are excluded using the actual window rectangle rather than treating the entire application as modal. Native OFX clip negotiation supports float RGBA, RGB and Alpha pixel component layouts, with explicit row-byte and image-property contracts and packing/unpacking at the RGBA internal boundary. Unsupported pixel depths and unrecognized component layouts continue to fail with the requested value in diagnostics. Native C fixture tests cover RGBA, ROI, RGB and Alpha with GCC sanitizers; application-level Rust and actual third-party G’MIC rendering remain unverified pending Windows testing. See `docs/progress/2026-11-22-ofx-window-formats.md`.

## Latest source revision: CC-READER-FIT-R05 (2026-11-22)

Read-node thumbnails now fit the entire input image inside a 148×75 preview without distorting its aspect ratio. Empty margins and alpha still use the checkerboard. The Reader's underlying raster size, graph output, and Viewer/Writer behavior are unchanged. New geometry tests cover square, landscape, portrait, exact-fit and empty input dimensions. The revision identifier was updated in GUI diagnostics. Rust GUI compilation remains pending Windows validation. See `docs/progress/2026-11-22-reader-thumbnail-fit.md`.

## Latest source revision: CC-OFX-PULL-R04.2 (2026-11-22)

This warning-cleanup patch removes two unused imports from `composition-core`, one unused import from `composition-node-merge`, two unnecessary `mut` bindings from `composition-node-basic`, and one unused Rust FFI declaration from `composecraft-ofx`. The native C function remains available and unchanged. No render algorithms, node API contracts, project formats or OFX ABI were changed. The revision marker in GUI diagnostics was updated. Windows Cargo validation of R04.2 is pending. See `docs/progress/2026-11-22-ofx-pull-r04-2-warnings.md`.

## Latest source revision: CC-OFX-PULL-R04.1 (2026-11-22)

This patch repairs Rust error E0425 in `composecraft-automation/src/lib.rs` by importing `composition_core::PreparedGraph` (used in `ActiveWritePreview`). The type and crate dependency already existed in R04. GUI revision labeling is updated; rendering behavior is unchanged. Windows Rust compile/test is pending. See `docs/progress/2026-11-22-ofx-pull-r04-1-compile-fix.md`. 

The active application, CLI and progressive PhotoCraft Composition renderer use `composition-engine::PacketExecutor`. `composition-core` no longer contains its former separate graph evaluator. The `compositor-core`, `composecraft-core` and `composecraft-render` compatibility wrapper crates are excluded from the Cargo workspace and no active crate depends upon them. The application source uses `composition-core` and `composition-engine` directly.

An independent `composition-node-ofx` kernel is registered for OFX. The native host supports negotiated output region of definition, declared output tiles and input RoIs (with input strides and bounds), RGBA float32 clip preference validation and rejection of unsupported temporal frame requests. For effects that do not advertise tile support the kernel evaluates a complete image once per node/frame/generation and serves requested strips from its cache. The file adapter reads and writes BMP, TIFF, TGA, WEBP and EXR in addition to PNG/JPEG. More details: `docs/progress/2026-11-22-ofx-pull-unification.md`.

**Validation:** native C fixture with GCC ASan/UBSan passed, including RoD, input RoI and tile processing. Rust compilation and full application/GUI tests have not been run because Cargo and rustc are unavailable in the authoring environment. Third-party OFX compatibility, persistent plugin instances, temporal effects, custom components, OFX 1.5 features, abort callbacks and safe plugin sandboxing remain unverified or unsupported.

# Current patch: CC-OFX-PULL-R04 — 2026-11-22

This source patch adds press-and-hold `V` temporary Viewer previews and fixes inherited raster dimensions in the legacy evaluator, notably for Grade/ColorCorrect/Merge chains with BMP/TIFF/EXR Readers. The new Viewer exists only in a copied graph and does not affect project persistence or Undo. The pull render path remains as implemented in `composecraft-20261122_1823.zip`. Rust/GUI compilation and runtime validation are pending Windows checks; see `docs/progress/2026-11-22-v-hold-raster-size.md`.

---

# ComposeCraft block inspector and configurable icon lookup — 2026-11-22

The current source patch gives each pinned/selected inspector block its own Controls/Node Info tab, persists those tabs per node in the UI document, removes the general Properties header and repeated Name/Inputs fields, adds rounded node-colored cards with 4px outer spacing and full-width headers, and leaves node pinning/activation semantics intact. No button icon names have yet been selected.

`apps/composecraft/src/icon_assets.rs` resolves requested icon names through the canonical resolver: `<COMPOSECRAFT_HOME>/assets/icons` first, then semicolon-separated `COMPOSECRAFT_ASSETS` entries (which may be asset roots or `icons` directories). The deprecated `CC_HOME` and `CC_ASSETS` aliases are not read. SVG is preferred over PNG in each directory. `egui_extras` file, image and SVG loaders are installed at application startup, and an icon is displayed through `IconAssets::show` once the operator maps names to controls. This introduces GUI-only dependencies and updates the Cargo lockfile automatically at the next Cargo invocation; no new rendering-core dependency is introduced.

The general raster output contract contains `raster`, `raster info` and `dirty`. Generic raster producers no longer emit an automatic `size` channel. The optional explicit `size` (`int[2]`) channel and its legacy JSON-array adapter remain available to graph nodes such as Fit. Rust compilation and GUI smoke testing are pending on the Windows machine.

---

# ComposeCraft five-node pull pipeline — 2026-11-22

The in-progress pull-IO patch now includes independently compiled Invert and Exposure kernels. `composecraft-automation` routes supported Reader / Invert / Exposure / Writer / Viewer PNG/JPEG paths through the shared packet executor, including Writer progress and dirty subscriptions. The new five-node test is in `crates/composecraft-automation/src/io_pipeline.rs`. Compilation and GUI testing remain pending on Windows. See `docs/composition-three-node-prototype.md`.

---

# ComposeCraft Timeline event channel — 2026-11-22

The current incremental patch introduces an invisible `timeline.frame` source, opt-in GUI node subscriptions, and `composition-engine::EvaluationContext` for selecting the evaluation frame. See `docs/timeline-frame-channel.md`. Source validation is static only; Windows compilation and smoke test pending.

---

# ComposeCraft — current work 2026-11-22

The most recent source patch in this workspace separates the shared computation code into `composition-core` and `composition-engine`, while preserving the old `compositor-core`/`composecraft-render` crate names as compatibility facades. The Windows `composecraft.exe` and `nr.exe` filenames and existing PhotoCraft IPC protocol are unchanged; visible GUI branding becomes ComposeCraft. This is an authored source update, **not a locally compiled or Windows-tested build**. Run `scripts\build\build.cmd core-check`, `core-test`, then `check`/`test` before the full GUI build. Details in `docs/composition-core-engine.md`.

The first migration connects the PhotoCraft editor-session stripe path and the regular controller's built-in CPU nodes to the new engine. OFX remains on its explicit full-frame adapter. The core JSON adapter also accepts the legacy saved project envelope and retains the `ui` layout metadata; USD composition and temporal/ROI-aware OFX are future work.

---

## 2026-11-22 — OFX execution diagnostics (R08)

Source patch `CC-OFX-RENDER-TRACE-R08` adds opt-in execution tracing in the existing Diagnostics window. Reachable OFX nodes, extent/ROI, native render results, errors and sampled output pixels are now visible when capturing and refreshing Viewer. This is a diagnostic patch; Rust compilation and real plugin runtime tests are pending on Windows. See `docs/progress/2026-11-22-ofx-render-diagnostics.md`.

# Project status / cross-agent handoff

**Latest authored patch: 2026-11-21 — Viewer redraw isolation, bounded Read-frame cache and Timeline spacing.** The operator confirmed the prior GUI ran and supplied performance feedback after loading a large image. This patch is layered on the 15:28 topology update and 15:35 compiler fix; it has not been compiled or runtime-tested in the authoring environment. See the latest progress entry at the end of this file.

The latest edits change `apps/composecraft/src/gui.rs`, `apps/composecraft/src/gui_document.rs` and `crates/composecraft-automation/src/lib.rs`. Read `docs/gui.md` for expected controls and `docs/progress/2026-11-21-inspector-timeline-document-workflow.md` for acceptance scenarios. Build with `scripts\build\build.cmd rebuild`, then `test` and `run`. If the operator reports compiler diagnostics during an active task, incorporate the fix into that task unless they explicitly request it immediately; if no active task exists, fix the error promptly.

# Project status / cross-agent handoff

**Snapshot: 2026-11-21 — UX, connector placement, extended image formats, overlay timeline and render-queue patch prepared.** The operator confirmed that the earlier GUI built and rendered on Windows. The changes described here have **not** been compiled or launched in the agent container because `cargo`/`rustc` are unavailable.

## Current architecture

| Component | Source | Status |
|---|---|---|
| Independent processing core | `crates/compositor-core` | Typed graph, float-linear RGBA evaluator; no GUI or filesystem policy |
| Automation/controller | `crates/composecraft-automation` | Graph, project serialization, Read/Write, queued render jobs, JSON command API, authenticated localhost remoting |
| Main application | `apps/composecraft` | egui GUI, node editor, viewer, editor metadata, embedded Python, CLI |
| PhotoCraft FX adapter | PhotoCraft repository | Planned, not implemented |
| Native OFX, OCIO, GPU rendering, MCP, binary socket I/O | — | Planned, not implemented |

## Current patch work

The legacy ComposeCraft GUI and its sequence parser are behavioral references, not copied sources. Changes include far-right AniCraft-style API menu widget; movable connector ports with equal-spacing and project persistence; duplicated nodes retaining connector geometry; slim swappable splitters; Read/Write dialogs, limited sequence-style sequence expressions and 7 image-format families; Read thumbnails with checker and RGBA color swatches; last-menu Help; a larger history-enabled Python console; Viewer-edge hover/pinned timeline; and a controllable, color-coded render queue.

Project UI settings persist in `project.save` JSON under `ui`. New controller commands are `project.ui.get`, `project.ui.set`, `graph.duplicate`, `render.pause`, `render.resume`, `render.remove`, `render.retry` and `render.clear_completed`. The GUI is still not a faithful copy of all original Qt docking facilities; PhotoCraft's exact color picker and AniCraft's exact docking and runtime integration have not been transplanted.

## Source and validation boundaries

- Previous user feedback: GUI launched and rendering worked after build-cache script correction. This applies to the earlier source revision only.
- The latest `composecraft-20261121_0111.zip` previously updated the Windows build script; preserve source hash checking, `rebuild` and diagnostic logs.
- Current modification changes the app Cargo dependencies (`rfd`), image codecs (`image` features), GUI files, automation commands and documentation. Cargo may need to fetch additional crates.
- Static validation checked bracket balance of changed Rust files and consistency of project paths. **Rust compilation and runtime acceptance are pending user feedback**.
- Current source restrictions: no code comments; complete replacement files in root-relative ZIP patches. The response archive remains enabled for this ComposeCraft chat.

## Next handoff sequence

1. Read `AGENTS.md`, this status, `docs/gui.md`, `docs/io-transports.md` and `docs/progress/2026-11-21-ux-ports-io-render-queue.md`.
2. Install the current patch over the ComposeCraft workspace and run `scripts\build\build.cmd rebuild`, `test`, then `run` on Windows. Fix actual compile errors from the supplied log rather than speculating.
3. Inspect Ctrl-drag connector placement and JSON document roundtrip, native image dialogs, TIFF/EXR encoding, timeline hover/Pin and queue retries.
4. For **exact** AniCraft REPL parity, compare with the operator's latest local `src/python.rs` and GUI integration; the publicly available fork was reviewed and its `InteractiveConsole` interaction model has been adapted to ComposeCraft. For PhotoCraft picker parity, the supplied PhotoCraft archive provides `craft::color_ui::ui::ColorPickerDialog` but its hosting integration needs an independent reference editor adapter.
5. Expand automated regression tests once the Rust compiler and UI harness are available.

## 2026-11-21 — timeline ruler, graph cable editing, viewer numbering and node catalog

**Patch prepared; Windows compilation and operator GUI tests pending.** This iteration adds a genuine ruler with scrubbing and a playhead in the overlay, decouples playback from overlay visibility, paints orthogonal cable routes, implements drag-to-detach/rewire, and supports insertion of disconnected one-input nodes onto existing cables. Node descriptions and header color overrides are now serialized in the graph and copied on duplicate. Viewer nodes carry visible ordinal indices and can be selected using digits while the viewer is hovered. The GUI exposes a searchable inventory of 572 archived reference release plugin documentation entries with disabled unsupported entries. This inventory is not a new OFX plug-in host. New controller commands: `graph.style` and `graph.splice`.

Local tests added for core splice atomicity, backward-compatible serialized style, agent-command duplication, orthogonal wire route geometry and crossing detection. Rust compilation was not available in the authoring environment; verify with `scripts\build\build.cmd rebuild`, `test` and an interactive GUI run. Existing advanced limitations (full OFX, multiple viewer inputs, Dope Sheet and Curve Editor) remain unchanged.

### 2026-11-21 — Reference/output/OFX patch pending build

New source patch adds namespace references, black placeholders, multi-output graph schema, `graph.replace`, an initial installed-OpenFX binary inventory, node context actions, and GUI polish/unsaved guard. The OpenFX processing host is not implemented. Auxiliary output evaluation is not implemented. Windows build/test/run pending. See `docs/references-and-ofx.md` and `docs/progress/2026-11-21-references-ofx-graph-gui.md`.

## 2026-11-21: OpenFX CPU host implementation

The latest patch extends `composecraft-ofx` beyond binary inventory with OFX V1 property, parameter, image-effect, memory, multithread, message, progress and timeline suites, selected OFX action lifecycle, basic numeric/string parameter overrides, clip discovery, full-frame CPU RGBA float image buffers and graph-side render dispatch. A native test plugin runs a gain operation correctly under GCC/ASan/UBSan. The Rust application has not been compiled or exercised on Windows for this patch.

The `compositor-core` rendering interface remains application-independent and accepts an injected external effect callback. New node parameter overrides serialize with a default empty map for compatibility. JSON API additions: `ofx.describe`, `ofx.parameter.set`. The local authenticated TCP allowlist blocks direct creation or replacement of OFX nodes and does not expose plugin loading.

Do **not** describe this as full OpenFX interoperability. Descriptor/instance isolation, keyframe animation, clip preferences, host scheduling, GPU and extended suites remain incomplete; see `docs/ofx-host.md` and the acceptance checklist there.

## 2026-11-21: pipeline topology interactions pending Windows validation

The current patch modifies `compositor-core`, `composecraft-automation`, and GUI. Node removal bypasses the first input; context-menu insertion redirects original downstream consumers; holding a dragged node on a cable for about 450 ms splices it; shaking supports default, Ctrl and Alt detach modes; the Center Node eye button moves to Controls before the node name. Controller operations are atomic and undoable, with regression tests for branching, multi-output routing, insertion, detach modes and history. GUI runtime behavior and Rust compilation have not been verified in this environment. Run `scripts\\build\\build.cmd rebuild`, `test`, and `run` on Windows; submit the generated build log if compilation fails.

## 2026-11-21 — Read performance and Timeline spacing

The previous `15:35` patch fixed two `compositor-core` compile errors. This update builds on the `15:28` topology patch and the `15:35` core fix; it does **not** replace those operations with an older version.

A GUI performance regression was identified in source code: `save_ui_document()` updates the controller's general document revision when node positions or splitters change, and `update_preview()` had been using that revision to rerender the entire image and invalidate Read thumbnails. The controller now exposes a separate `render_revision()` that advances only on pixel-affecting edits or history restore. GUI-only changes (`project.ui.set`, `graph.rename`, `graph.style`) do not invalidate rendered pixels. Read frames are cached by resolved filename, size, file length and modification timestamp in a process-wide bounded LRU (at most 4 entries and 192 MiB of cached pixel buffers). Missing/broken Read thumbnails are retried only after a render-relevant revision change.

The Timeline pin button no longer has a tooltip. Its overlay is 62 logical pixels high (or less on a small viewer), with vertical spacing removed in the overlay and workspace so the lower gap is reduced to the required divider only.

Installed OFX search directories are configured with `OFX_PLUGIN_PATH` (Windows: semicolon-separated directories), plus `CommonProgramFiles\OFX\Plugins` and `C:\Program Files\Common Files\OFX\Plugins` automatically. The environment variable was already implemented before this patch.

Regression tests were added for render revision separation and cached Read-frame identity. **Rust compilation, GUI runtime behavior and performance measurements have not been tested in the authoring environment**. Known remaining limits: the first large-file decode and the synchronous first Viewer render can still block the UI; true background rendering, tile caches and GPU processing are future work.

## 2026-11-21 — X node bypass integrated with pending performance work

The next combined patch contains the Read-frame cache and GUI-only invalidation improvements described above, plus an `X` shortcut to toggle a node's disabled state when hovered in Node Graph. The core evaluates disabled nodes by directly forwarding the first input to the primary output, using opaque black when no primary input is connected, and does not invoke OpenFX processors for disabled nodes. The node state serializes as `disabled` with a backward-compatible default of `false`; it is preserved by duplication and Undo/Redo. The command `graph.bypass` is available to the shared controller and authenticated local control. Disabled nodes render with gray headers/borders. Static checks and new unit tests have been prepared, but Windows compilation and runtime validation remain outstanding.

## 2026-11-21 — GUI pointer placement, splitter correction and console separation

The latest patch targets three reported GUI issues: shortcut-created nodes previously appeared at preset document positions, the splitter could oscillate between collapsed and expanded states during a single drag, and the Windows GUI opened an unwanted console window. The GUI now converts pointer coordinates with the graph pan and zoom, remembers split drag origins and terminates drag state on mouse release, and starts via a Windows-subsystem GUI binary. Terminal/headless operations have a separate console-subsystem `composecraft-cli` binary sharing the same Rust library. Regression tests cover pointer conversion and fixed-origin split size calculation. Actual Windows build and manual behavior checks remain pending.

## 2026-11-21 — Tabbed bottom tool dock and sizeable Python editor

The shortcut positioning, splitter drag lifecycle, and separate GUI/CLI Windows executables from the same work package are now joined by a docked Python Console and Render Queue beneath Viewer/Node Graph. The console contains a scrollable transcript and a separate, multiline editing region sized to fill the remaining panel or floating window. The Render Queue uses the same content in either dock or optional floating window. Tab visibility, active tab and dock height are serialized in the GUI document; backwards-compatibility tests use the old layout format. This code has passed static consistency checks only; actual Cargo compilation and Windows GUI testing remain pending.


### 2026-11-21 — OpenFX creation diagnostics

An OFX Add failure now appears in the OpenFX browser itself, not only in the global status line. The report identifies the plugin binary, action and underlying error; it can be copied to the clipboard. Inspect probes the descriptor without creating a node. The native host reports the failing lifecycle stage, OFX status and (when available) the last requested unsupported suite. Successful Add selects the new node and positions it in the graph viewport. Windows Rust compilation of this change is still pending.

## PhotoCraft Composition editor bridge (2026-11-21)

ComposeCraft now has a `nr` GUI binary with `--composition-session`, the `composecraft-composition` IPC crate, mandatory protected Reader/Writer nodes, graph synchronization, a progressive 16-row Rust-node render path and local preview. OpenFX effects are explicitly rejected by this stripe renderer until ROI support is implemented. PhotoCraft's current output-stripe cache is not yet integrated into its layer compositor. See `docs/integration/photocraft-session.md` for protocol and validation. The GUI also defaults to Viewer/Node Graph/Properties only, suppresses OpenFX dialog mouse-wheel leakage and enlarges the plugin browser. This source update has not yet been built on Windows.

---

## ComposeCraft GUI polish — 2026-11-22

The latest source update makes IPC Diagnostics conditional on `CC_DIAG_WINDOW`, reorganizes the main menus, persists up to four recent project files, renders ANSI/Rich-style colored Python output without echoing prompts, and establishes the initial new-project GUI layout as a clean baseline. See `docs/progress/2026-11-22-composecraft-gui-polish.md`. This patch has not been compiled in the authoring environment.

---

# Pan onscreen controls and Node Graph history — 2026-11-22

An experimental Pan node and declarative onscreen-control descriptors are now present in the source tree. Pan has one raster input and produces a same-size raster via zoom-around-origin then move, with ROI pull and bilinear filtering. The GUI renders two point controls plus a zoom slider only for the selected node. Controls do not animate and never own parameter state; the graph is authoritative. Shift+drag repositions only the slider's UI. Node Graph now accepts unmodified U for Undo and Y for Redo while hovered. The implementation is source-only and awaits Windows Cargo checks and a live GUI test. See `docs/onscreen-controls.md` and `docs/progress/2026-11-22-pan-onscreen-nodegraph-shortcuts.md`.

## 2026-11-22 — Merge, Grade and ColorCorrect pull conversion

Source-authored patch introduces dedicated pull/ROI raster kernels for Merge, Grade and ColorCorrect, reusing original color math, adds the Merge A/B raster-format-source selector (default B), and extends source/format resolution for two-input merge chains. Tests cover old JSON compatibility, mixed-size merge, pixel output and metadata. This work is **not compiled or runtime-tested** in the authoring environment: run Windows `core-check`, `core-test`, `check` and GUI smoke testing. See `docs/progress/2026-11-22-merge-grade-colorcorrect-pull.md`.

## 2026-11-22 — OpenFX identifier tree and wildcard search, R07

The GUI OpenFX plugin browser now builds a namespace tree from dotted identifiers returned by `ofx.scan`, with collapsible groups and per-effect Add/Inspect. Case-insensitive wildcard Find (`*`, `?`), matching counts, cyclic Prev/Next, Enter/Shift+Enter and automatic reveal/scroll are implemented in `apps/composecraft/src/ofx_browser.rs`. The plugin loader, processor and render path are not modified. Behavioral tests cover namespace grouping, wildcard matching, navigation and path expansion; compilation and GUI verification on Windows are pending. Revision: `CC-OFX-TREE-SEARCH-R07`.

## 2026-11-23 — G'MIC legacy RGBA host compatibility, R09.2

Revision `CC-OFX-GMIC-RGBA-COMPAT-R09.2` isolates the compatibility behavior used by the earlier full-frame OFX host for `eu.gmic.*`. It keeps the unified `PacketExecutor` and native `composecraft-ofx` bridge, but advertises RGBA float32 only, disables tiles and bypasses `GetClipPreferences` for this plugin family. Non-G'MIC plugins retain strict R09.1 negotiation. Seven C native fixture tests passed under GCC with AddressSanitizer and UndefinedBehaviorSanitizer. The real G'MIC plugin and Rust application have not been executed on Windows; the operator must validate runtime behavior and report any remaining diagnostics or crash dump.

## 2026-11-23 — Arena render status 4 and cascading errors, R12.5

On R12.4 the operator confirmed that Arena Swirl creates a node but fails inside native Render with status 4. The current host omitted `OfxImagePropUniqueIdentifier` from image properties, required by the reference implementation's OFX Support `ImageBase`. R12.5 adds image identity metadata, a red/green native test, and a GUI failure gate that prevents repeated identical Viewer computations after a native error while preserving live updates on successful outputs. Rust/Windows runtime verification remains outstanding; see `docs/progress/2026-11-23-ofx-arena-render-guard.md`.

## 2026-11-23 — R12.14 Image-property chronology and exception-safe lifetime

The R12.13 Windows Swirl report confirms successful `clipGetImage Source=0`, failure of `Source.OfxPropMatrix3x3 double[0]` with status 3 (unknown property), and Render status 4, without an Output fetch. The causal link between the matrix probe and the plugin's failure remains unverified. R12.14 now traces the first failed image-property lookup and an ordered read history instead of only the final lookup. The host also recovers `clipGetImage` allocations left un-released when a C++ wrapper constructor throws. The native regression deliberately leaves Source unreleased and checks reclamation. 22/22 native fixtures passed with GCC and ASan/UBSan. Windows Rust build/real Arena DLL rendering remain pending. See `docs/progress/2026-11-23-ofx-image-lifetime-contract-r12-14.md`.

## R12.42 — Pan Move in AniCraft remoting

Pan's Move marker requires the full upstream raster dimensions, not the displayed Crop extent or the project defaults. In AniCraft remoting the saved AC_LAYER reader is a placeholder without a usable file path. The GUI now resolves Pan/Crop input dimensions through the same transient graph used by the remote Viewer, with AC_LAYER bound to the transferred PNG. The shared Controller exposes a read-only transient raster-dimensions query; no saved graph or parameters are changed by the query. The input extent cache is invalidated on every accepted raster transfer, including refresh by Q. The existing marker anchor and drag transform remain unchanged. The independent branches retain their own sizes. Added a regression test with a PNG, an empty AC_LAYER Reader, an intermediate Invert, and an independent Background. Windows Rust compilation and interactive validation are pending.

## R12.44 — Curve/Ramp data and vertex editing

R12.43 drawing nodes now expose structured output packets and a backward-compatible graph migration. Conical stops are angular; PolyCurve insertion snaps to nearby edge interiors or inserts at the actual position. Automatic post-delete and post-history GUI layout writes no longer create a separate Undo operation. Rust/Windows validation remains pending. See `docs/progress/2026-11-26-curve-ramp-data-undo-r12-44.md`.

## R12.52 — automatic Craft Compositor Git updates

Every application build/check/test/run mode that calls `VERIFY_SOURCES` first resolves the latest published `main` of `iqch/craft-compositor` with `cargo update -p composition-core`. All workspace dependencies from that Git source are resolved together by Cargo. A missing lockfile is generated once. This does not run an unrestricted `cargo update`; the resolver may still change other packages when required for compatibility. The lockfile is included in the existing source fingerprint, so dependency changes are visible before compilation. No automatic clean or local engine checkout is required. A failed update stops the build and is captured in its usual diagnostic log.

Set `COMPOSECRAFT_UPDATE_CORE=0` to skip the update and retain the locked revision (Cargo can still download missing dependencies or resolve changed manifests). For a fully offline build with previously cached dependencies, also set `CARGO_NET_OFFLINE=true`. Unset these variables to resume the default behavior. The `clean`, `core-check`, and `core-test` modes do not update the application's Git dependency; the latter two still operate on a local engine checkout. Direct Cargo invocations outside the wrapper are unchanged. Keep and commit the resulting `Cargo.lock` for reproducibility. API changes or incompatible dependency updates may require a coordinated application patch; automatic update does not guarantee compatibility. AniCraft is unchanged. Windows execution remains to be verified.


### 2026-12-01 — R12.69 Python UI parity candidate
ComposeCraft adopts AniCraft-style Python menu and PySide6 helper names, native nested menus, menu actions and cooperative Qt/asyncio ticks. Source parity and local Python smoke checks completed; Windows Rust/GUI validation pending. See `docs/progress/2026-12-01-python-menu-qt-parity-r12-69.md`.
