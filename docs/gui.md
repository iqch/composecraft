# ComposeCraft GUI behavior

ComposeCraft interaction requirements and the shipped GUI are the behavioral authority. The implementation uses the PhotoCraft-pinned egui/eframe fork, whose app entry point is `fn ui(&mut self, &mut egui::Ui, &mut eframe::Frame)`. Legacy mainstream egui `TopBottomPanel`, `SidePanel` and `App::update` examples do not apply.

## Workspace

The GUI provides a narrow node-category toolbar at the left, Viewer and Node Graph in the central work area, and Properties in the other column. The two main dividers are four pixels wide and use the expected resize cursors. A double-click on the horizontal divider swaps Viewer/Node Graph only when Timeline is unpinned; when pinned, it toggles the overlay between the Viewer top/bottom edges. The vertical divider swaps Properties and workspace. Each panel keeps its original size. Layout → Reset Layout resets the sizes. The swapped position, sizes and node placements are stored with the project.

Viewer presents RGBA channel selection, Fit/percentage zoom and middle-button pan. The hover-triggered timeline overlays the Viewer edge immediately and supports a pinned top or bottom placement. It now includes an actual time ruler with labeled frame ticks, playhead, scrubbing by click/drag, current frame, transport buttons, playback FPS and project frame range. Pin keeps it visible when the pointer leaves; playback runs independently of visibility. Viewer remains single-source; A/B split view is not yet supported.

## Node editor

The palette and context menu create Read, Write, Background, Merge, Grade, ColorCorrect, Exposure, Invert and Viewer. Tab opens node search; R/W/G/C/M create the corresponding ComposeCraft nodes. F frames nodes, Ctrl+F finds, N renames, Ctrl+I creates Viewer, Delete removes, Ctrl+D duplicates. F5 queues and starts all Write nodes; F7 queues and starts the selected Write. `B` is reserved for a future Blur node, which is not yet implemented.

Pan the graph with middle-drag and zoom with the wheel. Normal dragging an output onto an input connects the nodes. A second mode supports dragging an input onto an output; click-then-click connections remain available. **Ctrl-drag** on any input or output relocates that socket to the nearest of the four node sides. Sockets on the selected side are redistributed at equal distances, including those already there; dragging along the side reorders them live. Duplication copies the node's operation and inbound wires, plus connector layout and a slightly offset display position.

Read nodes show an image thumbnail from the first frame, fitted in its fixed preview rectangle with original aspect ratio preserved and checkerboard margins; transparent pixels also appear against checker. Background and Solid nodes show an RGBA checker-composited color swatch, and both use the same egui RGBA picker popup. The longer PhotoCraft `craft::color_ui` full dialog is not in this patch.

## File sequences and frame formats

Read and Write have native browse buttons. The first Read selection detects a numbered sibling sequence and builds a `####` pattern where practical. For multiframe Write, browsing adds a frame sequence marker. The resolver supports `#` groups, `%d`, padded `%04d`, and `%v`/`%V` tokens (currently the left view, `l`/`left`). The legacy reference editor parser is described in `libs/SequenceParsing/README.md` of the supplied C++ archive; this implementation is a clean-room subset.

Supported initial encoders/decoders: JPG, PNG, TIF, BMP, TGA, WebP and EXR. EXR uses float-linear values; LDR formats use sRGB-like transfer for image I/O. Processing is float-linear premultiplied RGBA. Advanced OCIO and arbitrary EXR channel layouts are not present.

## Python console

Layout → Python Console opens a separately resizable, non-modal console. Commands execute through the embedded Python host and the same `Controller`. It provides multi-line editing, scrollback, colored prompts/errors, history navigation and copy/clear. Enter submits the current source; Ctrl+Up/Down navigates history. The exact AniCraft REPL implementation is not available in the current sources; this is an improved native implementation pending a direct source-level comparison.

## Render Queue

