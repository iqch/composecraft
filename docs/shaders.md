# Shader execution in ComposeCraft: GLSL, OpenFX and native WGSL

## GLSL and OpenFX plug-ins

Some external OpenFX plug-ins accept Shadertoy-style GLSL fragment programs with an
entry point such as `void mainImage(out vec4 fragColor, in vec2 fragCoord)`.
Common uniforms include `iResolution`, `iTime`, `iFrame` and `iChannel0` through
`iChannel3`. Scanning or describing such a plug-in does not establish support for its
OpenGL rendering requirements. The ComposeCraft OpenFX host must implement and validate
the required suites before claiming working shader execution.

A `.frag.glsl` shader source and its texture resources are not equivalent to a
parameter-only JSON preset. They require explicit source and resource contracts.

## Proposed native WGSL kernel

A native `WGSL` node should be an independent composition kernel with a verified, shared GPU-backed rendering service usable in both the standalone ComposeCraft GUI and the embedded AniCraft/PhotoCraft runtime. It must not rely on obtaining the GUI's `wgpu` device, since the composition engine is GUI-independent.

Proposed stages:

1. Define a serialized node operation with shader source or an asset path, declared image inputs, typed parameters and an explicit output color/alpha contract.
2. Build a shared `wgpu` device/queue service with shader compilation and pipeline caching. Failed compilation reports diagnostics without losing the original graph.
3. Render input raster tiles as GPU textures with explicit channel layout, color space, premultiplied alpha, crop metadata and image-coordinate convention. Respect ROI and frame-dependent uniforms.
4. Support a direct GPU-output path where possible, and staging/readback only when CPU or disk consumers require it.
5. Add editable source, reload, per-frame parameter animation, validation, and diagnostic UI through the same command registry as other nodes.
6. Add deterministic CPU-side API tests plus GPU integration tests in standalone ComposeCraft and embedded hosts; support meaningful fallback/error behavior when a GPU is unavailable.

GLSL and WGSL are separate languages; GLSL sources cannot simply be passed to WGSL compilation. A shader language switch requires an explicit compiler/transpiler and compatibility policy. **This revision does not add a WGSL rendering node**; it documents the boundary rather than exposing an unimplemented effect.
