## CC-OFX-BROWSER-RESIZE-TRACE-R12.10 (2026-11-23)

OpenFX browser dimensions now remain bounded and user-resizable, with independent scrolling and a reset of the old oversized window state. The native OFX host records missing image/clip/parameter properties during failed rendering; these are probes, not a proven cause of Arena Swirl status 4. No multi-plane support is advertised. See `docs/progress/2026-11-23-ofx-browser-resize-trace-r12-10.md`. Native fixtures 19/19 passed with GCC ASan/UBSan; Rust/Windows GUI and Arena validation pending.

# CC-OFX-CONTEXT-NEGOTIATION-R12.8 — 2026-11-23

Added guarded multi-context OFX description and diagnostics of context-specific property failures; see `docs/progress/2026-11-23-ofx-context-negotiation.md`. R12.7 is the baseline. This patch is not a claim that Card3D can render or load on the user's Windows installation.

# CC-OFX-COLOR-CONTROLS-R12.7 — 2026-11-23

Added OFX RGB/RGBA `color` controls with Shift-movable Viewer popup, and reused JSON control descriptions for the matching widgets in Properties. Added standard OpenFX 1.4 render quality draft=0 and optional Vegas quality string as archived reference release does; the last missing RenderQuality property was not proof of the Render status 4 root cause. Native GCC sanitizer suite passes (14/14). Windows Rust build and actual Arena plugin behavior unverified. See `docs/progress/2026-11-23-ofx-color-props-quality.md`.

## CC-OFX-SEQUENCE-CONTRACT-R12.6 — 2026-11-23

The native host now supplies required `kOfxPropIsInteractive` and OFX 1.2 sequence flags to Begin/EndSequenceRender, a missing contract detected by comparison with archived reference release OpenFX Support Library. Errors distinguish failed BeginSequenceRender, Render and EndSequenceRender rather than attributing all failures to Render. A red/green native fixture and a stage-reporting fixture bring the C test suite to 14/14 passing with GCC ASan/UBSan. Windows Rust build and real Arena execution remain unverified.

## CC-OFX-DESCRIPTOR-ARRAYS-R12.4 — 2026-11-23

Initialized OFX descriptor and parameter-array properties with zero dimensions, as required by the reference implementation's OpenFX Support addSupportedContext/addSupportedBitDepth and Arena's Choice/Page builders. Preserved declared empty arrays across reset and clone. Added real-life API sequence fixture (fails against R12.3; passes against R12.4). All 11 native C tests pass under GCC ASan/UBSan. No renderer, G'MIC compatibility, or plugin suite behavior changed. Rust Windows compilation and real Arena binary loading remain unverified.

## CC-OFX-ARENA-COMPAT-R12.3 — 2026-11-23

Expanded OFX effect-descriptor defaults, added `OfxMessageSuite v2` with persistent-message storage, and corrected serial MultiThreadSuite callback dispatch. Initialization errors now include the last unavailable host/effect property read when available, instead of attributing a plugin failure to an optional HWndInteractSuite request. Added two Arena-derived native fixture tests. These are independent ABI compatibility fixes, not proof that the supplied third-party Windows DLL now loads. No renderer or G’MIC compatibility changes.

## CC-OFX-HOST-PROPERTIES-R12.2 — 2026-11-23

Added the mandatory host property metadata identified from the supplied archived reference release OpenFX Support validator, with conservative declared capabilities. The last unavailable suite is no longer presented as proof of a missing mandatory suite. Regression fixture reproduces the host property deficiency and all native tests pass. The real `eu.cimg.Inpaint` plugin on Windows still needs validation.

## CC-ONSCREEN-TOGGLE-DRAG-R12.1 — 2026-11-23

OFX Viewer toggle controls display the parameter label on the left, a small checkbox indicator and On/Off state on the right, without a background frame. Shift+drag repositions the toggle using the same per-parameter in-memory positions as OFX sliders; a normal click changes only the parameter. The underlying render engine and JSON schema are unchanged. Based on R12; Windows compilation and GUI validation pending.

## CC-RASTER-IO-FORMATS-R12 — 2026-11-23

