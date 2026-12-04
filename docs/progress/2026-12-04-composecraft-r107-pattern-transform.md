# ComposeCraft R107 — pattern spatial transform

- Existing Pattern and Vector Field Inspector gains Rotate (degrees) and Offset X/Y after Zoom.
- Rotation remains numerically editable beyond its ±180 degree slider range; X/Y offsets accept negative coordinates.
- Uses existing Craft Compositor `PatternSettings`, no separate transform implementation in GUI.
- Order: Zoom → Rotate → Offset; independent of Displace amplitude and `Context.time`.
- Requires published Craft Patterns CP-R07 and Craft Compositor CORE-R21 before ComposeCraft build.
- Static inspection only; Cargo/Windows GUI not available in preparation environment.
