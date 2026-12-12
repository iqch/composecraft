# CC-R153 — deferred rendering, Solid and Blur

Requires Craft Compositor CORE-R80. Exposes existing Solid in Draw, adds Blur in Img (radius 0–32 image pixels, default 2), adds Node Info usage text and MCP operation registration. Existing 4Points controls are retained while the core operation now emits a projective raster matrix. Preview rendering uses the core image consumer path. The viewer's existing texture degradation behavior is unchanged. No Cargo or Windows verification performed.
