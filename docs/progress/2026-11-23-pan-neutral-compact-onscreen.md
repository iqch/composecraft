# 2026-11-23 — Pan unity zoom and compact onscreen controls

Revision: `CC-VIEWER-PAN-UI-R10.2`; installs over `CC-VIEW-DEPS-ENTER-READER-CACHE-R10.1` together with Viewer last-frame retention.

New Pan nodes start at `zoom = 1`, which has unit scale. The existing [-10, 10] zoom-stop range remains, but the image sampling exponent is now `zoom - zoom_neutral`. New nodes serialize `zoom_neutral: 1`. Previously authored project Pan nodes do not contain the field; serde defaults it to zero, preserving their earlier `2^zoom` rendering and their existing parameter values. The internal neutral-mode field is not shown as a user-facing parameter. The same delta is used for output pixel mapping and the upstream ROI bounds.

The Viewer no longer draws a background rectangle or border around its onscreen slider. A 2-pixel horizontal track, thin vertical handle, label left and number right occupy one 28-pixel row. Shift+drag repositions the entire slider as before. The Pan point gizmos display labels on the left of their crosses and coordinates on the right. Selection rules, parameter updates, undo routing, on-screen drag conflict prevention and saved slider positions are unchanged.

Regression assertions cover new and legacy zoom defaults, inverse coordinate mapping, Pan output dimensions and raster movement. Windows `core-check`, `core-test`, `check` and a live GUI smoke test are required; Rust compilation was not available in the authoring container.
