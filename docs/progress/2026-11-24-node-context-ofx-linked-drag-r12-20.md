# CC-NODE-CONTEXT-INSERT-LINKED-DRAG-R12.20 — 2026-11-24

## Scope

A node's own context menu includes the same hierarchical OpenFX catalog as the empty Node Graph menu. It uses the catalog already populated by `ofx.scan` and the common `ofx.add` controller operation. If the plug-in cannot be instantiated, the OpenFX Browser opens with the failure diagnostic. Successful insertion does not open or require the Browser.

The controller's `ofx.add` accepts optional `after` and `replace` arguments. With `after`, a non-generator OFX node is inserted below the identified node and its first input receives the previous source; former connections from the source's primary output are rewired to the inserted node. Generator OFX nodes (zero inputs) are created without a connection. With `replace=true`, the specified node retains its ID and the operation is replaced, subject to graph validation; the UI retains the existing Ctrl-to-replace behavior. Graph edits are atomic and enter Undo as one controller operation. The GUI does not bypass controller commands.

## Layout

When a node is inserted from another node's menu, the new node's top edge is the source's bottom edge plus a gap of 25% of a standard 168-unit node width (42 graph units). The inserted node is horizontally aligned with the source. The affected downstream subgraph is found from the graph before the insertion, and is moved down as a group only if the new node would otherwise overlap its highest existing row. Existing downstream relative offsets, branches and unrelated nodes are preserved. Nodes' positions remain UI data, not render dependencies.

## Drag modifiers

- No modifier: move only the grabbed node.
- Shift: move the grabbed node and all nodes reachable downstream by output connections.
- Alt: move the grabbed node and all upstream input dependencies.
- Alt+Shift: move the union of those two directional sets, without sweeping across unrelated parallel branches.

Each node is moved once per frame even when several paths converge. During a modifier group move, shake-to-detach and automatic connection splicing are suppressed so the graph's connections are unchanged. When modifiers are released during the same drag, group membership follows currently held modifiers; splice suppression persists through the gesture. Moving without modifiers retains the former behavior.

## Verification

Rust unit tests cover branched and convergent topology traversal, both directions and their union, avoiding duplicate translation, downstream spacing after insertion, atomic described OpenFX insertion, Ctrl-replacement preserving node IDs, and failed insertion rollback. The native OFX host and external plug-ins are untouched. The authoring environment has no Cargo/Rust toolchain, so compilation and Windows GUI interaction have not been verified.

Run `scripts\build\build.cmd check`, then the normal build. After scanning OFX plugins, right-click an existing node, choose an effect within the OpenFX submenu, and verify its new position, connections and Undo. Test Shift, Alt and Alt+Shift dragging on a branched graph, also checking that Ctrl-to-replace and unmodified shake-to-detach still behave as before.
