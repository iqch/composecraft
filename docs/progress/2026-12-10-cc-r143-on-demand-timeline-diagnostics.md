# ComposeCraft CC-R143 — on-demand timeline diagnostics in the graph editor dock

Source baseline: CC-R142. Craft Compositor CORE-R68/R69 remains an external Git dependency. No compositor rendering kernels, graph schema, or Cargo dependencies were changed.

## User-visible behavior

- If and only if `COMPOSECRAFT_NODE_DIAGNOSTICS=ON`, a `Diagnostics` tab appears beside `Node Graph`, `Curve Editor`, `Dope Sheet`, and `Python Console`, in the very same dock region. It is not a separate window and respects the existing resizable Viewer/Graph splitter.
- No frame is rendered by opening this tab. `Calculate diagnostics` starts one explicit profiling sweep of the project frame range (inclusive). A worker evaluates all enabled Viewer branches for every frame in ascending order. It never writes Writer output to disk.
- The existing CORE `NodeExecutionStats` counters are captured after each frame. Y axis uses `inclusive_ns / 1,000,000` (total **milliseconds per frame**, summing the node's executions across ROI bands); X axis shows frame numbers. Nodes not executed in a frame have no point there.
- The left panel has individual node checkboxes and `All` / `None` controls. Curves use the same color logic as the Node Graph (`Node.color`, falling back to its class color). Hover near a point or a line segment shows the node name, nearest frame number, total milliseconds, executions and cache hits.
- The run displays progress, supports cancellation and retains completed samples when the user switches editor tabs. Pressing `Calculate diagnostics` again starts a fresh measurement. Failed frames are reported without inventing data.
- While profiling, automatic GUI previews are suspended to prevent concurrent Viewer jobs from clearing the same global per-frame diagnostic counters. Normal preview resumes at completion or cancellation.
- Selection state and tab identity are UI-only. The existing UI `editor_tab` number `3` is used for Diagnostics; old values `0..2` are unchanged. On document replacement, profiling stops and clears its results.

## Scope and constraints

- Rendering uses `composecraft_automation::render_preview_snapshot` and existing CORE statistics; no new dependency is required.
- CORE's diagnostic totals are *inclusive per-node elapsed time*, not an exclusive CPU profiling trace. Summing times across nodes may double-count nested or parallel work; the plot makes no claim about exclusive CPU time.
- A Viewer is required. A detached or disabled branch does not produce timing data. Historical samples remain a snapshot until an explicit recalculation.
- A parallel external render or remote job could still compete with the global diagnostic store. The GUI suppresses its own automatic Viewer during measurement, but does not serialize unrelated external processes.

## Changed files

- `REVISION`
- `apps/composecraft/src/gui.rs`
- `apps/composecraft/src/performance_diagnostics.rs` (new)
- `docs/progress/2026-12-10-cc-r143-on-demand-timeline-diagnostics.md` (new)

## Verification

Verified file inventory, source shape, migration of editor tab values and ZIP CRC. Rust/Cargo and Windows GUI were not available in the patch environment. Unit tests in the new module cover timing conversion, non-automatic execution at construction and ignoring cancelled/obsolete run events; their execution remains unverified.
