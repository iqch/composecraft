# ComposeCraft R12.42

## R12.42 — Pan Move in AniCraft remoting

Pan's Move marker requires the full upstream raster dimensions, not the displayed Crop extent or the project defaults. In AniCraft remoting the saved AC_LAYER reader is a placeholder without a usable file path. The GUI now resolves Pan/Crop input dimensions through the same transient graph used by the remote Viewer, with AC_LAYER bound to the transferred PNG. The shared Controller exposes a read-only transient raster-dimensions query; no saved graph or parameters are changed by the query. The input extent cache is invalidated on every accepted raster transfer, including refresh by Q. The existing marker anchor and drag transform remain unchanged. The independent branches retain their own sizes. Added a regression test with a PNG, an empty AC_LAYER Reader, an intermediate Invert, and an independent Background. Windows Rust compilation and interactive validation are pending.

Validation commands: `cargo test -p composecraft remote_pan_resolves_input_extent_from_transferred_raster`, `scripts\build\build.cmd check`, and normal Windows build.
