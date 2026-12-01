# ComposeCraft R12.76 — restore multi-curve GUI after R12.69 regression

2026-12-02 (Europe/Chisinau)

## Root cause

R12.66 added PolyCurve layer editing (`extra_curves`, `active_polycurve`).
R12.67 added the in-viewer curve picker and Shift-drag floating panel.
R12.69 replaced `apps/composecraft/src/gui.rs` with a version older than R12.62–R12.67 while integrating Python menu/Qt support. It removed not only the curve picker, but also graph multi-selection, Auto Key/tweaks, and viewer Space-hold controls.
R12.70 and R12.75 inherited the obsolete GUI baseline. This is a ComposeCraft UI regression; the Craft Compositor multiple-curve data model was not removed.

## Repair

- Reconstruct `gui.rs` using R12.67 as the baseline. Do not replace the Rust core.
- Preserve the full R12.66 PolyCurve editor: add/remove/reorder, blend modes, JSON import/export/reset, Debris data, active onscreen curve.
- Preserve R12.67 floating list with Shift+drag and independent per-node position.
- Preserve previous grouped selection, clipboard, Auto Key/temporary tweaks, and Space-hold playback.
- Port the R12.69 Python menu integration (`python_menu.rs`) and Qt UI-event draining/shutdown, keeping R12.67's Qt pump.
- Port the R12.75 straight-RGBA vertex color editor, including zero-alpha RGB preservation; popup now also identifies the current curve layer.
- Include tests covering multiple layer serialization and hidden RGB preservation.

## Apply

Unzip this delta over the source tree with R12.75 already applied. The delta includes a complete `apps/composecraft/src/gui.rs` and this document. Other R12.69–R12.75 files remain in place. Do not reapply R12.69, R12.70 or R12.75 over the new file afterward.

Recommended nonpublishing check:

```
scripts\build\build.cmd check
```

Then inspect a PolyCurve with at least two curves in Properties and Viewer, switch active curves, edit vertices, Shift-drag the list and test A=0 RGB persistence. Check Python menus and Qt callbacks. The normal release build may perform Git commit/push under the current build wrapper; `check` does not.

## Verification boundary

Static source comparisons and ZIP integrity completed. No Cargo compiler, Windows GUI or runtime test was available in the authoring environment. Treat as a candidate until the local check/build and on-screen interaction pass.