Render → Show Render Queue opens the queued Write render manager. Blue means currently running; orange means queued; green means completed; dark red means failed; yellow-green means paused. Buttons provide Pause, Resume, Retry, Remove and Clear Completed. Pause is cooperative between frames. Retry of a finished job automatically starts the queue if it is idle.

## Menus and remoting

Help is the final ordinary menu; the API status widget appears at the far-right edge of the same bar. Its popup shows `Automation · localhost JSON TCP`, the loopback address, a token-copy action when active, and Enable/Disable. Remoting remains opt-in through the API widget or startup `--control`, with the same authentication and method allowlist; no remote Read/Write filesystem operations are permitted.

## Remaining parity work

Fully dockable tab groups and saved workspace presets, Curve Editor, Dope Sheet, Viewer A/B, OCIO display pipelines, actual OFX knob panels, animated parameter curves, and transport-neutral socket image input/output are not yet implemented. Avoid presenting these as available.

## Node cable editing and color metadata (2026-11-21)

Each cable endpoint leaves or enters its socket perpendicular to that socket's side, then follows an orthogonal path. Ctrl-dragging a socket still changes its saved geometry, while ordinary dragging connects it. Drag from the occupied input socket or the line next to an endpoint to move its connection; releasing without a compatible socket disconnects the old input. Dragging the source-side line end replaces its source, and dragging the destination-side end changes its target. A failed connection attempt does not deliberately break the old connection. For connections with shared output sockets, drag the relevant cable segment rather than the shared port to choose which wire to move.

To splice, drop a disconnected node with exactly one input over an existing cable. The `graph.splice` command inserts it between source and target and preserves the connection on failure. Multi-input nodes are not automatically spliced because the input choice would be ambiguous.

All graph nodes now have optional `description` and `color` fields, serialized into the document's graph JSON with defaults for earlier projects. The class color remains the default when `color` is unset. Header uses the chosen color and the border uses 1.2× RGB when selected or 1.1× when not selected. Editing these properties calls `graph.style`, which is shared by GUI and the automation controller. `graph.duplicate` copies them.

Viewer indices use the first ten Viewer nodes in graph order: `1`–`9`, then `0` for the tenth. The number is painted large inside each Viewer node and its key switches the preview when the pointer is over the Viewer canvas and no text widget is capturing keyboard input.

## Node creation categories

The built-in node creation menu uses one set of node definitions in the node context menu, the empty graph context menu and the Tab search. Categories are Image, Draw, Color and Other. Image includes Read, Write, Fit, Crop, Displace, Pan and Merge. Other includes ExternalSource, AnimCurve, Container, Viewer and Output. The previous separate reference plug-in catalog window has been removed. OpenFX Browser independently discovers installed OpenFX plug-ins.

## Project workflow, inspector, and responsive layout (2026-11-21)

### Inspector tabs

`Controls` contains node processing parameters and editable name; `Node Info` contains descriptive metadata and the node header-color override. The Description input grows to the available width. The `Center Node` action in `Node Info` pans the graph to the selected node independently from `F` (frame all nodes). Node removal remains available through Edit / Delete key and the graph UI, not as a persistent inspector parameter.

Read and Write show a native file chooser button **before** the path entry, which expands across the remainder of the property area. The First and Last frame controls share one row, and Write adds Step in that row.

### File menu and startup

File → New, Open, Save, Save As, Revert, Import Graph JSON and Exit use standard native pickers for filesystem selections. Revert reloads the last saved project path; it is unavailable before a project has been saved/opened. The format remains the Rust JSON project/graph format, not the C++ `.ntp` project format. File → Import Graph accepts a serialized graph or a project JSON containing a `graph` field, and replaces the active graph. The application looks for `scripts/start.json` under the current workspace or one of the executable's parent directories; if a valid JSON graph or JSON project is found, it is loaded at startup. If absent, the initial document contains a single Viewer node instead of the earlier demonstration graph.

