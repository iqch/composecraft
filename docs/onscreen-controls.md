# Onscreen controls and the Pan node

ComposeCraft exposes a node-owned, declarative description of onscreen controls through `NodeOp::onscreen_controls()`. The shared composition core describes the parameter name, UI label, control kind, optional initial UI position and an optional gizmo shape/layer. The GUI renders controls only for the most recently selected node, in Viewer space. The contract declares checkbox, slider, dropdown, point and area controls; the initial interactive implementation covers Pan's two points and slider.

A control is not a source of truth for a parameter. The serialized node operation is authoritative: the GUI reads live values from the graph, including changes made through Node Properties, scripting or other command clients. The control writes through the existing `graph.set_op` controller command only for a genuinely changed value. During dragging, the control tracks its last successfully written value. If another source changes the parameter, subsequent drag events do not overwrite that change; dragging resumes only after release and a new gesture. There is no independent parameter animation, no keyframes and no secondary state copy.

Only UI-specific positions are stored in the GUI document. A Pan slider normally edits the `zoom` value; holding Shift at drag start moves the slider's on-screen location instead. The Viewer draws the slider without a backdrop or border, with a narrow horizontal track and thin vertical handle, a left-aligned label and a right-aligned numeric value. A point gizmo likewise displays its label to the left of the handle and its coordinates to the right. Moving it does not change `zoom` and does not create an animation curve. The point controls change `zoom_origin` and `move` directly. Point coordinates are in raster pixels. The `move` handle is anchored at the center of the **Pan input raster**, not the Viewer/Writer output canvas. At zero displacement and unity zoom it appears at the input raster center; at other zoom values it follows the transformed source center. Dragging subtracts this transformed anchor to write the pixel displacement `move`, so opening or moving the control never changes an unchanged parameter. The source extent is resolved from the upstream graph and cached by source dependency key and frame. If no input raster size is available, the `move` handle is omitted instead of being misleadingly placed in the Viewer center.

## Pan computation

Pan accepts one input raster and returns a raster of the same dimensions and pixel format. The operation applies zoom around `zoom_origin` first, followed by pixel displacement `move` (`move_by` is the Rust field name; serialized JSON uses `move`). Zoom is expressed in stops, constrained to `[-10, 10]`. For newly created Pan nodes, `zoom = 1` is the identity and `scale = 2^(zoom - 1)`. Previously saved nodes omitted the serialized `zoom_neutral` key and retain their original `scale = 2^zoom` mapping, so their positions and pixels are unchanged. New nodes explicitly serialize `zoom_neutral: 1`; older nodes default it to zero. This compatibility field is not an onscreen control. The kernel performs inverse mapping from the requested output ROI to the minimal input ROI needed by its bilinear sampler, including the interpolation footprint. Outside the input raster, pixels are transparent. Color interpolation operates on linear premultiplied RGBA.

The basic node declarations are intentionally independent of the application GUI. Pan's rendering kernel lives in `composition-node-pan`; registry, engine and GUI use that API without adding animation logic.

## Node Graph keyboard commands

When the pointer is over the actual Node Graph canvas, with no text editor or modal dialog active and no Ctrl/Shift/Alt modifier:

- `U`: Undo.
- `Y`: Redo.

The existing Ctrl+Z and Ctrl+Y shortcuts remain available as before. Pressing U/Y over Viewer, Properties or text inputs does not trigger graph history.

## Testing status

The source includes tests for graph serialization, Pan inverse coordinates, bilinear boundary behavior, a PNG Reader → Pan → Viewer chain, UI document slider-position persistence and the graph-key shortcut region check. Build and interactive mouse behavior must be verified with the Windows Rust toolchain. The available authoring environment has no Cargo or rustc.


## OFX control descriptions (CC-OFX-AUTO-CONTROLS-R11)

Each OFX node has a persistent `controls_description` string containing a JSON object. The keys must be the exact OFX parameter names returned by `ofx.describe`; values describe onscreen controls. Pressing **Load Controls** imports available parameter default values and auto-populates `controls_description` with every discovered parameter name set to an empty string, without replacing nonempty existing descriptions. An empty value or `null` omits the onscreen control. The JSON is editable in the node's Properties panel and is stored verbatim in the composition graph, even if it is temporarily malformed. Selecting the node makes the Viewer render controls from its current definition; only the selected node's controls appear. An Apply button is available, and text edits also save automatically. Invalid JSON or incompatible control definitions are not fatal: the text remains saved, an inline diagnostic may be shown, and the node exposes no onscreen controls until the user edits the description into a valid form.

Example using actual parameter names from a plugin:

```json
{
  "amount": ["slider", [0, 1]],
  "center": "point",
  "use_template": "toggle"
}
```

The `slider` value must be numeric and can specify `[min, max]` (default is `[0,1]`), `point` requires a two-number array in raster pixel coordinates, and `toggle`/`checkbox` requires a boolean. Optional `dropdown` uses `["dropdown", ["first", "second"]]` for string-valued parameters, and `area` binds a four-number rectangle `[x0,y0,x1,y1]`. A mismatched or unknown name or type is reported in Properties and causes all onscreen controls for that node to be temporarily omitted; parameter data and image rendering remain unaffected.

