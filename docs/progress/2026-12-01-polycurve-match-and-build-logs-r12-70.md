# ComposeCraft R12.70 — PolyCurve match / build log directory

- `apps/composecraft/src/gui.rs`: handle future additions to `NodeOp::PolyCurve` by retaining the named field bindings and using `..` for additional fields. Fixes E0027 in release build after Craft Compositor CORE-R26.
- `scripts/build/capture.ps1`: put diagnostic logs in `scripts/build/logs/` resolved relative to `capture.ps1`, never the directory the operator launched `build.cmd` from. Create the destination before opening the log. Preserve the existing stderr/stdout streaming, exit code propagation and retention policy (failure always retained; success kept when `COMPOSECRAFT_KEEP_BUILD_LOG=1`).
- Update README and development notes for the new path.
- No changes to Cargo dependencies, Craft Compositor or release behavior.

Validation: source inspection and structural checks only; cargo check/build and Windows PowerShell execution were not available in this environment.
