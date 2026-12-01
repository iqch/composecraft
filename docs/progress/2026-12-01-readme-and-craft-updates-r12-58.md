# R12.58 — Product README and floating Git dependencies for owned Craft libraries

## Scope

- Replaced the chronological root README with a public-facing ComposeCraft landing page modeled on the *structure* of the Storytold creative-product READMEs: icon/title, short pitch, concise feature matrix, image-ready gallery, quick start, architecture, status, documentation and credits.
- The actual project icon is used; no unverified screenshots, release downloads, platform claims or fake feature imagery were created.
- Archived the complete previous README at `docs/history/README-through-R12.57.md` without rewriting its historic claims. Links to other historical project notes remain available in `docs/progress/`.
- Reviewed all active workspace manifests: ComposeCraft's eight direct `craft-compositor` workspace dependencies already use Git `branch = "main"` without `version`, `tag` or `rev`. The transitive `craft-nurbs` dependency also uses Git `branch = "main"` in the supplied lockfile. No manifest edits were needed.
- Updated `scripts/build/build.cmd` so its normal source-refresh step targets `composition-core` and `craft-nurbs` in the same conservative `cargo update` invocation. Prior behavior only targeted `composition-core` and could leave the NURBS commit on an old resolved revision.

## Dependency policy

The `Cargo.lock` commits are **resolution records**, not version constraints in `Cargo.toml`. Do not delete `Cargo.lock` or run an unrestricted `cargo update` to accomplish this task. On every regular wrapper build/check/test/run with updates enabled, Cargo is asked to refresh the two independently owned Git repos. Other dependencies remain conservative unless resolution requires changes. `COMPOSECRAFT_UPDATE_CORE=0` disables both Git refreshes without disabling Cargo's ordinary missing-dependency fetches. The separately maintained `storytold/egui` and `storytold/winit` fork rev pins were deliberately retained, as was the transitive `storytold/craft-libs` source policy.

The attached archive retains the original `Cargo.lock` snapshot. The new resolved Git commits can only be verified after running Cargo in the operator environment; no arbitrary new SHA values were fabricated.

## Validation

- Static source audit, exact file-path checks and archive verification only.
- Confirmed both target package names exist in the supplied lockfile: `composition-core` and `craft-nurbs`.
- Confirmed `.cmd` has the same call structure and preserved Windows CRLF line endings.
- Rust/Cargo and Windows GUI tests were not available for this patch. Validate with `scripts\build\build.cmd check`, then `scripts\build\build.cmd test` and a GUI smoke test. Inspect Cargo's resolution and any errors or warnings before using a release build.
- No commit, push, repository mutation or source cleanup was performed.
