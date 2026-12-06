# ComposeCraft R119 — spatial output preview and verified revision reporting

- Introduced root `REVISION` with `CC-R119`; build.rs reads it instead of determining the current revision from historical R12.xx progress notes.
- `COMPOSECRAFT_REVISION=ON` opts into the revision suffix in the native window title. Without that environment value, the normal window title has no revision suffix. Diagnostics always report the embedded app revision and linked core revision.
- At build time, read the resolved `composition-core` Git source commit from `Cargo.lock`; expose it alongside the core revision embedded by the library. `local` denotes a local source without a Git source line.
- When selecting Line / 4Points / Symmetry, temporary Spatial Preview now explicitly renders the selected node's raster output even if it already participates in the active Viewer graph. It does not alter permanent graph connections. When selection is cleared the standard Viewer is restored.
- Added explicit preview and Viewer-pipeline regression tests for an opaque white Line over red/background and selection routing.
- A missing Line on the final output remains unverified until the tests and a GUI smoke test run. Spatial Preview helps distinguish a stale/mismatched Viewer from an error in the core renderer.
- Verify: `cargo check --workspace --all-targets`, `cargo test -p composecraft-automation -p composecraft`, and launch with `COMPOSECRAFT_REVISION=ON`.
- Compilation and tests were not run in the patch-authoring environment (Rust toolchain unavailable).
