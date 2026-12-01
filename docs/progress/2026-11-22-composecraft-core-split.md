# 2026-11-22 — ComposeCraft core/GUI split, first integration

## Applied source changes

- Copied the existing native graph, node, pixel model, evaluator and behavioral tests from `compositor-core` into the new owner `composition-core`, then replaced `compositor-core` with a forwarding compatibility re-export.
- Copied the progressive stripe renderer, engine, scheduler and tests from the retired rendering crate into `composition-engine`, then replaced the retired rendering crate with a forwarding compatibility re-export. The old crate's example remains usable.
- Added `PreparedGraph`, `RenderSettings` and `GraphInputAdapter` to `composition-core`. The first adapter is JSON, accepting both an explicit render plan and legacy saved ComposeCraft project envelopes, preserving `ui` layout metadata.
- Added a new `RenderEngine::submit(prepared, source)` and `render_prepared(prepared, source)` contract. The compatibility `start(graph, output, options, source)` method remains for existing callers but is not the recommended new interface.
- Rewired ComposeCraft `CompositionRuntime` to submit a prepared graph to `composition-engine`, without changing the PhotoCraft IPC schema.
- Rewired the controller's native pixel-local Viewer/Write execution to the common `composition-engine` with existing decoded Read sources. The existing OFX full-frame callback is retained for reachable enabled OFX nodes.
- Added `compose-check` and `compose-render` headless commands plus a JSON test script with explicit computation settings and persisted node layout metadata.
- Updated GUI branding to ComposeCraft, retained historic source paths/binary entrypoints, bumped the GUI revision to `CC-CORE-SPLIT-R01`.
- Added `core-check` / `core-test` Windows build modes independent of GUI and Python setup. The script remains CRLF-encoded to avoid earlier CMD parser regressions.

## Static checks performed

- Parsed all workspace, crate and application TOML manifests and `Cargo.lock` with Python's `tomllib`.
- Parsed `examples/basic-composition.json` with a JSON parser.
- Verified workspace membership, local path dependencies, compatibility facade exports, direct engine calls from the controller and composition runtime, the revision marker and CRLF build script.
- Compared source ownership with the legacy reference editor snapshot and the the earlier development patch diagnostic patch; the new core uses the latter as baseline for the GUI/session changes.

No Rust compiler or Windows runtime is installed in the authoring environment. Cargo compilation, tests, GUI startup, IPC compatibility and render pixel correctness require the operator's local build confirmation. Do not treat static manifest checks as compiler validation.

## First verification on Windows

From the repository root:

```cmd
scripts\build\build.cmd core-check
scripts\build\build.cmd core-test
```

If these pass, proceed to `scripts\build\build.cmd check` before `scripts\build\build.cmd release`. Avoid `rebuild` or cleaning `target` unless a reproducible stale-artifact error requires it. The first compile of newly named crates may cost more than later compiles because Cargo tracks crate identity; this patch does not create a new build profile or a second target tree.

## Not yet implemented

- Dynamic file-backed per-tile Read streaming, true ROI-aware spatial and temporal kernels, tiled OFX, incremental node caching or GPU pipelines.
- Arbitrary USD-composition inputs; only the adapter boundary and common graph contract are in place.
- A GUI UI switch between in-process and external CLI render execution; both paths exist at API/CLI level, but the UI does not yet choose an executor.
- Live progressive Viewer repaint in the standard ComposeCraft application (the PhotoCraft Composition session already sends incremental stripes).
- Direct integration with PhotoCraft, AniCraft and VectorCraft render pipelines; these will follow after ccore stabilization.
