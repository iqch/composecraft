# ComposeCraft R12.71 — source guard excludes captured logs

The build capture introduced in R12.70 writes to `scripts/build/logs`. The existing source guard enumerated every file below `scripts`, treating a live diagnostic log as a source input. During verification it called `File.SetLastWriteTimeUtc` on the log while `capture.ps1` kept that log open, triggering a Windows sharing violation.

`Get-SourceManifest` now skips everything under normalized relative `scripts/build/logs/` **before** hashing, source-change comparison, timestamp modification, and success-state recording. All other scripts, code, Cargo manifests, and assets remain in the source fingerprint. `capture.ps1` still retains failed logs and respects `COMPOSECRAFT_KEEP_BUILD_LOG`. No cleanup or executable removal is introduced.

Regression test (on Windows): `powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\build\tests\source-guard-log-exclusion.ps1`. It locks a log exclusively, verifies twice while modifying the log, and checks fingerprint stability.

Validation status: static checks only; PowerShell and Cargo were not executed in the artifact environment.
