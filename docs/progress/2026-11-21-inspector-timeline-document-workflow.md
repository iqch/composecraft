# 2026-11-21 — Inspector, compact Timeline, document workflow and history

## Requested workflow

The operator confirmed the previous reference editor Rust GUI built. The screenshots showed the node description/color in Controls, an oversized title-bearing Timeline overlay, text-path project dialogs, and Read path/frames controls consuming vertical space. The requested corrections are tracked here.

## Implementation changes

- Node Info owns editable description and class-color override; the Description field uses available width, and the Center Node action recenters the graph viewport on the selected node. The Delete Node button has been removed from Controls.
- The Timeline overlay is now approximately half-height, with an immediate Viewer-edge trigger, no title row or decorative border, a monochrome pin at the left of the transport bar, backward and forward playback around the frame number, and a fitted-image rectangle that excludes the pinned timeline area. A pinned Timeline may be relocated to the top by double-clicking the central horizontal splitter; the hover-sensitive edge follows its placement.
- File operations use native OS dialogs: Open, Save, Save As, Import JSON graph; Revert reloads the last project file; Exit closes the native viewport. Shortcut actions match the file/edit menu labels.
- At startup, search for `scripts/start.json` relative to the working directory and ancestors of the executable. Graph JSON and Rust project JSON are accepted. Without a startup file, create one Viewer node.
- Undo/Redo are maintained by the shared `Controller`, exposed as `project.undo`, `project.redo`, `project.history` through the existing command dispatcher. State includes graph, settings and document UI metadata. Snapshots are in-memory and bounded to 128 entries. A short coalescing window groups repeated edits of the same kind.
- Read/Write file chooser precedes the wide path entry. First/Last and optional Step appear on one horizontal row.
- Four-pixel splitters collapse panels below minimum dimensions; Layout menu can restore hidden panels. The horizontal splitter switches pinned Timeline between top and bottom edges; when not pinned it retains the previous Viewer/Graph swap operation. States serialize as part of the GUI document.

## Agent verification versus operator verification

The authoring environment has no Rust toolchain and cannot verify the GUI at runtime. The following operator checks are required before describing the update as working: `scripts\build\build.cmd rebuild`, `scripts\build\build.cmd test`, launch with no startup JSON, import a valid startup graph, use Open/Save/Save As/Revert, repeat edit/undo/redo for an operation and a port-layout change, drag both splitters to collapse/reopen, double-click the horizontal splitter with Timeline pinned, and verify native Read/Write browse dialogs.

No legacy `.ntp` parsing or project-format conversion is provided. Unsaved-change prompts and undo grouping of every interactive frame are outside the current scope. Runtime actions like renderer progress, playback position and changing which Viewer is selected are not document undo history.
