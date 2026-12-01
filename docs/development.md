# Development and local build

## Supported baseline

The operator builds on Windows using a Rust toolchain and Python 3.14. `scripts/build/build.cmd` resolves the workspace root from its own location, so it can be invoked from any working directory. The operator reports that the repaired GUI build compiles and opens successfully on Windows. This does not imply that all GUI interactions or automated tests have been exercised.

Default build settings:

| Setting | Default | Purpose |
|---|---|---|
| `CARGO_BUILD_JOBS` | `8` | Limit parallel Cargo jobs |
| `COMPOSECRAFT_ENABLE_PYTHON` | `1` | Default PyO3/CPython feature flag |
| `COMPOSECRAFT_PYTHON_HOME` | `C:\Python\3.14.6` | Python installation directory |
| `PYO3_PYTHON` | Set by build script | Python executable for PyO3 binding |
| `COMPOSECRAFT_KEEP_BUILD_LOG` | `0` | Set to `1` to retain logs even after successful commands |

Required native Windows pieces include Cargo/rustc, the MSVC toolchain and C++ build tools; first build can download pinned Git dependencies.

## Commands

```cmd
scripts\build\build.cmd
scripts\build\build.cmd release
scripts\build\build.cmd debug
scripts\build\build.cmd check
scripts\build\build.cmd test
scripts\build\build.cmd headless
scripts\build\build.cmd run
scripts\build\build.cmd demo
scripts\build\build.cmd agent
scripts\build\build.cmd python scripts\python\example.py
scripts\build\build.cmd clean
```

`release` builds the workspace; `debug` builds without optimizations; `check` checks all targets; `test` runs workspace tests; `headless` builds without default GUI and Python features; `run` launches the GUI, `demo` prints a sample graph and pixel, `agent` starts the JSON-lines stdin/stdout control loop, and `python` runs the given Python script.

When Python is enabled, the script copies `python314.dll` and a generated `python314._pth` to `target\release` or `target\debug` and copies the project startup scripts into `target\<profile>\scripts\python`. This is a development runtime arrangement, not a finished redistributable installer.

## Commands for direct debugging

```cmd
cargo check --workspace --all-targets
cargo test --workspace
cargo build -p composecraft
cargo run -p composecraft --bin composecraft-cli -- demo
cargo run -p composecraft --bin composecraft -- gui
```

With a custom Python installation, set `PYO3_PYTHON` and make the CPython DLL available when launching the executable directly. GUI-only builds can use `set COMPOSECRAFT_ENABLE_PYTHON=0` before invoking `build.cmd`.

## egui fork compatibility

The workspace pins `storytold/egui` commit `e9711ca9b69772f875ae0d1cef1977ff8c16234d`. Its UI lifecycle differs from stock egui: `eframe::App` requires `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)`, `CentralPanel::show` takes `&mut Ui`, and `TopBottomPanel`/`SidePanel` must not be used. Build layouts with a root `Ui`, `allocate_ui_with_layout`, horizontal/vertical scopes and native widgets. Prefer `egui::Id::unique` over deprecated `Id::new`.

The first GUI patch failed on exactly these compatibility errors. The next patch rewrote the layout accordingly. Do not reintroduce the mainstream API.

## Source convention

Do not add source-code comments, Rust doc comments, Python docstrings or batch-file comments. Explain all invariants, command structures and design choices in Markdown. Name functions and data types clearly enough that the code reads without commentary. Existing license text remains untouched.

## Feedback required from Windows build

Send the entire first compiler error group and relevant warnings, including file paths and line numbers. Once compile succeeds, report window initialization, node interactions, viewer rendering, Python startup, console evaluation, and whether the process exits cleanly. Do not assume a GUI is functional from a successful Cargo build alone.

## Live build output and diagnostic logs

`scripts/build/build.cmd` streams both stdout and stderr to the terminal during execution. It also captures the complete run, including configuration checks, Cargo diagnostics, tests, Python runtime preparation, and exit status, into a temporary UTF-8 text log.

