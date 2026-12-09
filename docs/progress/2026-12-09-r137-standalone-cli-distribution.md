# ComposeCraft CC-R137 — standalone CLI distribution

The `apps/craft-compositor-cli` package is a workspace member independent of the ComposeCraft GUI. It depends directly on the upstream `craft-compositor-cli` client package by Git and contains only a minimal binary entry point. The executable target is `craft-compositor_cli`.

The `apps/composecraft` package now has explicit GUI, `composecraft-cli`, and `cc` bins with automatic binary discovery disabled, so the old `apps/composecraft/src/bin/craft-compositor_cli.rs` (which may remain from an extracted R136 ZIP) is neither built nor used. Neither the GUI nor `composecraft-runtime` calls the standalone renderer.

`scripts/build/build.cmd release` builds the entire workspace and verifies `composecraft.exe` and `craft-compositor_cli.exe` in the shared release target directory. The executable is a standard companion deliverable, not a feature flag or runtime submodule. The Git dependency must be refreshed **after** R64 is published so the new upstream CLI package exists at the resolved commit. Do not compile ComposeCraft before verifying the new client in the Craft Compositor repository.

No automatic build of this executable is added to AniCraft. Cargo/rustc and Windows GUI build were unavailable in the authoring environment.
