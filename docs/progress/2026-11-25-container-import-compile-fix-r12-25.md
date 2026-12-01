# CC-NESTED-CONTAINER-IMPORT-FIX-R12.25

## Scope

This patch fixes the Windows Cargo build failure reported for ComposeCraft R12.24 in `crates/composition-engine/src/pull.rs`. The new nested-container implementation left `Pixel`, `Channel`, and `Raster` imported twice in the same module. Rust reports three `E0252` errors and two related unused-import warnings.

The existing module-level imports remain authoritative. The duplicate `Pixel` from the lower `super` import and the redundant `composition_node_api::{Channel, Raster}` import have been removed. No algorithms, public types, container-port behavior, nested OFX execution, or GUI controls change.

## Verification

- Confirmed that the patched `pull.rs` is based byte-for-byte on the R12.24 source patch before editing.
- Inspected the imports and confirmed that `Pixel`, `Channel`, and `Raster` are each imported only once at the module level.
- Confirmed `PacketExecutor::rgba_region_frame`, container evaluation and regression tests remain unmodified.
- Rust/Cargo are not available in the authoring environment; successful compilation has not been verified.

## Windows check

Apply over R12.24, then run `scripts\build\build.cmd check`, `cargo test -p composition-engine -p composition-core -p former automation crate`, and the normal GUI build. Report any compiler diagnostics that emerge after this import error is resolved. Rebuild AniCraft if relying on the updated embedded ComposeCraft runtime in its binary.