Ctrl+N, Ctrl+O, Ctrl+S and Ctrl+Shift+S provide New, Open, Save and Save As; Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z provide Undo/Redo outside text editing. The Undo/Redo stacks are maintained by the shared automation Controller, not by the GUI; history covers graph edits, settings changes, project loading and saved UI layout. Consecutive edits to the same parameter or layout are coalesced over a short interval. History is bounded to 128 snapshots, held in process memory, not serialized in project files. No history is generated for read-only or render-queue operations. Timeline scrubbing, playback and transient UI selections are not undoable document edits.

### Viewer Timeline and splitters

The Timeline overlay has a single compact frame ruler over a narrow transport bar without a separate title line or border. Hovering the Viewer edge makes it appear **immediately** even when the Viewer is unfocused. The neutral, monochrome pin is at the start of the transport bar; backward playback and forward playback flank the current-frame numeric input. Playback runs at project FPS regardless of overlay visibility. Pinning reserves the overlay height during Fit calculations; an unpinned overlay simply covers the image. Its position is stored in the project.

Drag a splitter until an adjacent area would become smaller than the minimum to collapse that panel automatically. Drag it back into a valid size or use Layout → Show Viewer / Show Node Graph / Show Properties. The collapsed state is saved in the project. Double-click the vertical splitter to exchange Properties and workspace positions. Double-click the horizontal splitter to exchange Viewer and Node Graph unless Timeline is pinned; with pinned Timeline it instead moves the overlay to the **opposite** Viewer edge (top/bottom). The hover-sensitive edge moves with it.

### Known current limitations

The GUI has not been compiled on Windows by the agent for this update. The use of the PhotoCraft-pinned egui fork and the native file dialog dependency requires validation with `scripts\build\build.cmd rebuild`, `test`, and `run`. unsupported third-party `.ntp` projects are not parsed by these dialogs. Full OFX, OCIO, advanced docking, A/B Viewer and animated parameter curves remain planned.

## Topology-preserving edits and node gestures (2026-11-21)

The graph editor treats the first input of a node as its primary bypass source. Deleting a node reconnects every consumer of every output to that first upstream source and preserves the upstream output-socket index. If that source is absent, consumers become disconnected. Deleting a reference-owned node remains prohibited. Deletion is one undoable controller operation.

Choosing a new processing node in an existing node's context menu inserts it after that node and redirects downstream primary-RGBA consumers to the inserted node; insertion happens as a single graph transaction. A source-only node, such as Read or Background, cannot be spliced in series and is created separately. Holding a dragged node on a visible cable for approximately 450 milliseconds inserts its primary input between that cable's source and destination, without requiring mouse release; dropping on the cable remains supported. The candidate is highlighted during the hold. The operation is atomic and refuses cycles.

A rapid back-and-forth shake while dragging a node performs a topology edit. Recognition requires at least two significant direction reversals and a cumulative pointer movement of at least 36 GUI points within a 500 ms window. The action is performed once per drag gesture:

- No modifier: bypass all outgoing connections through the node's first input and disconnect all of the moved node's incoming connections.
- Ctrl: bypass outgoing connections, retaining the moved node's incoming connections.
- Alt: disconnect the moved node's incoming connections without changing downstream connections. Alt takes precedence if both modifiers are held.

These operations work through `composecraft-automation` and can be undone with `Ctrl+Z`. When the graph has multiple outputs per node, bypass still chooses the first input's selected upstream output socket; the outgoing socket on the bypassed node does not select a different upstream input.

The **Center Node** action is the eye-icon button directly before the node name in the **Controls** tab. It changes only the graph viewport, not the document's graph topology.

## Viewer cache versus editor state

Viewer raster invalidation is based on `Controller::render_revision()` rather than the general edit revision. Dragging graph nodes, resizing panes, changing header colors or editing descriptions should not recompute an unchanged image. Read previews suppress repeated failures until the underlying rendered graph changes. Viewer frame changes, color operations, sources and connections still cause the image to update.

