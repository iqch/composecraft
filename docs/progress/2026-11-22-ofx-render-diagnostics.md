# ComposeCraft — OFX render trace R08

**Revision:** `CC-OFX-RENDER-TRACE-R08`, based on `CC-OFX-TREE-SEARCH-R07.1`.

The user observed that OFX graph nodes were inserted but appeared not to produce raster output. The existing diagnostic window contained IPC and queue messages, but did not receive events from the registered OFX kernel. This patch adds an opt-in, bounded, thread-safe in-memory trace to `composition-node-ofx` and forwards events to the existing GUI Diagnostics window. The trace does not change the render result, manipulate the graph, or store plugin paths in the project.

## Changes

- Expose Diagnostics from **Window → Diagnostics…**, retaining the `CC_DIAG_WINDOW` startup option.
- Add **Capture OFX**, **Refresh Viewer**, **Copy all** and **Clear** controls.
- Before each Viewer request, identify the active output, frame and reachable OpenFX nodes, or explicitly report that none are connected.
- Record output extent negotiation, source clip ROI, upstream pixels, native render start/success/error and resulting pixel summary. Report failed stages by name and include the returned native error message. Observe full-frame cache misses.
- Limit expensive sampling to a maximum of 2048 pixels per event; retain at most 1800 pending OFX events and 2400 visible log lines.
- Capture is disabled when the window is closed, and does not require adding dependencies to the GUI-independent composition core.

## Manual Windows verification

1. Apply R08 over R07.1, then run `scripts\build\build.cmd check` and `scripts\build\build.cmd test`.
2. Create `Checkerboard → OFX filter → Viewer`; choose the Viewer and open **Window → Diagnostics…**.
3. Enable **Capture OFX**, click **Refresh Viewer**, then inspect the first error or the `OFX native render OK` line and pixel statistics.
4. Connect the same Viewer directly to Checkerboard and press **Refresh Viewer** again. The log should report zero reachable OFX nodes.
5. Disable Capture OFX or close the window. Normal Viewer rendering should still work without continued OFX logging.
6. Press **Copy all** and send the transcript with the exact effect name and project context if the output remains blank.

## Verification status

Only source-level and manifest checks are available in the authoring environment; the Rust toolchain is not installed. Real Windows GUI tests and third-party OpenFX compatibility remain unverified. This is an instrumentation patch, not an asserted fix for the underlying missing pixel result.
