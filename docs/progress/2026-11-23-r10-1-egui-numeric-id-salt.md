# ComposeCraft R10.1: numeric input key bounds

Revision: `CC-VIEW-DEPS-ENTER-READER-CACHE-R10.1`. Base: `CC-VIEW-DEPS-ENTER-READER-CACHE-R10`.

The pinned `egui` fork requires both `Hash` and `Debug` for values passed through `Ui::make_persistent_id` via `AsIdSalt`. the legacy number-field helper previously constrained its key only to `Hash`, causing compilation error E0277 in `gui.rs`.

The key type now requires `std::hash::Hash + std::fmt::Debug`. All current call sites use tuples of node IDs, labels, string references, and numeric indices, which satisfy both traits. No numeric editing behavior, graph invalidation, Reader caching, or native OFX behavior changes.

Windows validation: `scripts\build\build.cmd check` followed by `scripts\build\build.cmd test`. Neither command was run in this environment because Cargo/rustc are unavailable.
