# ComposeCraft R115 — Line profile control and caps

## Properties
- Replaced numeric `Width Opacity` point list with the existing PolyCurve `spline_widget`.
- Drag handles to edit, double-click graph or use `+ Point` to add, right-click inner handles to remove.
- Endpoint positions remain fixed at x=0 / x=1; opacity of endpoints remains editable.
- Added `Cap` dropdown with `Butt`, `Round`, `Square`, matching PolyCurve.
- All edits go through the existing `graph.set_op` path, preserving project serialization.

## Dependencies
- Requires Craft Compositor R35 with `NodeOp::Line.cap` added; publish/update the Git dependency and `Cargo.lock` before building ComposeCraft.
- Static source review only, no Rust compilation performed here.