The shared `composition-core::OnscreenControl` owns its parameter name and label to support plugin-defined controls; `NodeOp::Ofx::controls_description` defaults to empty for old scenes. All interactive changes update the nested OFX `parameters` map through `graph.set_op`, preserving undo history and render invalidation. Editing only the presentation metadata does not alter a Viewer dependency signature or the render revision. Separate sliders can be moved with Shift-drag; their custom positions are currently session-local, while the existing Pan slider position continues to persist in the GUI document.

Tests cover parsing, type validation, preservation of invalid descriptions across serialization, recovery after manual repair, old-project serialization, and ensuring layout-only edits leave a rendered output dependency key unchanged. Runtime verification of third-party OFX parameter coordinate conventions and egui interaction remains for the Windows build.

## Color controls and matching OFX Properties widgets (CC-OFX-COLOR-CONTROLS-R12.7)

A control description can specify `"color"` for an OFX parameter containing three finite numeric channels (`RGB`) or four (`RGBA`). Example:

```json
{
  "amount": ["slider", [-180, 180]],
  "tint": "color",
  "center": "point",
  "enable": "toggle"
}
```

The same parsed descriptors drive both the selected node's onscreen controls and its widgets in Properties. With a valid description, a matching numeric parameter appears as a slider, point/area as numeric vector fields, toggle as checkbox, dropdown as a list, and RGB/RGBA as a color picker. Parameters that have empty descriptions or no entries retain their existing automatic editors. Numeric text fields still commit on Enter, while actual sliders and pickers update immediately through the shared controller command. The description remains editable JSON; invalid descriptions are preserved, Viewer creates no onscreen controls, and Properties falls back to standard parameter fields.

An onscreen color control consists of a left-aligned parameter name, a small color picker button and a compact numeric RGB/RGBA value at the right without a surrounding panel. Holding Shift and dragging anywhere on its row repositions that specific OFX control. Without Shift, clicking the color swatch opens the picker and updates the real OFX parameter. Position is UI-only state; moving a control does not invalidate rendering. RGB values retain exactly three components; RGBA values retain four. Existing JSON descriptions and older projects remain valid. Color pickers operate in egui's linear RGB space; full HDR (>1) value editing and color-management UI are not part of this revision.

Source tests cover descriptor parsing, channel-count validation and shared Shift-drag positioning. The Windows GUI build and interactive popup behavior still require operator verification.

## Hide OpenFX parameters from Properties (R12.16)

The `controls_description` JSON may use the string `"hidden"` as a control value. For example, a Swirl node can use:

```json
{
  "amount": ["slider", [-780, 780]],
  "matte": "hidden",
  "openmp": "hidden",
  "vpixel": "hidden"
}
```

A `hidden` parameter does not appear in the standard OFX Properties parameter rows or in the selected node's Viewer controls. Its value remains in the node's serialized `parameters` map and is still supplied to the OFX renderer and automation command API. Hidden names remain visible in the editable control-description JSON, so the user can restore an editor by changing the marker. The `hidden` marker is case-insensitive. Existing empty or `null` definitions still suppress only onscreen controls and keep the normal Properties editors. Pressing **Load Controls** keeps existing `hidden` definitions while importing missing defaults. The marker affects presentation only; it is not the plugin-provided OFX `kOfxParamPropSecret` property.

Tests verify the parser omits hidden onscreen controls, the Properties-visible name set excludes marked names, and serialized values survive a JSON round-trip. Actual Windows GUI presentation remains to be verified by the operator.

## AniCraft remoting outline and Crop control appearance — R12.31

The remoting editor keeps showing the AniCraft source PNG, while a black/white alternating dashed rectangle indicates the output footprint connected to `AC_RESULT` for simple Crop chains. This is not a second raster or a GPU effect. The selected Crop's two unlabeled point handles now use the same crosshair graphics as OFX Point; dragging across the other corner keeps `origin` and `size` normalized. The source raster stays fixed while the output rectangle moves.

Press **C** with the pointer over the remote Viewer to open the RGB-only background picker. Its color changes the Viewer underlay only, not the image samples or project dirty state. Existing graph shortcuts (including C over Node Graph) are unchanged.

## R12.37 — Crop and full OpenFX parameter listings

The two Crop corner handles are independent point identities. Crossing changes only the normalized Crop rectangle, not which corner marker is being dragged. The Crop border is always shown for the selected Crop node, including remote FX editing. An authored OFX onscreen description may leave any declared parameter without a specific onscreen control; that parameter still appears in the inspector. Empty control hints mean "listed, no onscreen widget"; they do not delete, hide, or default the parameter.

## R12.42 — Pan Move in AniCraft remoting

Pan's Move marker requires the full upstream raster dimensions, not the displayed Crop extent or the project defaults. In AniCraft remoting the saved AC_LAYER reader is a placeholder without a usable file path. The GUI now resolves Pan/Crop input dimensions through the same transient graph used by the remote Viewer, with AC_LAYER bound to the transferred PNG. The shared Controller exposes a read-only transient raster-dimensions query; no saved graph or parameters are changed by the query. The input extent cache is invalidated on every accepted raster transfer, including refresh by Q. The existing marker anchor and drag transform remain unchanged. The independent branches retain their own sizes. Added a regression test with a PNG, an empty AC_LAYER Reader, an intermediate Invert, and an independent Background. Windows Rust compilation and interactive validation are pending.
