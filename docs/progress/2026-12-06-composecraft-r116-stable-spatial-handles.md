# ComposeCraft R116 — stable spatial handles

- `4Points`, `Symmetry` and `Line` point controls now use deterministic egui IDs, rather than IDs allocated uniquely during every UI pass. A drag stays attached to its actual point across frames.
- `Point name` remains optional. The on-screen controls always depict authored manual/fallback coordinates. A matching named Point arriving in a raster Packet overrides that position for rendering only; an absent or empty name uses the visible manual value.
- Property help distinguishes normalized coordinates (`4Points`, `Symmetry`) from image pixels (`Line`), and reminds that Point channels carry image pixel coordinates.
- Existing graph serialization is unchanged. A test verifies stable, distinct point IDs.

Static source checks only; requires Craft Compositor R36 and a consumer rebuild.
