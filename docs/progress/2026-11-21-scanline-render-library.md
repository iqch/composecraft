# 2026-11-21 — standalone progressive render library

User decision: make scanline/ROI processing an architectural capability of ComposeCraft, not a PhotoCraft-only streaming shortcut. The renderer must be independently callable without launching a ComposeCraft GUI, and become the shared implementation for both applications.

Delivered as the first building block: the retired rendering crate Cargo library with `RegionSource`, a 16-row streaming evaluator, parallel independent work batches, revision cancellation, bounded events, a headless example and regression tests. The `compositor-core` graph and existing app APIs remain unchanged. This is intentionally a separate crate in the existing Cargo workspace, not a separate Git project yet.

This patch does **not** switch ComposeCraft GUI/Write or PhotoCraft FX to the new API. A full PhotoCraft integration remains in progress; no unverified partial PhotoCraft sources are released with this patch. OpenFX effects are rejected by the stripe evaluator pending the host's RoI/render-window adapter. Spatial and temporal effects require graph-level expansion of input regions and must not be silently treated as pixel-local.

Environment limitation: Rust/Cargo are absent from the authoring container; code and package layout require local Windows compilation and test feedback.
