# 2026-11-21 — Cargo source verification and release rebuilds

## Trigger

After installing the 00:53 Viewer/Node Graph patch, the operator reported that the build script completed almost instantly and the new GUI was not appearing. The current reference editor build log for that exact run has not been provided, so a stale Cargo cache or a wrong source checkout remains a diagnosis to confirm, not a verified root cause.

## Historical precedent

A similar AniCraft issue was traced to a release build retaining outdated local `.rlib` and `.rmeta` artifacts even after cleaning only the application executable; `cargo check` had used the distinct `dev` profile. The working repair cleaned all local crates in `release`, leaving downloaded dependencies alone. In another Rust project, two different working copies had built into similarly named executables, obscuring which source tree was active.

## Patch scope

- `scripts/build/build.cmd` now explicitly binds Cargo to its own workspace's `Cargo.toml` and exposes the resolved Cargo target directory.
- `scripts/build/source-guard.ps1` computes SHA-256 fingerprints of workspace source files instead of trusting ZIP extraction timestamps. Only after success is a profile- and feature-specific fingerprint recorded.
- Changed contents or no verified baseline trigger a selective clean of `earlier editor application`, the retired core crate, the retired automation crate, `compositor-core` in the relevant profile. Unchanged sources use Cargo's incremental cache as usual.
- `scripts/build/build.cmd rebuild` forces the same selective release clean. No full `cargo clean` is done unless explicitly requested via the existing `clean` mode.
- The script prints Git branch/commit when the workspace is a Git repository, source digest, output path and executable properties. Existing terminal streaming and UTF-8 failure logs are preserved.

## Validation and acceptance

Static checks confirm all existing mode labels, command logging flow and root-relative patch paths are present. Windows CMD, PowerShell and Cargo execution are not available in the patch-generation environment; the operator must run `scripts\build\build.cmd rebuild` and verify that the logged workspace, fingerprint and rebuilt `target\release\earlier editor application.exe` point to the intended checkout. A changed `gui.rs` should trigger `[legacy reference source] Changed: apps/earlier editor application/src/gui.rs` on subsequent updates.
