# CC-R130 — Particle Render and emitter color contract

- Added an inspector Blend control for the new `ParticleRender.operation` field.
- Added optional background raster input to the shared graph node; migration of old one-input nodes happens in the shared core.
- Clarified curve/raster color inheritance at birth and mutable particle state for future simulation nodes.
- Application depends on current `craft-compositor/main`; update Cargo.lock after publishing CORE-R49.
- Source edits only. Cargo GUI validation unavailable in this environment.