The Timeline overlay pin has no tooltip, the internal vertical padding is removed, and the narrow divider between Viewer and Node Graph remains functional. Check the bottom edge at different window sizes and when Timeline is pinned and unpinned.

## Bypass node with X

When the pointer is over a node in Node Graph, pressing `X` toggles the node's disabled state. Selection is not required. A disabled node is displayed with a neutral-gray header and border and shows `BYPASS` in its summary. Pressing `X` again restores its class or custom header color and normal processing. The shortcut is ignored while a text field holds keyboard input, and it does not act from the Viewer or Properties panel.

The compositor passes the node's first connected input directly to its primary RGBA output. For a multi-input node such as Merge, only input 1 (index 0) is used. If that input is absent, bypass returns an opaque black frame; this also applies to source-only nodes such as Read or Background. Bypassing an OpenFX node skips its processor entirely. The bypass state is a node property (`disabled`, default `false`) in saved JSON documents. Old documents that lack it remain enabled.

The shared command API exposes `graph.bypass` with `{"id": 12}` to toggle or `{"id": 12, "disabled": true}` to set an explicit value. The command produces an Undo/Redo entry and invalidates the rendered image, but changing GUI-only layout still does not. Duplicating a node preserves its bypass state. The authenticated local socket control allowlist permits this metadata-only toggle.

## Shortcut placement and splitter drag lifecycle

R, W, G, C and M create working nodes centered directly under the pointer **only when the pointer is inside Node Graph**. The pointer is converted from screen coordinates using the graph viewport origin, pan and zoom; the node remains in graph/document coordinates. Choosing a node from the Tab popup places it at the originally captured graph pointer position even after the pointer travels to the popup. Other creation mechanisms keep their own placement rules.

Viewer/Graph and Properties/workspace splitters use stable interaction IDs and store the initial split size and pointer coordinate for the duration of each mouse gesture. Resizing uses the total displacement from that origin, not incremental movement after collapsing a panel; a collapsed panel is not automatically reopened until the pointer crosses its minimum-size threshold or the user clicks its recovery handle. Both drag states are cleared whenever the primary mouse button is released, including after a collapsed layout has changed geometry. Double-click behavior is unchanged.

## Docked Python Console and Render Queue

Python Console and Render Queue share one bottom dock below the Viewer and Node Graph, rather than occupying separate modal or floating windows by default. Both appear as selectable tabs. The dock is resizable using the four-pixel separator above it, with a fixed drag origin to avoid the splitter oscillation previously reported for other panels. The Layout menu opens the Python Console or Render Queue in this dock; the Render menu also activates the Render Queue tab.

Each dock tab has a **Float** action which opens it in an independently resizable window, and a close control. The other dock tab stays in place. Closing a floating window hides that panel, and the Layout menu can reopen it in the dock. The working document retains the visible tabs, selected tab, and bottom dock height; older project JSON files load sensible defaults. Floating window position is not serialized.

The Python Console retains the genuine Python InteractiveConsole behavior: Enter sends code, Shift+Enter inserts a line, multi-line blocks display continuation prompts, history navigation is available for single-line inputs, and errors remain highlighted in the transcript. Its output transcript and code editor occupy separate vertical regions. The editor is multi-line, full width, and expands to the remaining available height both docked and floating. Render Queue retains queue, pause, resume, retry, remove, and colored job status presentation in either location.

This is an initial tabbed bottom dock, not yet the full freely dockable ComposeCraft workspace system; no docking-layout migration is implied for other panels.

## Pan onscreen editing and graph history

Pan has a single raster input, retains the source's dimensions and applies scale `2^zoom` around `zoom_origin` followed by `move` in pixel units. Selecting a Pan node displays its Zoom Origin and Move points over Viewer plus a zoom slider ranging from -10 to 10. Dragging a point changes its node parameter. Dragging the slider edits zoom; Shift+drag moves the slider's UI location. External edits to the node parameters are reflected directly in these gizmos, without second writes or animation. More details appear in [onscreen controls](onscreen-controls.md).

