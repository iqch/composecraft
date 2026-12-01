# CC-OFX-PULL-R04.2 — compiler warning cleanup

Date: 2026-11-22
Base: CC-OFX-PULL-R04.1

## Reported warnings

The operator's Windows build progressed and produced six compiler warnings: unused `HashMap` and `Arc` imports in `composition-core`, unused `Arc` import in `composition-node-merge`, unused Rust FFI declaration the earlier OFX host render function in `composecraft-ofx`, and two unnecessary `mut` bindings in `composition-node-basic`.

## Changes

- Remove only the unused imports from the two crates.
- Remove only the unused Rust `extern` declaration for the old full-frame OFX entry point. Leave the corresponding native C implementation/export intact for ABI compatibility.
- Remove the two unnecessary outer `mut` bindings, retaining the inner mutable packets where they are populated.
- Update GUI diagnostics revision marker to `CC-OFX-PULL-R04.2`.

No render evaluation, public Rust APIs, project serialization, OFX host implementation, Cargo manifest or lockfile is changed.

## Validation

Source text and patch contents were statically checked against the R04.1 baseline. Actual Windows `cargo check`, `cargo test` and GUI runtime checks remain for the operator to perform.
