# ComposeCraft R108 — ChannelMath / Merge

Source: `cc.R107.zip`, integration target: Craft Compositor CORE-R26 based on `craft-compositor.R25.zip`.

- Added `ChannelMath` to the Image node category in the shared context/Tab menu, default creation and Properties. Inputs A, B, Mask inherit their names and socket count from `NodeOp` and map to three raster connections. Independent R/G/B/A selectors support A, B, A+B and A*B. Mask channel and inversion use the existing Grade/ColorCorrect UI controls.
- Merge gains `On Top` next to Over; the same operation is visible in PolyCurve blending and generator Apply.
- ChannelMath is permitted by the in-memory MCP command policy, and the application output-size resolver traces it through A (with fallback to B).
- No renderer code was duplicated in ComposeCraft. Runtime implementation remains in the shared Craft Compositor library.

## Dependency and validation

The source archive's ComposeCraft workspace depends on the Git `main` branch of `https://github.com/iqch/craft-compositor` with Cargo.lock selecting an older commit. Publish CORE-R26 only after its own checks, then update the app lockfile to the verified Git commit before building CC-R108. This source patch does not invent a future commit SHA or manufacture lockfile results.

This patch is source-only. Rust compiler, Windows build and running UI were not available in the patch environment. Run `cargo check --workspace --all-targets`, `cargo test --workspace` and a GUI check on Windows after synchronizing the core revision. Ensure existing documents load, RGBA values match the core fixtures, the mask applies at partial alpha and A/B/Mask sockets are reconnectable.
