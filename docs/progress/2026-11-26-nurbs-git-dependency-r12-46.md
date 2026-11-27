# R12.46 — Independent craft-nurbs repository

- Replaced the workspace path dependency with `craft-nurbs = { git = "https://github.com/iqch/craft-nurbs" }`.
- `composition-core` retains `craft-nurbs.workspace = true`; its manifest is unchanged.
- No runtime, GUI or geometry implementation changes. No explicit branch or commit is assumed.
- Cargo.lock is not modified without actual dependency resolution. The repository manifest, package name, license, dependencies and commit require verification when Cargo can access the repository.
- Static TOML checks passed; network access and Cargo compilation are unavailable in this environment.
