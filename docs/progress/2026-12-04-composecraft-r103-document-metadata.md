# ComposeCraft R103 — persistent document metadata and AniCraft Python parity

- Based on current R102; only ComposeCraft source files are modified.
- Metadata belongs to `composecraft-automation::Controller`, not Python bootstrap globals or a separate configuration file.
- `user_metadata` is serialized in project JSON; missing data loads as null and reads as `{}`.
- Exact shared Python document methods: `get_metadata()`, `set_metadata(value)`, `update_metadata(dict)`; follows AniCraft semantics including any JSON value for full replacement.
- Legacy ComposeCraft per-key `metadata(key, value)` remains a convenience on object metadata. Additional clear/delete methods are available.
- The `Document` handle exposes document metadata in its snapshot and can modify it through the root controller.
- Saves, loads, new project, snapshots, Undo/Redo, dirty detection, and revision invalidation all use the same stored metadata; metadata changes do not invalidate raster render caches.
- Added tests for empty documents, round trips, unrelated documents, undo/redo, null/non-object values, and missing legacy field.
- Python bootstrap and `python_objects.py` syntax checked locally. Windows Cargo build and GUI integration must be verified on the operator's machine; no remote commits or pushes performed.
