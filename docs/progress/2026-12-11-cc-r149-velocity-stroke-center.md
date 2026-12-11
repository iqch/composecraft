# CC-R149 — velocity stroke center control

- Restore `Stroke center position` slider (0–1) in Particle Render velocity-strokes mode; this edits the existing `NodeOp::ParticleRender.streak_center`, not a new parameter.
- 0 positions the particle at the tail, 0.5 in the middle, and 1 at the head; falloff is centered on that particle point and decays to the two ends. `Stroke falloff=1` is constant.
- Preserve all CC-R148 inspector and timeline changes; no new bind keys or serialization format. Requires Craft Compositor CORE-R77 for visual geometry/falloff.
- Cargo/Windows testing remains pending.
