# ComposeCraft CC-R133 — Data nodes UI

- Catalog exposes DataFilter, DataMerge and Point.
- DataFilter introspects the actual incoming packet once when selected, lists name and type of each channel with an enabled checkbox, and offers Refresh input channels.
- DataMerge supports a 2–32 input count and ascending input precedence.
- Point provides an editable list of named XY+RGBA records.
- The underlying data operations live in Craft Compositor R56, not in GUI code.
- Rust and Windows GUI validation remain pending. The application links the published Git dependency, not this local library source folder.
