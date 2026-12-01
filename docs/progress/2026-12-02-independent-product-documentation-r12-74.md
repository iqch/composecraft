# R12.74 — Independent ComposeCraft documentation

Date: 2026-12-02.

ComposeCraft is described as an independent node-based image compositing and procedural
drawing application. Its GUI, graph operations, OpenFX integration, embedded Python, and
rendering libraries are documented in terms of their own capabilities and interfaces.

- The root README describes the product directly rather than comparing it with another editor.
- The interactive editor contract is defined in `docs/editor-contract.md`.
- `docs/node-catalog.md` distinguishes an archival external plug-in list from runtime discovery.
- Project status, engineering decisions, host integration notes and development history
  use neutral technical language. Historical records are retained, not silently discarded.
- `docs/shaders.md` describes GLSL/OpenFX and proposed WGSL support in terms of actual
  ComposeCraft contracts and prerequisites.

Two superseded vendor-comparison Markdown paths are replaced by neutral documents.
Remove the superseded paths after applying this delta. The separate migration script
checks their hashes before removal, so user-edited files are never silently discarded.

No Rust implementation, Cargo manifest, build script or binary was modified.
Documentation links and language were checked statically; no Cargo or Windows runtime
verification is claimed for this documentation-only revision.