Reader/Writer file-format verification and fixes for TIFF/BMP/TGA/WebP/EXR. Explicit decoder selection, 16-bit TIFF output, float EXR output, end-to-end round-trip tests, corrected Reader UI hint. Optional OIIO backend is deferred because it requires native OpenImageIO C++ development and runtime libraries on Windows. Built on R11; explicit Writer encoding/bit-depth controls are deferred. Cargo tests not run in this environment.

## CC-OFX-AUTO-CONTROLS-R11 — 2026-11-23

OFX JSON field for defining Viewer onscreen controls; Load Controls auto-populates parameter-name keys with blank values. The typed core handles slider/point/toggle/dropdown/area and keeps render invalidation separate from UI-only descriptions. Built on R10.3; compile not verified in this environment.

# Source patch distribution and response archiving

## Source ZIP conventions

- `composecraft-YYYYMMDD_HHMM.zip`: only ComposeCraft project files.
- `photocraft-YYYYMMDD_HHMM.zip`: only PhotoCraft project files, when actually modified.
- No outer folder inside a source patch; entries such as `Cargo.toml`, `AGENTS.md`, `docs/...`, `apps/...` start at archive root.
- Every changed file must appear in full, ready for replacement. Unchanged repository files should usually not be repeated; preserve local files not included in the patch.
- An internal `compositor-core` change currently ships as `crates/compositor-core/...` inside the ComposeCraft patch. After separate repository extraction it may have its own `compositor-*.zip`.

## Operator usage

Back up or commit your local modifications before overwriting affected files. Extract the archive at the ComposeCraft repository root, confirm there is no nested `composecraft/`, and invoke the build script. Report the first compiler failure and relevant follow-up errors or the test/GUI result.

## Response archive convention

This chat uses optional response archiving in its **enabled** state. For every reply, include a `turn_YYYYMMDD_HHMM.zip` created at the local Europe/Chisinau time with:

- `request.md`: the operator's request and subsequent clarifications for that response, in arrival order.
- `response.md`: complete response body in Markdown.
- `src_1_*`, `src_2_*`, etc.: user-uploaded files attached to that request, in original order, when present.
- All files generated for that response, except the response ZIP itself, including any source patch archive.

The response archive link appears last in chat and its visible link text consists solely of the archive filename. This convention is a chat workflow rule, not a required build-time feature of ComposeCraft.

## 2026-11-23 — Viewer stable frame and compact Pan, R10.2

`CC-VIEWER-PAN-UI-R10.2` consolidates the pending last-good-frame Viewer fix with Pan's unity zoom default and minimal onscreen controls into one patch over R10.1. The Pan schema includes a serialized neutral offset to retain the appearance of old saved projects. Viewer keeps its previous valid image across temporary invalidation, and Writer does not replace it with an uncomputed black progress buffer. See `docs/progress/2026-11-23-viewer-retain-last-frame.md` and `docs/progress/2026-11-23-pan-neutral-compact-onscreen.md`.

## 2026-11-23 — Move gizmo at Pan input raster center, R10.3

`CC-PAN-MOVE-SOURCE-CENTER-R10.3` changes only the UI location and drag mapping of Pan's `move` control. The zero-displacement marker is anchored to the actual input raster center, transformed through Pan zoom around `zoom_origin`, not the destination Viewer or Writer canvas center. Existing serialized `move` values and Pan rendering remain unchanged. Source extents are obtained through the existing composition size resolver and cached per upstream dependency and frame. Regression tests cover a smaller input than Writer output and zoomed drag round-trips.

## 2026-11-23 — Arena image properties and Viewer failure gate, R12.5

`CC-OFX-ARENA-RENDER-GUARD-R12.5` fills the mandatory `OfxImagePropUniqueIdentifier` property on native OpenFX images (and standard 1:1 image render scale), required by archived reference release's `ImageBase`. A red/green native fixture captures the formerly missing property; all 12 C fixtures pass under sanitizers. A Viewer failure gate suppresses repeated identical errors and debounces new attempts after parameter edits to failed chains. Windows/Rust build and live Arena testing are still required.

## CC-OFX-BROWSER-HOST-R12.9 (2026-11-23)

OpenFX browser two-pane scrolling inspector, icon-only Prev/Next, Add moved to effect names; native host parameter hint and early project extent fixes; 19 native C tests pass, Rust/Windows verification pending.
