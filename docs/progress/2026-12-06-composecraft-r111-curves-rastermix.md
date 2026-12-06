# ComposeCraft R111 — FX native curves, CurveSelect, RasterMix

- Read `curves.json` beside the AniCraft FX raster, validate CurveFile bundles and retain them with the frame-scoped float raster.
- Display names of received native curves in ExternalSource Properties; All / None / per-name checkboxes persist an `excluded` list in graph JSON.
- Provide CurveSelect, taking one typed native-curves input and emitting a filtered native-curves channel. Its checkbox list reflects exclusions in upstream ExternalSource / CurveSelect nodes.
- Use the embedded runtime with the original ExternalSource and native-curves packet for float-raster preview, instead of replacing it with Read. The PNG-only fallback remains raster-only.
- Add RasterMix in the Image node menu and graph command templates; three sockets A, B, Mask and Mix slider plus mask controls. The renderer and serialized NodeOp live in craft-compositor CORE R29.
- Allow raster_mix through the MCP pure-operation whitelist, and inherit output dimensions from A (else B) in the automation IO path.

Build after CORE R29 is published and update Cargo.lock, then test layer FX edits and replay after reopening. This source patch has not been compiled in the current environment.
