# R12.66 — PolyCurve multi-block editor and CN.007

The PolyCurve Properties inspector now manages a stack of independently enabled curves. Add with `+ Curve`, select a block for on-screen control-point editing and Colored Curve tune controls, reorder with arrows and remove with `Remove selected` or the individual block's Remove command. At least one curve always remains. Blend, fill/stroke, white default control colors and per-block native JSON source are represented in the serialized `NodeOp` from Craft Compositor.

Each block has a Curve JSON path, Browse, Import / Reset, and Export. Browsing to a JSON file or finishing path entry attempts to load the native bundle before further edits; Reset deliberately reloads. The node context menu offers Import/Reset/Export for its primary block. Full CN.007 `curves + debris` is kept in the operation rather than discarded after the editable controls are extracted. The inspector displays native and Debris counts and allows changing each Debris binding blend coordinate.

File opening and replacement are done by the application, not `composition-core`. Export validates the native bundle and serializes it before creating a unique temporary file in the destination directory. An I/O failure leaves the existing target in place; any unreplaced temporary file is cleaned up. Graph updates go through the existing Controller command channel.

This patch requires CORE-R26, built against Craft NURBS CN.007. The ComposeCraft Git dependency on `craft-compositor/main` remains unpinned in `Cargo.toml`; `Cargo.lock` must be deliberately updated after publishing and checking CORE-R26.

Rust/GUI were not executed in the patch environment. Check multi-block ordering, one-block minimum, control movement after CN JSON import, reset versus tweak, complex pasted/debris data and full/ROI render parity on Windows.
