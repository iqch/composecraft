# PhotoCraft integration plan

## Intended product behavior

PhotoCraft will expose a **Compositor Graph** FX on a layer. The FX will evaluate a graph created in ComposeCraft or a simplified inline editor, reading the source layer as the graph's `ImageInput` and returning the evaluated output to PhotoCraft's layer composition pipeline. Both applications must consume the same `compositor-core` implementation and compatible serialized graph data.

## Present implementation

`compositor-core` already accepts host-supplied `Arc<Frame>` values keyed by `ImageInput` node ID through `render_with_inputs`. This is a usable prototype API for a layer FX adapter. **No PhotoCraft source has been patched in this project yet.** The GUI does not yet provide a persisted FX reference, layer integration or video timeline execution.

## Proposed interface

- Graph asset: versioned serialized graph stored as a PhotoCraft FX parameter/resource or referenced ComposeCraft project fragment.
- FX input binding: mapping of a designated graph `ImageInput` node ID to the PhotoCraft layer input frame.
- FX output binding: chosen `Output` node, with explicit behavior on missing nodes and invalid graph versions.
- Render context: frame/time, output dimensions, color space, bounds and quality mode; currently the evaluator only accepts width/height.
- Output: transparent/opaque `Frame` converted back into PhotoCraft's native composition representation.
- UI: compact graph FX control in PhotoCraft and full graph editor in reference editor, without separate evaluations or duplicate operation code.

## Quality and safety requirements

Preserve alpha semantics and HDR where practical; do not round-trip every pixel through display sRGB. Agree on premultiplication and transfer functions at the host boundary. Define behavior for missing media, graph evolution, undo/redo and layer duplication. Cache invalidation must react to both source pixels and graph parameters. The embedding layer must honor tile/ROI and cancellation once these are added to the core.

## Repository strategy

Keep `compositor-core` in the reference implementation's Cargo workspace until the external FX integration is ready to test. Then extract it, preserving crate name and public API, into one independent repository, with ComposeCraft and PhotoCraft using an identical pinned Git revision. Local path references are acceptable for iterative development before publishing. Do not link PhotoCraft to `composecraft` or `composecraft-automation` just to run image operations.

When PhotoCraft is modified, its changes are delivered as a separate root-relative `photocraft-YYYYMMDD_HHMM.zip`, never mixed into a reference editor archive. Prior to editing PhotoCraft, inspect the current operator-provided version, not only old snapshots.

## 2026-11-21: progressive renderer contract

The initial headless `composecraft-render` crate now provides a stream of rendered 16-row regions. This becomes the shared computation entry point for PhotoCraft Composition FX. See [render-engine.md](render-engine.md) for the implemented API, progressive event schema, cancellation rules, missing OFX tile adapter and milestones. The PhotoCraft project itself has not yet been patched with this new library; use a separate `photocraft-*.zip` when that adapter is ready and verified.
