# ComposeCraft R120 — Permanent Viewer with V on empty Node Graph

- Press **V** with an active node selected and the pointer over empty Node Graph space to add a **permanent Viewer** centered under the pointer and connected to the selected node's image output.
- Press **V** over an existing node to retain the previous temporary, held-key preview behavior. Releasing V dismisses that temporary preview; it does not remove a permanent Viewer.
- No new Viewer is created above any node, its socket area, or the graph's context display. Keyboard text input, modifier keys, other panels, open search dialogs, and empty selection do not trigger creation.
- If a Viewer is selected, its image-producing source is reused. If the selected node has no raster output, the command displays an error rather than creating a disconnected Viewer.
- The Viewer is inserted using `graph.add_connected_viewer` through the automation Controller; creation and connecting constitute one undoable graph operation, without rewiring downstream nodes.
- The new Viewer is selected and activated for display. Graph coordinates use the current zoom and pan and center the new node on the cursor; placement is saved in the UI layout.
- Regression tests cover atomic connection and undo, invalid sources, source resolution and pointer position after zoom/pan.
- Verify with `cargo check --workspace --all-targets` and `cargo test -p composecraft-automation -p composecraft`, then test V over empty graph versus over a node in the GUI. No Rust toolchain or Windows GUI was available in the patch-authoring environment.
