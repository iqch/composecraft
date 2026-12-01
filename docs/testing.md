# Testing and release readiness

## Verification policy

The operator compiles and tests source patches locally on Windows. A coding agent may prepare and inspect files elsewhere, but must distinguish static checks from actual Cargo compilation and interactive GUI tests. Do not silently mark checks as passed. New functionality requires behavioral tests in the owning crate; bug fixes should add a regression test when the behavior is testable in isolation.

## Build/test matrix

| Check | How | Expected purpose |
|---|---|---|
| Workspace compile | `scripts\build\build.cmd check` | Rust syntax, dependency resolution and API compatibility |
| Unit tests | `scripts\build\build.cmd test` | Graph correctness and command behavior |
| Headless rendering | `scripts\build\build.cmd demo` | Graph validates and CPU evaluator produces a sample image |
| JSON-lines | `scripts\build\build.cmd agent` | Request/response envelope, IDs and command errors |
| Python | `scripts\build\build.cmd python scripts\python\example.py` | Interpreter, module injection and command bridge |
| GUI smoke | `scripts\build\build.cmd run` | Native window, graph, inspector, viewer, timeline/console UI |
| GUI-only mode | `set COMPOSECRAFT_ENABLE_PYTHON=0` then `build.cmd check` | GUI compiles without PyO3 |
| No-GUI mode | `scripts\build\build.cmd headless` | Core and CLI compile without UI/Python |

## Current Rust tests

`compositor-core` checks premultiplied compositing, cycle rejection, serializing/reloading graphs, external `ImageInput` rendering, disconnection on node deletion and parameter edits. `composecraft-automation` checks graph construction and pixel inspection, invalid graph import preserving state and request ID echoing. These tests are present in source; their most recent execution is **not confirmed** in this environment.

## GUI regression checklist

1. Compile against pinned PhotoCraft egui without `TopBottomPanel`, `SidePanel` or `App::update` errors.
2. Launch and close the window without crashes or Python-related hangs.
3. Confirm no missing panel regions at the default window size and at the minimum window size.
4. Select and drag nodes; connect output to inputs; verify invalid cycles are rejected.
5. Change Solid/Exposure and confirm viewer refresh; reset and import graph JSON.
6. Open/close Python console; execute expressions, errors and `legacy execute entry point` calls.
7. Verify startup script is discovered once, and no separate Qt loop starts.
8. Check console handling of non-ASCII text and exceptions.

## Before external FX / network features

Add graph schema compatibility tests, test external input frame dimensions and alpha conversion, chunked/tiled and cancellation tests, performance measurements and malicious input handling. For MCP/live server, add token, read/write root, capability revocation and refusal tests. For PySide6 integration, add GUI exit/reattach/reopen and multi-window tests.

## Reporting test output

Provide the exact command, toolchain version, complete first error group, and any follow-up warnings. A successful `cargo check` does not imply that rendering, Python startup or GUI interactions work. Record outcome changes in `docs/project-status.md` and add a new file to `docs/progress/`.

## New Read/Write and remoting smoke tests

1. Build `scripts\build\build.cmd check`, then `test`, then `run` on Windows. If a command fails, supply the automatically captured `composecraft-build-*.log`.
2. In GUI, place Background → Grade → Viewer and verify property changes update preview. Add Write to Grade's output, save to `renders/comp.####.png`, enqueue and start render. Confirm PNGs exist for each frame and jobs become completed.
3. Create Read from a known PNG, connect to Viewer. Change frame/hold/loop options; confirm missing file errors are visible rather than silently ignored.
4. In terminal run `composecraft.exe agent` and paste `examples/basic-composite.jsonl` lines. Confirm a three-frame PNG sequence is created.
5. Run `composecraft.exe gui --control --control-port 50495` with `COMPOSECRAFT_CONTROL_TOKEN` defined to a 64-character hex string. In a second terminal run `python examples/control-client.py` with the matching token. Verify authentication, document inspection and graph mutation; verify an invalid token is rejected.
6. Toggle **Remote: ON/OFF** in the GUI; confirm the listener stops accepting new sockets after OFF and can be re-enabled. Confirm disallowed `render.execute`, `project.save` and file-backed Read/Write requests receive a capability error.
7. Repeat with GUI-only `COMPOSECRAFT_ENABLE_PYTHON=0` to verify remoting is independent of embedded Python.

The code here was statically inspected but not compiled in the assistant environment. These checks remain **pending operator feedback**, regardless of earlier successful GUI builds.
