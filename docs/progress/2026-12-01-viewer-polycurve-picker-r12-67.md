# ComposeCraft R12.67 — PolyCurve selection directly in Viewer

The Viewer displays a compact floating list when the selected graph node is a PolyCurve. The list contains every curve block in draw order, including the primary block and disabled blocks. Each row displays its ordinal number and, when available, the source JSON file stem. The selected row is highlighted and disabled rows are muted. The list scrolls for large stacks.

Click a row to make that block active for the existing on-screen controls (control vertices, corner flags, weights, adding/removing vertices and color swatches), as well as the Properties/Tune inspector. This is the same `active_polycurve` state used in the Properties editor; selecting a curve is a UI action and never calls `graph.set_op` or creates an undo entry. The previous floating vertex-color dialog and pending drag/add interactions are cleared when switching blocks to avoid editing the previous block accidentally.

Shift-drag the list header or any curve row to reposition the overlay inside the image viewport. Normal clicking selects a curve; dragging the image or its NURBS control points retains existing behavior. A saved session-local position is kept per node and clamped when the viewer is resized. Deleting a node or opening a different project clears obsolete positions.

Only `apps/composecraft/src/gui.rs` changes; the data model, JSON schema and Craft Compositor are unchanged. A pure layout regression checks placement in large and small viewports. Rust compilation and Windows GUI behavior are unverified in the patch authoring environment. Check that the overlay can be moved with Shift, that selecting each row reveals the corresponding vertices, and that selecting a disabled block does not enable it.
