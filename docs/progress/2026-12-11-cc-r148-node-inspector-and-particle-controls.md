# CC-R148 — Editor ergonomics and Particle Render controls

- Inspector's `Bindings` is collapsed by default for each node. Opening it remains a per-node UI choice.
- Pinned node inspector blocks retain precedence when selection changes; selected non-pinned blocks appear after pinned blocks rather than moving to the top.
- Particle Emit direction and spread display degrees, converting to/from radian-backed values only on edits. Other exposed rotation controls already use degrees.
- Particle Render reuses existing `Size scale` to set Velocity stroke width and `Velocity stroke scale` to set its length. Only `Stroke falloff` remains visible for streak shape (0–1), and legacy `streak_center` remains in JSON for compatibility.
- PolyCurve alone omits `Use input Crop`; other generator nodes retain it. The shared raster kernel ignores the legacy field for PolyCurve.
- Escape dismisses pending socket drags and rewires, leaving existing graph connections unchanged. Pressing the Timeline frame-number widget during playback stops playback without adding buttons.
- Requires CORE-R76 from craft-compositor. All changes are supplied as complete root-relative files. Cargo and Windows GUI verification have not been executed in this patch-authoring environment.