In Node Graph, U undoes and Y redoes when the mouse pointer is inside the graph canvas, with no text input or dialog blocking shortcuts. Ctrl+Z and Ctrl+Y remain as before.


## Temporary Viewer while V is held (CC-VIEW-HOLD-RASTER-R03)

When the pointer is over a raster-producing node in the Node Graph, hold unmodified `V` to show its output in ViewPanel through an invisible temporary Viewer. The Viewer is created in a transient graph, not in the editable document, and the initially hovered source remains fixed while the key is held. Releasing `V` restores the previously active Viewer and its cached preview. No node, connection, Undo entry or document save state is changed. Text entry has priority over this shortcut. Output-only terminal Viewers cannot themselves become temporary Viewer sources. In PhotoCraft-hosted composition sessions, remote preview transport remains separate from ordinary graph preview.

## OpenFX floating browser and Node Graph shortcuts (2026-11-22, R06)

The `OpenFX Plugins` browser is nonmodal. Opening it does not disable Node Graph zoom, middle-button pan, V temporary preview, X node bypass, or graph-local shortcuts while the pointer is outside the floating browser. Pointer actions inside the actual browser rectangle belong to the browser, not to the graph underneath it. Closing the browser clears its overlay geometry. Nodes can be added from the browser without closing it.

## OpenFX identifier tree and wildcard navigation (2026-11-22, R07)

The floating OpenFX Plugins window groups the discovered effect identifiers into a collapsible namespace tree. Each period-separated component of the exact OFX plugin identifier becomes one tree level: for example, `net.fxarena.openfx.Morphology` appears under `net → fxarena → openfx → Morphology`. The catalogue is generated directly from `ofx.scan`, not from the static archival reference documentation inventory, and does not imply that a discovered binary is compatible with the current host.

The Find field matches plugin identifiers case-insensitively. Plain text searches anywhere in an identifier or its final component; wildcard input supports `*` for any sequence and `?` for one character, including names with non-ASCII characters. Matching effects remain in their original namespace branches, with counts on each visible group. Prev and Next wrap through matching effects in sorted identifier order, reveal collapsed ancestor groups, highlight the current match and scroll it into view. Enter and Shift+Enter in the Find field provide the same forward/backward navigation. Clicking an effect selects it without creating a node. Add and Inspect preserve their existing distinct controller commands and diagnostics. Hovering a leaf displays its full identifier and binary path.

The tree, search, expansion state and selected match are ephemeral GUI data and do not change the graph, saved project or OFX ABI. Rescanning rebuilds the tree from the new plugin discovery results while keeping the Find text. This patch has not been compiled or visually tested on Windows in the authoring environment.

## OpenFX Browser bounded diagnostics (R12.16)

The Browser stays manually resizable. Paths and OFX error messages in its Inspector (including scan warnings such as `Sapphire.ofx: LoadLibraryExW failed`) are displayed with near-invisible Unicode break opportunities in long uninterrupted segments, so they wrap within the current column rather than driving automatic egui window expansion. The original text is preserved for Copy and for the `ofx.scan` data. The left-side search reserves space for navigation buttons without relying on a fixed estimate of label width; the two Browser columns cannot request extra width. Opening the Browser after upgrading uses a new egui size-state identifier to discard the oversized previous layout. The separate Diagnostics window is unchanged.


## Hidden OpenFX parameters (R12.16)

In an OFX node's **Onscreen controls (JSON)** editor, set a parameter to `"hidden"` to omit its editable row from Properties and any Viewer overlay control. For example, `"openmp":"hidden"` hides that row while leaving the OFX parameter value and project serialization intact. `""` retains the old meaning of no Viewer overlay control, but keeps its Properties row. Changing the marker restores the row without resetting its value. This presentation feature does not alter the OFX plugin or the standalone OpenFX Plugins browser.

## Floating-window pointer ownership (R12.17)

