# 2026-11-21 — References, graph outputs, OFX discovery and GUI fixes

This patch updates the reference editor Rust workspace following operator review of the November 21 GUI.

- The create-node window is positioned at the mouse pointer; the frame ruler shows a hover candidate frame and the transport controls are centered.
- Collapsed Properties/workspace panels expose a recovery handle rather than leaving a hidden splitter.
- New/Open/Import/Revert/Exit run through one unsaved document confirmation. The system window close event also has a guard.
- Nodes offer a context menu to append a downstream node or Ctrl-replace an existing node, preserving its outgoing connections.
- `compositor-core` and the retired automation crate provide cross-project references with namespace, protected deletion, source ID tracking and missing-node placeholders.
- Multiple typed outputs and source-output indices are serialized with legacy JSON defaults. Execution remains defined only for the primary RGBA output.
- A separate Rust crate discovers native OpenFX plugin binaries and reads metadata through the specified C ABI. The GUI lists discovered plugins and saves OFX nodes, but plugin render actions and host suites are not yet implemented.

Constraints: no comments inside application source. Code and Markdown updated. The build was not executed in the authoring environment because cargo/rustc are not installed. GUI behavior and native plugin loading require Windows validation.
