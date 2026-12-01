# CC-PAN-MOVE-SOURCE-CENTER-R10.3

Base: `CC-VIEWER-PAN-UI-R10.2`.

The Pan `move` crosshair previously appeared at the center of the Viewer output. When a source raster was smaller than the Writer canvas, it floated outside the visible source. Now the control resolves the Pan input extent via the retired automation crate and the same graph-size logic used in the compositor, caches that extent against its source dependency and frame, and anchors the marker at the transformed source center. The inverse mapping subtracts the same anchor on drag, preserving the meaning of `move=[0,0]` as no translation.

The Pan kernel, raster output resolution, stored `move` values and zoom compatibility curve were not changed. Test cases cover a 640×360 raster displayed through a 1920×1080 Writer and movement at non-unity zoom. Build and interactive behavior await Windows Cargo/GUI validation.
