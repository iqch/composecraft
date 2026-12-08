# Diagnostics — editor-only input probe (CC-R125)

The **Diagnostics** item in **Create Node → Other** (or the Tab node search) is an editor-only temporary node. It has one input socket and **no outputs**. It does not create a `NodeOp`, a graph edge, a render request, a project node, an Undo record, or a protocol message. Its presence, location, connection, selection and last report are **not serialized** in either the project graph or `GuiDocument`, and are lost when the application session ends or a new project/host graph replaces the active document.

## Using it

1. Create **Diagnostics** in the Node Graph. It can also be created from a real node's context menu; that variant connects to the chosen node's primary output.
2. Drag a cable from any real node's output socket to the Diagnostics input socket, or click the source socket and then the Diagnostics input. The cable is an editor-only overlay.
3. One report is generated for the selected output and current frame. The app opens the existing **Diagnostics** window when the result arrives. Subsequent frame or input changes do not produce repeated messages automatically.
4. Select the Diagnostics node and click **Log Input Now** in Properties to request a fresh report. The same command is in the temporary node's context menu. Disconnect and Remove are editor-only controls.

The report names the producer and selected output, enumerates the output's described channels and samples a single-pixel ROI of its `Packet` when the engine can evaluate it. Raster reports include declared format, components, pixel precision, dimensions, alpha and crop metadata; curves and ramps include their number of control points/stops; named scalar/static/point/matrix or animation channels are described without dumping full image buffers. If native CurveFiles are available from AniCraft/ComposerCraft, the report also lists their names and available control-point counts as a **host-side catalog**, explicitly distinguished from the selected output contents. The current `geometry:` Context selectors and resolved values are included for the chosen frame.

A separate worker performs inspection. Failed reads (for example, an unavailable host raster or an unsupported output) are described as unavailable instead of being substituted with fabricated values. Some upstream kernels may still perform computation while generating a one-pixel sample; this happens **only for the diagnostic request**, not as part of normal compositing.

## Noninterference contract

- No input or output of this temporary element is added to the underlying `composition-core::Graph`.
- The node and its wire never participate in Viewer/Write renders, render scheduling, composition updates, exports, `.json` saves, Undo/Redo, AniCraft exchange or the Python/MCP graph API.
- Editing the temporary node does not change the graph revision, output dependency key, FX serialization, or ordinary Project UI data.
- Reset or reopening of a document drops all these nodes.

The implementation is confined to the ComposeCraft desktop editor (`gui.rs` and `transient_diagnostics.rs`); no new Craft-Compositor node type or dependency release is required.

**Verification status:** source-level tests are included. Full Windows GUI/cargo verification is pending.

## CC-R131: Active diagnostic sink and compact summaries

Diagnostics behaves as an **independent Viewer-like evaluation sink**: it reads
its connected output even when no ordinary Viewer is attached to that branch.
It refreshes once when the frame or graph render revision changes, and the
**Log Input Now** button forces a further reading. It remains an editor-only,
non-persistent tap and is not serialized, rendered into pixels, exported, or
sent to AniCraft. The evaluation may execute upstream nodes, just like Viewer.

The report begins with non-truncated system/curve names and counts, e.g.
`PARTICLES 'ps' count=160`, `CURVE 'Curve' control_points=4`; raster ROI and
metadata follow, then at most three example particle records. The full
particle array or pixel buffer is never dumped into the log.
