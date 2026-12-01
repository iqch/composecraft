# ComposeCraft R12.65 — node graph multi-selection and clipboard

## Interaction

- Primary click selects one node. Shift-click adds a node. Ctrl-click toggles it. A drag begun on empty graph space creates a rectangle; Shift and Ctrl use the same add/toggle rules.
- All selected nodes are highlighted and their parameter cards appear in Properties. The last active node leads the inspector.
- Dragging a selected node moves the selected group together. Shift still extends motion downstream and Alt upstream, with shared descendants translated once. Group movement does not trigger the shake-detach or insertion-on-wire heuristics.
- Ctrl+C copies the selected nodes and their saved graph properties to an application clipboard and as JSON in the system clipboard. Ctrl+V pastes them near the cursor; subsequent pastes without a graph cursor offset the group. Copy/Paste/Delete are also in node and background context menus and Edit.
- New node IDs are allocated by the Controller. Names are made unique, case-insensitively, without a prompt. Intra-selection connections, output indexes, binding references to copied source nodes, keyframes, descriptions, disabled state, styles, and port layouts are preserved. Inputs from outside the selection are deliberately disconnected.
- Delete removes the selected batch as a single Controller command with a single Undo step. Protected or invalid nodes reject the entire operation without partial mutation.
- Home frames the entire graph without clearing selection. F frames only the selected set; with none selected it does nothing. Curve Editor owns its own A/F shortcuts.

## Architecture

`graph.paste` and `graph.remove_many` belong to `composecraft-automation::Controller`; the GUI owns viewport-only selection and clipboard screen positions. Commands can be called in a container scope using the existing `graph.scope.execute` boundary. No changes to Craft Compositor, graph serialization, or rendering are required. The local control-server method allowlist is not expanded by this revision.

## Verification

Static source inspection and archive consistency only. Execute `scripts\\build\\build.cmd check`, `scripts\\build\\build.cmd test`, then exercise mouse input and clipboard in the Windows GUI. Check selection modifiers, duplicate names after multiple pastes, properties for multiple nodes, undo/redo, referenced protected nodes and container scopes.
