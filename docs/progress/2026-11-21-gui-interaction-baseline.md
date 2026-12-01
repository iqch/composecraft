# ComposeCraft GUI compatibility pass — 2026-11-21

## Operator request

Align the emerging Rust GUI closely with legacy reference editor's widget placement and user interactions. A build log was supplied during this task. The operator explicitly requested that ordinary error reports be incorporated into the ongoing patch instead of triggering a separate urgent patch.

## Work included

- Replaced the full-width static node palette with compact grouped categories at the left of the Node Graph.
- Added adjustable Viewer height and Properties width, plus Layout → Reset Layout.
- Added Node Graph zoom and middle-mouse pan, F framing around selected/all nodes, Ctrl+F find, and N rename.
- Added the early application node creation shortcuts R/W/G/C/M, while leaving Blur's B shortcut unassigned until Blur exists.
- Added Viewer RGB/R/G/B/A/Y channels and display selector.
- Connected render menu actions and F5/F7 shortcuts to Write rendering through Controller.
- Disabled editor tabs whose engines do not yet exist; hid the Python Console by default.
- Included the independent compositor-core consistency patch (full files) so former automation crate can resolve the revised Read/Write API.
- Did not modify PhotoCraft or copy the GPL reference editor implementation.

## Build feedback and verification

The only accessible previous log is the original Windows release diagnostic log and reports the absent `BoundaryMode`, `Read`, and `Write` interface. This patch includes the previously authored core consistency fix, but its successful compilation is not asserted. Static checks were done on source structure, JSON/ZIP paths and absence of comments in newly edited Rust source. Cargo/rustc are not available in the assistant environment.

## Remaining discrepancies

The early UI requirements included arbitrary dock layouts, functioning Curve Editor and Dope Sheet, drag-to-connect wires, Viewer A/B input switching, timeline/Viewer overlay and precise mouse shortcuts. This pass does not implement those. Node coordinates are still session-only and the original OFX knobs do not yet have full parity with native reference editor.
