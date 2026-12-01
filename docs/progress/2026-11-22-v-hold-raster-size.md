# CC-VIEW-HOLD-RASTER-R03 — held V preview and raster size inheritance

Revision label: `CC-VIEW-HOLD-RASTER-R03`.

## Scope

Pressing unmodified `V` while the pointer is over a node in the Node Graph creates a transient Viewer in a separate copy of the current graph and connects the hovered node's primary output to it. This Viewer is not inserted in the document, has no visual Node Graph representation, and is not serialized or included in Undo/Redo. ViewPanel temporarily displays the connected output and identifies its source. The source stays fixed for the duration of the hold, even if the pointer moves. Releasing `V`, including outside the Node Graph, drops the transient graph and restores the prior active Viewer, image texture and dimensions. If the graph revision or timeline frame changed while held, the restored Viewer is rendered again. Text input and modified V do not start a preview; a node with no connectable output cannot start a transient Viewer.

The normal `Controller::render_frame` path remains unchanged for persistent Viewer selection. A separate read-only `Controller::render_transient_viewer` renders a supplied ephemeral graph; supported pull graphs use the packet executor, other graphs use the existing evaluator. When previewing a Writer, preview stripes are evaluated in memory, not written to disk.

The legacy/full-frame evaluator now resolves effective dimensions from declared upstream raster producers when metadata is available, instead of always using the project default 640×360. Grade, ColorCorrect, Invert, Exposure and Pan inherit input dimensions. Merge inherits its configured `format_source` (A/B, B by default), and Background/Checkerboard and Fit preserve their existing declared dimension rules. The fallback metadata resolver uses `image::image_dimensions` and the shared frame sequence resolver, allowing BMP/TIFF/EXR paths that currently do not use the PNG/JPEG pull adapter. When no reliable dimensions can be resolved (for example, untyped OpenFX output), legacy rendering retains project settings rather than claiming a format it cannot know.

## Tests and acceptance

Source tests cover independent transient graph creation, preservation of the original Viewer, temporary Viewer rendering through pull kernels, and a legacy BMP two-input Merge chain including Grade/ColorCorrect with both A/B output sizes. Tests also assert the original Controller graph remains unchanged.

Windows acceptance: position the pointer over Grade and hold `V`; ViewPanel shows that node's output and dimensions while the key is down. Move the pointer elsewhere without releasing; the preview remains pinned. Release while the pointer is outside Node Graph; the original ViewPanel content returns without a permanent Viewer node, changed save state, or new Undo entry. Verify dimensions using two BMP Read nodes of different sizes feeding Merge, changing Output Format From between A/B, and a Writer with Force resolution off. Repeat with PNG/JPEG to exercise pull execution. Verify that the overlay does not activate while typing in a text field.

## Validation status

Authored against the earlier source archive + `earlier patch from 20261122_1823.zip`. Static checks only; cargo/rustc and interactive GUI execution were unavailable in the authoring environment. Run `scripts\build\build.cmd core-check`, `core-test`, `check` and `test` on Windows, then GUI smoke test. This revision is not yet confirmed compiled or executed.
