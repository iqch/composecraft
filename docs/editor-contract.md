# ComposeCraft editor and integration contracts

ComposeCraft defines its own interactions and visual language. The current implementation,
accepted product requirements, and regression tests take precedence over conventions from
other compositing applications. Do not promise equivalence to any external editor.

## Node graph

- Node creation is available through the graph menu and search. Working node types must
  correspond to actual registered processors; unavailable operations are not represented
  by placeholder processing with misleading output.
- Node selection and multi-selection, framing (`Home` for the graph and `F` for the
  selection), duplication, move, delete and Undo belong to the editor/controller contract.
- Typed socket data, output indices and graph connections are owned by Craft Compositor.
  GUI layout and transient selection are ComposeCraft concerns.
- The live plugin browser is populated by discovered OpenFX descriptors, not by a static
  historical inventory. An entry in the static catalog is not evidence of a loadable plug-in.

## Viewer, animation and editing

- The Viewer displays the evaluated output at the current frame and exposes on-screen
  controls for supported nodes, including PolyCurve.
- The Curve Editor's framing controls refer to the checked/active curves, not every
  animation curve in the project.
- The project owns graph data and saved UI layout; transient mouse selection, temporary
  edits and popovers must not mutate persisted graph state until an explicit action commits.
- Python menus and PySide integration use the public ComposeCraft host API and must not
  run a competing blocking Qt event loop.

## OpenFX support

- OpenFX is an external plug-in interface. The availability of a plug-in file or a
  descriptor does not guarantee initialization, complete suite support, or successful rendering.
- Diagnose failures using real host actions, OFX status codes, properties and suite requests.
  Do not substitute unsupported effects with unrelated built-ins or synthetic success.
- A third-party plug-in executes native code. Discover and run only trusted local binaries;
  never expose arbitrary binary loading through a remote automation command.

## Maintenance

Keep [GUI](gui.md), [OpenFX host](ofx-host.md), [project status](project-status.md)
and regression tests aligned with the implementation. Record which functions were
compiled or exercised on Windows separately from code-review-only assertions.

## Node View context menu, gradient presets, dynamic bindings (R81)

Node creation is grouped under the right-click context menu on empty
Node View canvas (Image / Draw / Merge / Color / Other / OpenFX).
The standalone node-creation sidebar is not shown. The top graph
toolbar is not expanded with a duplicate creation menu.

Ramp Properties shows an editable row per existing gradient stop,
with independent position and RGBA. Below the gradient preview strip,
Gradient presets opens the existing node-preset catalog and draws
each compatible preset as a color strip with contrasting label text.
The adjacent Save action stores `gradient` and `mode` in the existing
node-preset location and format. Bindings use `point_N` and `rgba_N`.

PolyCurve Properties groups bindings by curve block, with numbered
fields (`enabled_N`, `fill_N`, `stroke_N`, `stroke_width_N`, and
`point_N_M`, `rgba_N_M`, `weight_N_M` for actual control points).
Colored NURBS supports a separate length-opacity profile in both
Properties and Tune, requiring Craft NURBS CN.008. Onscreen vertex
RGBA uses the same compact color selector as Properties.

These GUI changes require Craft Compositor R15; build ComposeCraft
after the updated library is published/resolved.

## R95 — Grade/ColorCorrect parameter controls and unified Node Graph menu

Grade and ColorCorrect retain their existing Craft Compositor operations and serialized
parameter names. ColorCorrect has a dedicated draggable slider next to each exact
numeric field. Grade shows independently draggable R/G/B values (double-click to
enter an exact number) and a shared slider per parameter that applies the same
additive adjustment to every channel, preserving the existing channel differences.
For Grade Gamma, and for ColorCorrect Gamma and Contrast, the UI does not commit
nonpositive values. Nonnegative-only slider limits are not imposed on other
parameters; the slider's displayed range extends to include any finite authored
HDR or negative value. Mix keeps its 0..1 control.

Node Graph uses a single context-menu builder for right-clicking a node or the
empty canvas. Both locations show the same creation categories, catalog,
OpenFX discovery, clipboard, deletion, duplication, framing and Curve JSON
positions. Only the enabled state and operation target differ. Choosing a
built-in node from a node context creates it after the clicked node, or replaces
it while Ctrl is held; from the canvas it creates an unconnected node at the
clicked position. The search dialog entered through the menu preserves the
same behavior. The keyboard Tab search retains its independent creation mode.

For source and testing details see
[2026-12-03-grade-colorcorrect-context-menus-r95.md](progress/2026-12-03-grade-colorcorrect-context-menus-r95.md).
