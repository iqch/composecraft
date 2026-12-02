## R12.54 — adaptive Colored NURBS sampling

Requires published Craft Compositor CORE-R10, which uses the CN.003 API. In PolyCurve Controls > Stroke > Sampling quality, enable Adaptive sampling (default) and set Max segment (px) / Max deviation (px), default 2 / 0.25. Controls are shown for colored curves or live Input (the actual input may be colored). Values are committed on Enter, must be positive finite numbers, and are stored in graph parameters/presets. Disabling the mode restores the legacy 64-step sampling. Plain strokes and fills are unaffected. Values are in output raster pixels, not Viewer zoom. The existing R12.52 build script fetches the published engine automatically; the first upgrade changes the pinned CN.002 source to its main branch. Cargo.lock is resolved locally, not fabricated here.

# R12.51 — PolyCurve stroke caps

Requires published CORE-R09. Controls now presents separate Join and Cap dropdowns. Butt (default), Round and Square affect open strokes only, including Colored NURBS. The document and presets retain the cap; old documents retain the previous cut ends. Core rendering remains in craft-compositor. CN.002 sampling is unchanged: maximum spatial step requires a library-level feature. Rust/GUI validation pending.

# PolyCurve controls and Tune (R12.49)

The required core is CORE-R08. ComposeCraft remains a Git consumer. After CORE-R08 has passed its workspace tests and been published, `cargo update -p composition-core` from the ComposeCraft repository advances the locked Git source; check that the resolved runtime reports CORE-R08. Then run `scripts\build\build.cmd check` and `scripts\build\build.cmd`.

Controls: Local creates/uses the node geometry. Input (live) rasterizes the current upstream curve; local vertex editing is disabled in live mode. Edit input copy queries the real packet and switches to Edited input, where all vertices and the name may be edited without affecting the upstream node. Reload input for editing deliberately replaces the snapshot. A remote float source uses the same runtime path as remote preview. With no float source the existing PNG fallback is used. Reading a curve across a nested container boundary is subject to the existing scoped graph limitations.

Polygon/NURBS, Closed, Colored NURBS, vertex coordinate/color/weight/corner fields, Fill and Stroke independent toggles are in Controls. Double-click a vertex in Viewer for RGBA; right-click deletes a vertex. The movable + uses a 12 screen-pixel proximity threshold: cyan preview indicates a split on the curve. In NURBS mode the native refinement retains geometry and shifts neighboring controls. Distant insertion rebuilds topology. The yellow outline represents the actual evaluated curve, the gray lines the control polygon. Corner weight is locked in the UI in accordance with the native path editor. Clear Colored NURBS to revert to a plain stroke; enabling again creates default profiles (existing vertex RGBA remains stored). Tune appears for editable colored curves and exposes RGB/HSV, color domain, Width, Offset, and cross-stroke Opacity profiles. Drag handles; double-click plot or use + Point; right-click interior points to remove. All profiles are persisted through graph.set_op and presets. Native width range [0,2], offset [-1,1], opacity [0,1]. Offset amount is in pixels. Endpoints cannot change x or be removed.

The output socket stays one packet, and a mixed packet is white. No separate sockets for profiles. Spline-only family has its own green color if such a node is added later. Core and GUI compile/test still need local verification. AniCraft source is not changed.

## R81 — Opacity along the stroke and dynamic per-curve bindings

Colored NURBS has both transverse Opacity and independent Length
Opacity across the curve's normalized travel from first to last point.
The renderer multiplies the two opacity profiles with authored alpha;
RGB remains authored even when alpha evaluates to zero. Both profiles
are persisted in `ColorStroke`, and old projects load Length Opacity
as a constant 1 (CN.008). Bindings are grouped per existing PolyCurve
block, with numeric suffixes. Removing a block removes its current
GUI binding group without creating dummy placeholders.
