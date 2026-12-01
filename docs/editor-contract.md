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
