# ComposeCraft: optional Writer resolution override

- Added backward-compatible `NodeOp::Write.force_resolution`, default `true` when missing from JSON.
- Added GUI `Force resolution` checkbox; new GUI Writer nodes explicitly store the displayed 1920×1080 size. Saved size controls remain available when enabled, while disabling it selects the input `raster info` dimensions.
- Updated the retired automation crate canvas determination, `PacketExecutor` Writer output declarations and the PNG/JPEG file sink to use the same effective output dimensions.
- The output raster is still resampled with Writer's existing border and interpolation settings when forced resolution differs from the input.
- Added tests for old JSON defaults, switching modes, Viewer/output descriptions and on-disk PNG dimensions.
- The source patch has not been compiled or executed in this environment; `core-check`, `core-test`, `check` and a Windows GUI smoke test remain required.
