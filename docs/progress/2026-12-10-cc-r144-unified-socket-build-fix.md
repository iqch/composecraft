# Checkpoint — ComposeCraft CC-R144 / compile integration of unified sockets

Date: 2026-12-10 02:26:54 +0200 (Europe/Chisinau)
Baseline: CC-R143, which requires the GUI document port module introduced in CC-R142.
Input evidence: `composecraft-build-20261210_021405-release-3084.log`.
Delivery: `cc-R144-20261210_0226.zip` (root-relative full source files).

## Observed build failure

- `cargo` fails with E0432 because `apps/composecraft/src/gui.rs` imports `gui_document::PortSlot` while the local `gui_document.rs` has no such type.
- `cargo` fails with E0061 because `gui.rs` calls `NodePorts::relocate(selected, node.outputs.len(), side, t)` but the local method still takes only three arguments after `self` (`selected: Option<usize>, side, target_t`).
- The diagnostic tab change from CC-R143 is not itself implicated by these two reported errors.
- The warning at `gui.rs:3624` for `egui::Id::new` is unrelated and non-fatal; it is not changed by this patch.

## Correction

- Re-include the **complete** `apps/composecraft/src/gui_document.rs` from CC-R142. It declares `PortSlot::Input/Output`, supports `NodePorts.extra_outputs`, and defines the four-argument `relocate` matching CC-R143 `gui.rs` (not counting `&mut self`).
- Include the full `apps/composecraft/src/gui.rs` from CC-R143 (and `performance_diagnostics.rs`) to ship the matched interface and Diagnostics tab together. No behavior changes to either file.
- Set root `REVISION` to `CC-R144`.
- Retain serialization compatibility of node ports: original `inputs` and `output` plus `#[serde(default)] extra_outputs`.

## Affected files

- `REVISION`
- `apps/composecraft/src/gui.rs` (same bytes as CC-R143)
- `apps/composecraft/src/gui_document.rs` (same bytes as CC-R142)
- `apps/composecraft/src/performance_diagnostics.rs` (same bytes as CC-R143)
- `docs/progress/2026-12-10-cc-r144-unified-socket-build-fix.md`

## Verification and limitations

- Matched method declaration and call, type export/import, and file contents exactly against the CC-R142/CC-R143 delivered source ZIPs.
- ZIP integrity, paths, CRC, and revision label validated.
- Rust compiler is not available in this environment: **no successful build or test execution claimed**.
- Test/build on Windows with the standard command; new errors, if any, need the subsequent build log. Craft Compositor CORE and dependency lockfile need no changes for this packaging fix.
