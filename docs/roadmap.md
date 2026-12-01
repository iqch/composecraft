# Product and engineering roadmap

This roadmap distinguishes implemented baseline from proposed milestones. Sequence may change with operator feedback. Do not claim these stages are already delivered.

## Milestone 0 — headless foundation

**Completed in source and originally built by the operator:** Cargo workspace, Windows build entrypoint, `composecraft-core`, `composecraft-automation`, basic graph and CPU renderer, JSON-lines commands and tests.

## Milestone 1 — shared crate, GUI and Python bootstrap

**Implemented in source; latest patch requires compilation feedback:** `compositor-core` extracted as an internal crate, egui application shell, graph editor, inspector, viewer, layout-only timeline, Python module/console/startup menu. **Immediate blocker:** validate repaired fork-specific GUI API and runtime behavior.

## Milestone 2 — dependable project workflow

Implement file-backed graph/project save/load, persistent node positions, real image input/output, node graph viewport navigation and connection interactions, undo/redo, reliable timeline frame evaluation and keyboard accessible panel behaviors. Make these available via commands as well as GUI.

## Milestone 3 — Python application API

Bring Python console closer to a full REPL, robust menu injection and startup diagnostics, script asset lookup, events/subscriptions, safe main-thread callbacks, PySide6 window parenting, and Qt event integration without competing event loops. Revalidate actual current AniCraft implementation if required.

## Milestone 4 — productive compositing engine

Add caching and invalidation, render jobs, frame/time context, animation curves, ROI/tile evaluation, transform/blur/mask/channel nodes, GPU compositing, color management, output quality controls and performance tests. Do not introduce simplified placeholder FX that bypass core architecture.

## Milestone 5 — PhotoCraft FX sharing

Extract and version `compositor-core` in an independent repo if beneficial, integrate a `Compositor Graph` layer FX with PhotoCraft's document/render engine, transfer frame/time/color/alpha correctly, and validate compatible graph serialization. Deliver PhotoCraft patches separately.

## Milestone 6 — agent and plugin platform

Implement real MCP, authenticated live app control, granular file capabilities, event notifications, cancelable render jobs, stable Python/automation API, and optional OFX hosting after license and ABI reviews. Test headless/UI parity and failure behavior.

## Current short-term acceptance criteria

A successful `build.cmd check`, `build.cmd test` and interactive `build.cmd run` on the operator's machine, with the corrected GUI displaying node graph, viewer and console, is the minimum gateway to the next feature patch.

## After initial Read/Write / local remote control patch

1. Validate current source on the operator's Windows setup, correct the pinned-egui and Rust issues, and verify real PNG/JPEG→Grade/Merge→Write results.
2. Implement typed file/session/socket FrameSource and FrameSink, plus authenticated bounded binary frame streams for external agents and PhotoCraft.
3. Extend reference editor UX compatibility, exact node knob defaults, original hotkeys, Viewer A/B, context menus, dockable panels and persistent node layout.
4. Add project format/time/range and improved asynchronous queue cancellation, progress events and render management.
5. Implement explicitly authorized filesystem roots, per-command capabilities, remoting audit/security before allowing remote Read/Write and render execution.
6. Expand color tools and format pipeline (OCIO, HDR, EXR) and implement GPU paths and plugin/OFX bridge after fidelity tests.
