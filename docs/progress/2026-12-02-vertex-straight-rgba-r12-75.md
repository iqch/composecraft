# ComposeCraft R12.75 — Preserve vertex RGB when alpha reaches zero

## Regression

The PolyCurve and Ramp vertex editor used `egui::Ui::color_edit_button_rgba_unmultiplied` in the on-screen popup. When the UI converts a fully transparent color for presentation, RGB information can be lost if the edited value is reconstructed from a premultiplied representation. This changes the meaning of color interpolation: an authored transparent tinted vertex must not silently become transparent black.

## Change

- Author vertex color as four independent straight-linear components `[R, G, B, A]`.
- The color picker displays **opaque RGB**; A is edited only with the independent alpha slider or field.
- The on-screen popup and PolyCurve Properties use the same split color editor.
- A small on-screen control marker shows the authored RGB regardless of alpha; it is a control indicator, not a rendered pixel.
- No changes to the renderer or to the serialized PolyCurve/CurveFile formats.

## Tests

Three Rust regression tests check: alpha transitions do not mutate RGB; RGB editing at zero alpha does not change A; a transparent tinted vertex survives PolyData JSON and conversion to the native Craft NURBS control color.

## Validation

Static review of the full `apps/composecraft/src/gui.rs` source against R12.70. Requires local `cargo check --workspace --all-targets` and `cargo test -p composecraft --lib` plus an interactive check of the Vertex RGBA popup. Windows Cargo/GUI were not run when the patch was prepared.

Previously overwritten RGB values cannot be inferred from the stored `[0,0,0,0]`; the fix prevents future data loss but cannot restore information already lost.
