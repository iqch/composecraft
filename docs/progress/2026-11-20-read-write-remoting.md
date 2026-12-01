# Functional image graph, render queue and remoting — 2026-11-20

## Goal

Add a practical sequence-style workflow: file-backed Read, Background, Merge, Grade and ColorCorrect, Viewer preview, Write node and render execution. Match the original application's menu/panel structure as closely as the current egui shell permits. Reserve agent-compatible and socket-compatible image transport APIs, and add a remoting toggle and launch flags similar to the workflow in PhotoCraft.

## Source changes

- `crates/compositor-core`: source-neutral operations and premultiplied linear evaluation.
- `crates/former automation crate`: image-file transport, render queue, controller revision and `remoting.rs` loopback control service.
- `apps/earlier editor application`: CLI control flags, GUI control widget and file/render operations wired to the shared controller.
- Documentation: I/O transport plan, control protocol, reference editor interaction compatibility, GUI behaviour, source status, roadmap and agent handoff.

## Deliberate limits

The socket currently carries JSON-lines graph commands but **not frame payloads**. Remote commands cannot access local file I/O or render outputs. Image bytes will need a separate authenticated, bounded, flow-controlled stream protocol. The source-based Grade/ColorCorrect implementations are incomplete versus legacy reference editor OFX nodes; original menus, shortcuts and docking remain an ongoing compliance target.

## Verification

Source and configuration were inspected and files were assembled into a root-relative patch. The local environment has no Rust/Cargo compiler; unit tests and GUI execution require the operator's Windows machine. Previous GUI build is confirmed by the operator, but that confirmation precedes this patch.