- On failure, the log is retained in **`<composecraft-root>\scripts\build\logs`**, regardless of the invocation directory. The terminal prints its full path.
- On success, the temporary log is deleted by default.
- Set `COMPOSECRAFT_KEEP_BUILD_LOG=1` to keep successful logs for debugging and performance comparisons.
- The log filename is `composecraft-build-YYYYMMDD_HHMMSS-MODE-PID.log`. It includes a command header and final exit code for independent review.
- `scripts/build/capture.ps1` uses Windows PowerShell, which is available on supported Windows development systems. Keep this helper together with `build.cmd`.

For example, from `C:\Work\Diagnostics`, running `C:\Projects\composecraft\scripts\build\build.cmd check` saves a failing build log under `C:\Projects\composecraft\scripts\build\logs`. The script itself still changes to the project root before running Cargo, exactly as before. Attach the generated `.log` file when requesting assistance with build failures; copying only a few console lines is no longer necessary.

```cmd
set COMPOSECRAFT_KEEP_BUILD_LOG=1
scripts\build\build.cmd test
```

The wrapper preserves the process exit code, so callers and CI runners can detect failure normally. The existing build modes and runtime file-copy behavior are unchanged.

## Source-content verification and stale release artifacts

The Windows build script is deliberately pinned to the workspace containing its own `scripts/build/build.cmd`: every Cargo invocation supplies that workspace's absolute `Cargo.toml`. It displays the resolved workspace, target directory, source SHA-256 fingerprint, file count, and Git branch/commit when available. The destination executable's absolute path, byte size, and modification time are printed after a successful `release` or `debug` build.

The source fingerprint includes the Rust workspace code, related scripts and assets, Cargo manifests and lockfile, and `.cargo` configuration. Its baseline is saved only **after a successful command** under `target/.composecraft-build-state/` (or under the selected `CARGO_TARGET_DIR`). Separate baselines are maintained for `release` and `debug` and for Python-enabled and headless variants.

When the current contents differ from the last successful baseline, `scripts/build/source-guard.ps1` prints the first changed paths and runs a selective `cargo clean` for **ComposeCraft workspace** crates, in the build's profile. This forces Cargo to recompile internal crates rather than reuse stale `.rlib`/`.rmeta` artifacts, without deleting cached third-party dependencies. File contents are hashed, so unpacked ZIP timestamps cannot hide a change.

Commands:

```cmd
scripts\build\build.cmd
scripts\build\build.cmd rebuild
scripts\build\build.cmd check
scripts\build\build.cmd run
```

`rebuild` always cleans those four local crates in the release profile before building, regardless of the fingerprint. Ordinary `release` cleans them only on detected content change. `check` uses the debug profile; **a successful check does not prove that release was rebuilt**. Do not run `cargo clean` without package selection except when the operator expressly wants the entire target directory cleared.

The fingerprint cannot prove that the operator extracted a particular ZIP into the intended working copy; the logged workspace and Git branch must be compared with the source directory. Nor can it detect source files outside the tracked workspace paths. An apparently instant successful build with an unchanged fingerprint can be legitimate if nothing changed. Unexpected behavior should be investigated using the retained build log (`COMPOSECRAFT_KEEP_BUILD_LOG=1`), which includes the fingerprint and actual executable path.

## Windows GUI vs terminal executable

This workspace builds two binaries from the same Rust library and command registry:

- `target\release\composecraft.exe` is the standard GUI executable (Windows subsystem). Launching it directly or from Explorer does not create a terminal window.
- `target\release\composecraft-cli.exe` remains a console executable. Use it for `agent` (stdin/stdout JSON lines), `demo`, `check`, and `python FILE`, where readable terminal output is required.

The default `cargo run -p composecraft` selects `composecraft` for GUI operation. The build wrapper explicitly selects `--bin composecraft-cli` for terminal modes and `--bin composecraft` for its `run` mode. The wrapper's terminal is intentional during build and diagnostic capture, even though the GUI process itself no longer allocates a second console.