The floating OpenFX Plugins window and the other egui windows keep their normal event processing. Viewer and Node Graph only inspect global wheel and pointer deltas while the pointer's **topmost interactive egui layer** is their own canvas layer. A covered canvas no longer zooms or pans when the wheel or mouse moves over the foreground window. Middle-button pan only begins with a press directly on the canvas and is canceled if the pointer moves over another window; moving back while the button remains held does not rearm the pan. Background node repositioning, port relocation, wire drop and splice finalization also ignore mouse events that end over another layer. Uncovered portions of Viewer/Graph remain interactive, including while OpenFX Browser is open. This is a per-region ownership check, not a global wheel/event forwarding suppression or modal-window change.

The shortcut-hit check for Node Graph uses `LayerId::background()` and the same top-layer test. Window-specific browser rectangles are no longer maintained, so the behavior also applies to other floating windows and popups. On Windows, verify zoom and middle-pan inside both uncovered canvas regions, then cover each canvas with OpenFX Plugins and repeat over the popup; test pressing middle in the popup before moving into a canvas, and releasing a wire drag over the popup.

## R12.18: OpenFX menu, input names and parameter presentation

The Node Graph background context menu includes an OpenFX submenu populated from the last scanned catalog. It uses the same `ofx.add` operation as the plugin browser; the browser is shown automatically when creation fails. A rescan command and manual browser opener remain available. A direct selection should not display the Browser on success.

Input names are displayed near the source sockets: Source for a single input, A/B for Merge and other ordinary two-input compositors, and exact OpenFX clip names when available. Stored metadata is backwards-compatible with previous saved projects.

OpenFX parameter descriptions can contain Page and Group declarations, which organize controls but have no numeric widget. The Choice type uses the plugin-provided option strings with the stored integer value acting as the selection index, not the visible text. A `hidden` control-description marker still hides only that editor row, leaving its value untouched.

## Context insertion and dependency dragging (R12.20)

The context menu on any node offers built-in nodes and the scanned hierarchical OpenFX tree. Using a built-in effect or OpenFX effect from this menu inserts the node below the source, keeping a 42-graph-unit gap, and shifts descendants vertically as necessary to make room. Existing links from the source's primary output are routed through the new effect when the new node supports inputs. Generator nodes are placed below without creating an invalid input connection. Ctrl held while selecting a menu item replaces the source node, preserving its ID. Failed OpenFX creation opens the nonmodal Browser to the actual diagnostic instead of leaving an unreported error.

Node dragging with Shift carries its downstream consumers; dragging with Alt carries upstream dependencies. Alt+Shift carries both directed sets. Each reachable node moves only once, including at convergence points. Other branches are left in place unless they are themselves ancestors/descendants of the dragged node. Dragging without modifiers still moves one node and retains the previous detach/splice behavior. Modifier group dragging deliberately suppresses shake detach and automatic wire splice, preserving graph connectivity while rearranging the layout.

## Curve Editor framing — R12.62

Curve Editor framing shortcuts apply only while the Curve Editor tab is active and text input is not focused. `A` frames **checked** splines (those enabled by the checkboxes in the curve tree); unchecked splines are excluded from the view bounds. `F` frames only the current active spline (chosen by clicking its name or by curve selection). Neither shortcut checks/unchecks splines, modifies their keyframes, or changes document content. If there are no checked splines or no active spline, the respective shortcut leaves the current view untouched. Zoom includes padding around the key positions and sampled interpolated values. The Node Graph `F` shortcut continues to frame graph nodes only in the Node Graph tab.


## Temporary Diagnostics node (CC-R125)

Use **Create Node → Other → Diagnostics** or search for `Diagnostics` in the Tab palette. This editor-only, one-input/no-output visual node samples its connected source once and writes the channel/curve/raster summary to the existing Diagnostics window. **Log Input Now** in Properties repeats the sample. It has no engine operation and never enters the saved graph, GUI layout or AniCraft exchange; its position and connection are lost with the editor session. See [the Diagnostics node specification](editor-diagnostics-node.md).
