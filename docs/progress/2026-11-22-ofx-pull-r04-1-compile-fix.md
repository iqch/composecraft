# CC-OFX-PULL-R04.1 — PreparedGraph import repair

Date: 2026-11-22. Base revision: `CC-OFX-PULL-R04` from `earlier patch from 20261122_1922.zip`.

The Windows build reported `error[E0425]` at `crates/former automation crate/src/lib.rs:101`, where `ActiveWritePreview.prepared: Arc<PreparedGraph>` used the type without importing it. `PreparedGraph` is publicly exported by `composition-core` and the retired automation crate already depends on that crate. Add the missing import without changes to the execution code or dependency graph.

The GUI revision string is now `CC-OFX-PULL-R04.1`. Static checks confirmed that the exported type and import are present and that the patch ZIP contains full files at source-root-relative paths. Local Cargo/rustc were unavailable. After applying over R04, re-run `scripts\build\build.cmd check`; if errors remain, report the newly generated log.
