# Embedded ComposeCraft Writer input — R12.23

## Evidence

AniCraft Stage with a visible shape renders normally when the ComposeCraft FX is disabled. When enabled, the runtime returned success with all sampled RGB components zero and alpha nonzero, including a simple pass-through graph. In `composition-engine::PacketExecutor`, the ordinary output of a Write node is a progressive preview cache that returns opaque black until its writer-specific execution path populates that cache. `render_prepared_pull` targets `PreparedGraph.render.output`, which is `AC_RESULT`, so the embedded runtime was reading that preview rather than computing its connected upstream image.

## Change

`composecraft-runtime::render` keeps validating the stored script, requiring one Reader named `AC_LAYER`, one Writer named `AC_RESULT`, and a graph output bound to `AC_RESULT`. At runtime only, it resolves input 0 of that Writer and the output socket connected to that input; `PacketExecutor::rgba_region_frame` evaluates this source over each configured stripe. The saved graph and output settings remain unchanged. Neither the Editor IPC protocol nor the JSON file owned by the FX is rewritten. The normal Writer behavior in standalone ComposeCraft remains unchanged. OpenFX kernels still execute inside the same embedded engine.

## Regression checks

- `reader_writer_round_trip_float_pixels`: direct Reader → Writer must preserve non-black and HDR RGBA values.
- `memory_output_evaluates_connected_effect_before_writer_preview`: Reader → Invert → Writer must return inverted pixels, including partially transparent premultiplied data.
- `memory_output_evaluates_all_stripes`: one-row stripe requests must reconstruct a complete image without black gaps.
- `transparent_pixels_remain_transparent_outside_layer_content`: the Invert effect preserves alpha=0 around a partially opaque shape, so the FX does not paint the otherwise transparent layer surface or surrounding Stage. This verifies the boundary contract without clipping intentional effects such as blur and shadows.

The first test already existed in R12.22 but the Rust test suite was not run in the source-preparation environment. Tests are not asserted to have passed until executed by the Windows build.

## Verification on Windows

Apply over R12.22, run `scripts\build\build.cmd check`, `cargo test -p composecraft-runtime`, then build ComposeCraft before AniCraft. In AniCraft create an image/shape layer and a default `AC_LAYER → AC_RESULT` FX, enable it, and verify the sampled RGB remains nonzero, the image stays visible, and transparent regions outside layer content are not covered by opaque black. Insert an Invert node and verify expected color inversion. Disable/re-enable FX and verify it survives the editor's close/reopen and project reload. Leave the standalone editor rasterless; its Viewer will not show AniCraft's layer pixels because the architecture intentionally transfers only scripts.
