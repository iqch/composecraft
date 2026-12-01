# Node topology editing and drag gestures — 2026-11-21

## Request

Preserve pipeline connections when removing a node; insert a newly created node into the downstream path; insert an existing node into a cable after hovering; implement a rapid shaking gesture that bypasses or detaches node connections (normal, Ctrl, Alt); move Center Node into Controls as an eye button before the node name.

## Implementation

The independent graph engine validates atomic bypass, splice, insert-after and detach operations. The automation controller exposes `graph.detach`, `graph.insert_after`, and `graph.add_after` and retains `graph.remove` and `graph.splice`. The GUI uses one-shot shake recognition and hold-on-cable insertion. All mutations are routed through the controller's history and use the same node IDs and source-output mapping as serialized project graphs.

## Acceptance checks

1. Build/test/run on Windows. Confirm existing reference editor and OpenFX features still build.
2. Remove an intermediate processing node with multiple downstream consumers; every consumer should reconnect to the first input's upstream source. Undo must restore the node and its wires.
3. Add Grade or Merge after a selected processing node with the context menu; existing downstream nodes should now consume the new node. Undo should remove the inserted node and restore the original wires in one action.
4. Drag a disconnected processing node over a wire, hold for approximately 450 ms without releasing, then move away. Insertion should have already occurred and should not repeat on release.
5. Shake an intermediate node back and forth quickly with no modifier, Ctrl and Alt. Verify all three bypass/detach results and Undo; normal gradual dragging should not trigger detachment.
6. Verify selecting an undeletable reference node and pressing Delete does not discard its stored position or sockets.
7. The eye icon in Controls centers the selected node without changing topology; Node Info no longer displays the Center Node button.

## Verification status

The source patch has been statically examined. No Rust toolchain or native Windows GUI is available in the authoring container, so compilation and interaction remain unverified. No code comments were introduced.
