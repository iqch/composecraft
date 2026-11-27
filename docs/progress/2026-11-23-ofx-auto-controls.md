# 2026-11-23 — OFX auto-generated Viewer controls

Revision: `CC-OFX-AUTO-CONTROLS-R11`. Baseline: `CC-PAN-MOVE-SOURCE-CENTER-R10.3`.

Added an optional `controls_description` serialized field to `NodeOp::Ofx`. The GUI's Load Controls reads `ofx.describe`, loads parameter defaults as before, and produces a JSON object of parameter names with blank descriptions, retaining customized existing entries. Text values such as `point` and `toggle`, and array forms such as `["slider", [0, 1]]`, are parsed into shared `OnscreenControl` descriptors. The selected OFX node's onscreen controls edit its nested parameters through `graph.set_op`; type errors and invalid JSON can be displayed in Properties, but the raw description is still saved and simply yields no controls until corrected manually. The core now carries owned names and labels for dynamically discovered controls.

The render dependency signature omits `controls_description`. A graph operation changing only the description does not advance the render revision; parameter updates retain normal invalidation. Compatibility with pre-existing JSON projects is provided by serde default/empty serialization. Regression tests verify parser mappings, valid/invalid types, round-trip serialization including malformed descriptions, recovery after correction, and layout-only changes against a Viewer dependency key.

A native Rust build was not possible in the authoring container. Run `scripts\build\build.cmd core-check`, `core-test`, `check`, `test` and verify drag/click behavior of G'MIC controls in the Windows GUI. Inspect actual OFX parameter types, especially normalized coordinates and non-string dropdown values, before relying on all plugin families.
