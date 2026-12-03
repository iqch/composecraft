# ComposeCraft R96 — Grade / ColorCorrect mask UI and control CLI

Date: 2026-12-03. Baseline: user-provided ComposeCraft R94 with R95 applied.

## GUI work

- The existing Grade and ColorCorrect inspectors retain the R95 numeric drag editing and sliders.
- Grade now exposes mask channel and invert for its second `Mask` input.
- ColorCorrect now exposes Pivot, Temperature, Tint, zonal RGB gains and saturation, and the same mask controls.
- `Mask` is the second input socket on both nodes; its channel selector is Luma/Red/Green/Blue/Alpha, plus Invert.
- Existing graph layouts with one socket are expanded in-memory when the new two-input nodes are loaded.
- R95's unified Node Graph right-click creation menu is retained unchanged.

## Local control work

- `--control 7985` is accepted as an alias of `--control --control-port 7985`; equal-sign forms are also supported.
- Invalid GUI flags are shown in a Windows message box, in addition to stderr.
- The failed TCP listener keeps the editor open and records the error in Diagnostics and a dismissible window.
- The API menu allows editing the port when the listener is stopped and retrying without restarting.
- Added CLI parser and occupied-listener unit tests.

## Source / build policy

Use Craft Compositor CORE-R15 from published GitHub main before building this revision. No local path dependency is added. Rust / Cargo and Windows GUI execution were not available for this static patch authoring session; no claim of successful compilation is made.
