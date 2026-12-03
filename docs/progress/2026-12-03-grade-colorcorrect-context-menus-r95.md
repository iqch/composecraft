# ComposeCraft R95 — Grade/ColorCorrect controls and unified graph context menus

Date: 2026-12-03, Europe/Chisinau. Base: `cc.R94.zip`. Product: ComposeCraft GUI only.

## Scope

`apps/composecraft/src/gui.rs`:

- Grade exposes a shared slider for every RGB row, preserving the three channel
offsets under an additive change. R/G/B values are independently draggable or
editable with precise values and visibly labeled by channel.
- ColorCorrect exposes sliders for Saturation, Contrast, Gamma, Gain and Offset
beside the original exact numeric fields. Slider ranges expand to retain
negative values and HDR values; the positive-only constraints for Contrast and
Gamma remain enforced on edited values.
- Both menu entry points use the same builder and a single source of built-in
node types, grouped in Image / Draw / Merge / Color / Other, alongside OpenFX,
clipboard and selection actions, framing, and Curve JSON. Context-specific
commands are disabled without a usable target, rather than removed.
- Creating a node on a selected target preserves the original attach/replace
semantics. Creation from empty space uses the invocation position. The menu's
Create Node search retains the same target context; keyboard Tab search does not.
- All graph edits continue through the existing ComposeCraft Controller command
registry. No Craft Compositor kernels or graph/document schema were changed.

`docs/editor-contract.md` and `docs/project-status.md` document behavior.

## Static verification

- Compared the complete changed GUI file with source archive R94.
- Reviewed the two prior menu implementations and their shared catalog.
- Reviewed Grade/ColorCorrect parameter validation and command dispatch.
- Checked balanced Rust grouping tokens and added regression tests for RGB
additive shifts, positive Gamma behavior, HDR slider ranges and catalog keys.
- Did not compile or run a GUI or Windows integration test: Rust/Cargo toolchain
is unavailable in the authoring environment. Treat behavior as unverified until
built and exercised by the operator.

## Operator validation

1. Build using the existing ComposeCraft build workflow; resolve Craft
Compositor dependencies from published `main` using the existing policy.
2. Test Grade's R/G/B drags and shared sliders for independent colors, HDR,
negative levels and positive Gamma. Verify the exact values survive save/reopen
and undo/redo. Test ColorCorrect's fields/sliders and Gamma/Contrast positivity.
3. Right-click a node and empty canvas. Compare category hierarchy and order.
Verify Copy, Paste, Delete, Duplicate and framing with no selection, single
selection and multi-selection. Confirm Curve JSON remains available on PolyCurve.
4. Create a node from both menus and search; test Ctrl-replace on a node,
unconnected creation on empty canvas, and OpenFX entries when available.

## Deliberate non-changes

Core implementations of Grade/ColorCorrect, new color-space/Curves/LUT/noise
nodes, and the separate `--control PORT` CLI argument are outside this GUI-only
patch. The existing CLI expects `--control --control-port PORT` or
`--control-port PORT` and does not accept a positional numeric argument after
`--control` in R94.
