# CC-R132 — Diagnostics image Viewer and Particle Render source controls

Diagnostics taps remain editor-only and independently probe the selected output. Double-clicking a Diagnostics tap or selecting **Show in Viewer** in its inspector opens a persistent image preview through a temporary Viewer graph, without adding the Diagnostics node to the published render graph. The preview rebinds when the controller graph revision changes. The logging probe remains available and independent.

Particle Render now exposes **Apply to input** and **Fallback size** alongside its existing rendering and blending options. Apply to input preserves previous compositing when enabled. Disable it to draw particles independently on transparency. Fallback dimensions are provided by CORE-R52.

This GUI delta requires publication/availability of CORE-R52 before updating the Git dependency and Cargo.lock. Rust compilation and Windows visual verification were unavailable in the authoring environment. The temporary Viewer currently previews only output port 0 and requires a raster-capable output.
