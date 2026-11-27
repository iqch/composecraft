# CC-READER-FIT-R05 — Read node thumbnail fit

Date: 2026-11-22
Base: CC-OFX-PULL-R04.2

## Problem

The Read node preview always downsampled the source raster to 112×56 pixels, then stretched that texture into a 148×75 rectangle. This ignored the source aspect ratio and distorted square and portrait images.

## Change

The thumbnail renderer now fits the full source raster inside a 148×75-pixel texture, retaining the source aspect ratio. Pixels outside the fitted image use the existing checkerboard; alpha within the image remains checker-composited. The thumbnail continues to use the first Read frame and the existing cache/invalidation policy.

This is a GUI-only change. It does not change source raster dimensions, frame evaluation, node parameters, serialized projects, the Viewer, Writer or OFX.

## Validation

Three Rust unit tests verify fit geometry for square, landscape, portrait, exact-fit and zero-size cases. Static checks of source changes, ZIP contents and geometry calculations were performed. Rust compilation and actual GUI rendering need validation on Windows with `scripts\build\build.cmd check` and `scripts\build\build.cmd test`.
