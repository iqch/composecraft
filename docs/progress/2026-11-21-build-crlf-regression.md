# Build script line-ending regression (2026-11-21)

The 2026-11-21 19:40 ComposeCraft patch accidentally changed `scripts/build/build.cmd` from CRLF to LF line endings. The user build log from 19:53:04 shows `The system cannot find the batch label specified - VERIFY_SOURCES` before Cargo starts. The `:VERIFY_SOURCES` label remains present in the batch file; only its line endings changed relative to the previously working script in the 01:11 patch.

This patch restores CRLF throughout `build.cmd` without changing any build command, profile, feature, or helper invocation. `scripts/build/.gitattributes` asks Git to keep future `.cmd` files checked out with Windows line endings. Do not normalize `.cmd` scripts to LF in subsequent patch generation.

Validation here is static: CRLF count, complete file comparison with the previous patch after line-ending normalization, label presence, archive integrity. Running `cmd.exe` on Windows remains the operator's verification step.
