# ComposeCraft R12.77 — revision derived from source history

The GUI title and Diagnostics window previously used the fixed constant `CC-AUTOKEY-TWEAKS-R12.63` in `apps/composecraft/src/diagnostics.rs`. Rebuilding newer revisions therefore kept displaying R12.63.

`apps/composecraft/build.rs` now determines the largest revision pair `R<major>-<minor>` or `R<major>.<minor>` in filenames under `docs/progress/`. It exports `COMPOSECRAFT_BUILD_REVISION=CC-R12.77` for this source snapshot, consumed by `diagnostics.rs` with `env!`. The existing `gui.rs` already uses the `REVISION` constant for the title, so no extra GUI changes are required.

Cargo watches the `docs/progress` directory, rerunning the build script when revision notes change. Later deltas should continue including an appropriately numbered `docs/progress/*-r12-NN.md` note. This is a *source/delta revision*; it is intentionally distinct from the Cargo package version `0.3.0`, document editing revision counters, and the Craft Compositor engine's own revision. The build script does not perform Git operations or change Cargo.lock.

Validation: source inspected and a static filename-parsing check performed. Rust/Cargo and the Windows GUI were not run in the authoring environment. To verify after applying the delta, run `scripts\build\build.cmd check` and then launch a newly built executable; its title and Diagnostics should display `CC-R12.77`. Beware an older running application or an EXE at a different path.
