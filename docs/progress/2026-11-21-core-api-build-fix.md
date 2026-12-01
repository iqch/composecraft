# 2026-11-21 — Restore compositor-core API compatibility

## Operator feedback

The Windows release build log the original Windows release diagnostic log reports three compilation errors in the retired automation crate:

- `E0432`: unresolved import `BoundaryMode` in the retired core crate.
- `E0599`: missing `NodeOp::Write` variant.
- `E0599`: missing `NodeOp::Read` variant.

The automation layer was compiled against a version of the public node API that did not include the file I/O variants introduced in the 0.3 patch. The exact local file state that caused the mismatch has not been verified, so do not label a specific extraction or Cargo cache behavior as confirmed.

## Fix

- Reissue the complete `crates/compositor-core/src/lib.rs` that defines `BoundaryMode`, `Read`, `Write`, and the updated compositor nodes.
- Set `compositor-core` to the same `workspace.package.version` as the rest of ComposeCraft Rust instead of retaining the earlier explicit `0.2.0` version.
- Include the complete the retired core crate compatibility façade, with a compile-time test exercising the re-exported Read/Write API.

The patch contains no GUI changes, no remote capability changes, and no new dependencies.

## Verification required on Windows

1. Extract the root-relative patch over the reference editor Rust project, allowing existing files to be overwritten.
2. Confirm `crates/compositor-core/src/lib.rs` includes `pub enum BoundaryMode` and `NodeOp::Read`/`NodeOp::Write`.
3. Run `scripts\build\build.cmd check`.
4. Run `scripts\build\build.cmd test` and `scripts\build\build.cmd` if the check succeeds.
5. If the build still fails, provide the latest historical build logs and the current content of `crates/compositor-core/src/lib.rs` for diagnosis.

No Rust/Cargo compilation was performed in the agent environment for this patch.
