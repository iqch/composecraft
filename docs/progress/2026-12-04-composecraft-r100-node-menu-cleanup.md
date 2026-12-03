# ComposeCraft R100 — node creation menu cleanup

Basis: ComposeCraft R99 (R94 with R95, R96, R97, R98, R99 applied).

- Removed the separate Node Catalog window, its Window-menu and context-menu entries, its state, implementation and module import.
- Removed the no-longer-used Merge submenu. Merge and Pan belong to Image.
- Moved AnimCurve and ExternalSource to Other.
- Preserved the single built-in node definition list for both context menus and Tab creation search.
- The independent OpenFX Browser and OpenFX scan remain available.
- Added a test for unique kinds, nonempty categories and the four requested node placements.

Validation: static source checks and ZIP integrity; Rust/Cargo and Windows GUI not run in preparation environment.

The obsolete `apps/composecraft/src/node_catalog.rs` module and `docs/node-catalog.md` documentation file are overwritten with empty files so ZIP overlay application removes their contents without requiring a separate command. Neither is referenced by active code or documentation. For a clean Git tree, these two empty files can eventually be removed entirely by `git rm`.
