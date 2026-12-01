# 2026-11-20: build diagnostics and live terminal output

## Operator feedback

The user confirmed that the GUI build now succeeds and that the first interactive window looks acceptable. The earlier egui fork compatibility errors are therefore no longer an active blocker.

## Changes in this patch

- `scripts/build/build.cmd` retains its complete mode dispatch and Windows/Python runtime setup but delegates its invocation to a diagnostic capture helper.
- `scripts/build/capture.ps1` launches the batch file in a child command interpreter, streams stdout and stderr to the terminal, and simultaneously writes a UTF-8 build log in the original caller directory.
- On failure, the diagnostic log remains available with invocation details and the exit code; on success it is removed unless the former build-log retention setting.
- Existing command modes and exit status semantics are preserved by design.

## Verification boundary

The patch was prepared and statically inspected on a non-Windows system without PowerShell, Cargo, or a Windows command interpreter. The user needs to exercise `build.cmd check` and a controlled failure case, and confirm that terminal output and diagnostic file creation work on their actual Windows environment.
