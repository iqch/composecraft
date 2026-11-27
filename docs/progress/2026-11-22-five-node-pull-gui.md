# ComposeCraft five-node pull GUI patch

The five-node starting set is Reader, Invert, Exposure, Writer and Viewer. Invert and Exposure are independently compiled kernels registered by `NodeRegistry` and routed through the same engine as file-backed Reader and Writer. They preserve premultiplied alpha and request only the specified ROI. The GUI uses the packet executor only for valid PNG/JPEG chains, preserving the existing renderer for other graph types.

The Reader reports native source resolution. Writer defines its output dimensions, defaults to 16 ROI rows per stripe and writes only in the DiskExport context. Viewer is a sink with no outputs; it subscribes to Writer's output and draws its black/partially completed preview progressively. Channel `dirty` carries a wall-clock timestamp and revision.

Runtime limitations: Writer's output dimensions do not imply image scaling; Reader requests beyond source dimensions are transparent. PNG/JPEG encoding currently finishes once all stripes have been accepted, not as an incremental on-disk JPEG file. OFX and all other effects remain in the prior evaluator.

Windows verification order: `scripts\build\build.cmd core-check`, `scripts\build\build.cmd core-test`, then `scripts\build\build.cmd check`. No cleaning or release build is needed to validate source changes. Source verification only was available during packaging; Rust compilation and GUI execution require the operator's Windows toolchain.
