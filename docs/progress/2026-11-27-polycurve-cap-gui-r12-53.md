## R12.53 — restore PolyCurve Cap GUI after external core update

The operator's R12.52 build successfully updated all 16 engine packages from `eed6c6c9` to `5a1b6a03`, then failed with E0027 at `apps/composecraft/src/gui.rs:2265`. The reported destructuring exactly matches R12.49, without the `cap` field. R12.53 reissues the complete R12.51 GUI source, including the independent Join and Cap dropdowns and their existing graph parameter update path. All other PolyCurve patterns either bind `cap` or use `..`. No engine, dependency, lockfile, or build script changes are necessary. The R12.52 automatic Git update remains in force. Local installation state is not available; Rust compilation and GUI validation remain pending.

