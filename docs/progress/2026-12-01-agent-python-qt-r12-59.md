# ComposeCraft R12.59 — Agent, Python object and optional Qt foundation

Source comparison: user-supplied `ac.R78(1).zip` (AniCraft) and `cc.R20.zip` with ComposeCraft R12.58 README/build overlay.

Implemented in this patch:

- Addressed object reads and revision-guarded node mutations through `composecraft-automation::Controller`, including container scopes. Commands retain the existing undo system and document revision.
- Embedded Python `composecraft.Document` / `Node` facade with graph enumeration, nested scopes, parameter reads, keyframe reads and edits, rename and bypass. Existing Python Console, execution and menu APIs remain intact.
- Restricted stdio MCP entry point for a separate headless session; required read/write root arguments; bounded requests; a narrowly scoped in-memory command allowlist; discovery and command/script tools.
- Optional PySide6 initialization and tick integration in the GUI Python interpreter, a bounded callback queue and experimental Windows native owner helper. Native Windows Qt event pumping stays opt-in.
- Regression fixtures for Python object lifecycles, stale edits and Qt callback scheduling, and Rust tests for addressed reads/writes, safe MCP behavior and nested nodes.

Not implemented: live-GUI MCP bridging, full-document filesystem agent controls, multi-document Python sessions, PySide modality/focus production parity, Python asyncio lifecycle, open-ended Rust object pointer access, or a general UI automation model. These require further design and testing. In particular, the authenticated local JSON-lines GUI control is not MCP.

Verification: Python syntax compilation and four Python unittest cases passed in the preparation environment. Rust compilation, Cargo test execution, external dependencies, Python 3.14, PySide6, Windows GUI, Qt window focus and MCP client interoperability have **not** been tested. `Cargo.toml`, `Cargo.lock`, shared Craft dependencies, renderer, OFX host, project serialization and scripts/build/build.cmd remain untouched.

Suggested local verification: run `python -m unittest discover -s scripts/tests -p test_python_object_api.py -v`, `build.cmd check` with `COMPOSECRAFT_UPDATE_CORE=0` and `CARGO_BUILD_JOBS=3`, then `build.cmd test` with `CARGO_BUILD_JOBS=1`. Test optional Qt window creation/closing and restricted MCP only after compilation. Preserve all existing build artifacts and history; no commit/push.
