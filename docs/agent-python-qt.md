# ComposeCraft automation: objects, MCP and PySide6

## Scope of this revision

This is the first agent/object/Qt integration pass based on the supplied AniCraft R78 source. The existing `composecraft-automation::Controller` remains the only document mutation path; no renderer, OFX ABI, timeline or graph format changes are included.

The three interfaces serve different purposes:

| Interface | Entry point | Document session |
|---|---|---|
| Embedded Python | ComposeCraft GUI console, `userSetup.py`, or `composecraft-cli python FILE.py` | Same controller as the GUI, or a fresh standalone CLI controller |
| MCP stdio | `composecraft-cli mcp --automation-read-root DIR --automation-write-root DIR` | Fresh headless in-memory controller per process |
| Existing local TCP control | `composecraft gui --control` | Live GUI document, with local token authentication; JSON-lines protocol, **not** MCP |

The MCP server is **not yet a live GUI bridge** and is not a general filesystem editing server. Its command allowlist intentionally forbids file inputs and outputs, OpenFX loading, project load/save and plugin-specific commands. It requires both automation roots as a precondition even though this revision does not expose file operations. Future root-aware file tools must validate real paths, nested graph references and external resources before enabling them.

## Embedded Python object API

`composecraft` is an in-process Python module backed by the same controller commands that the GUI uses. An object snapshot carries the current document revision. Addressed writes fail when that revision is stale; call `refresh()` before retrying after reviewing intervening changes.

```python
import composecraft

doc = composecraft.document()
print(doc.revision, doc.settings)
for node in doc.nodes:
	print(node.id, node.name, node.kind, node.parameters())

source = doc.add({'kind': 'background', 'rgba': [0.1, 0.2, 0.6, 1.0]}, 'Blue')
source.rename('Background Blue')
source.set_parameter('rgba', [0.2, 0.3, 0.7, 1.0])
source.set_keyframe('rgba', 12, [0.7, 0.3, 0.2, 1.0])
print(source.keyframes('rgba'))
```

`composecraft.node(ID)` and `composecraft.nodes()` are shortcuts for root-level nodes. `doc.scope([container_id])` opens a nested container scope for read and addressed edits. `node.op`, `node.inputs`, `node.animation`, `node.name`, `node.kind` and `node.disabled` expose snapshot data; mutation must go through the methods instead of editing returned dictionaries. Existing `composecraft.execute(method, params)` remains the escape hatch to all local controller commands, including project save/load, OFX and rendering, with the same permissions as the running local application.

Current limitations: one document session per controller, no multi-document tabs API, no Python-to-Rust event subscription for every model change, and no arbitrary non-command mutation of internal Rust structures. The Python API is not a memory pointer bridge.

## MCP agent tools

Launch from a console with the GUI executable separate from the CLI process. Use absolute existing directories for the automation roots:

```powershell
& .\target\release\composecraft-cli.exe mcp --automation-read-root 'C:\Craft\AgentRead' --automation-write-root 'C:\Craft\AgentWrite'
```

The MCP server uses JSON-RPC over stdio with `initialize`, `ping`, `tools/list`, and `tools/call`, negotiating protocol version `2025-11-25`. Standard output is reserved for protocol messages. The exposed tools are `composecraft_commands`, `composecraft_document`, `composecraft_node`, `composecraft_run`, and `composecraft_run_script`. `composecraft_run` accepts a controller command and an optional expected `revision`; sequential scripts stop at the first failed step without rolling back earlier edits. Node reads and addressed `object.node.set` are also available through the allowed command bridge.

For example, after initialization, an MCP client may call `composecraft_run` with arguments:

```json
{"command":"graph.add","params":{"name":"Background","op":{"kind":"background","rgba":[0.1,0.3,0.8,1.0]}}}
```

Neither `composecraft-cli agent` (legacy JSON-lines) nor the authenticated GUI control socket uses MCP framing. Do not configure an MCP client to run the GUI executable or point it at the GUI TCP port in this revision.

## Optional PySide6 windows

PySide6 is not required to build or launch ComposeCraft. When installed into the **same CPython interpreter** as the embedded Python host, users can create native tool windows from GUI Python Console or `userSetup.py`:

```python
import composecraft
from PySide6.QtWidgets import QWidget, QVBoxLayout, QLabel

app = composecraft.qt_application()
window = QWidget()
window.setWindowTitle('ComposeCraft Tools')
layout = QVBoxLayout(window)
layout.addWidget(QLabel('Python + PySide6 are connected'))
window.show()
```

On Windows, `composecraft.parent_external_window_to_main(window)` can establish an OS-level owner relationship for an independent top-level QWidget (after the native main window exists). This is experimental and must be tested for focus, modal interaction, minimize/restore and close ordering. Use `composecraft.qt_callback(callable)` to enqueue callbacks for the next ComposeCraft GUI tick; the queue is bounded. Qt application creation and processing are restricted to the GUI thread.

For safety, native Qt event pumping is disabled by default on Windows because processing nested Win32 native events inside winit/egui can cause reentrancy and hangs. Posted Qt events are processed on every GUI tick while a Qt app exists; on other platforms Qt processes events with a small time budget. The optional `COMPOSECRAFT_QT_NATIVE_EVENTS=1` switch enables native event pumping on Windows for controlled testing only. This is **not** a promise of production-ready PySide window integration. Do not call `QApplication.exec()` in the ComposeCraft GUI process; the host owns the event loop.

## Verification plan

Run Python-only regression checks first, then compile Rust code and execute its tests on the Windows development machine:

```cmd
python -m unittest discover -s scripts\tests -p test_python_object_api.py -v
set COMPOSECRAFT_UPDATE_CORE=0
set CARGO_BUILD_JOBS=3
scripts\build\build.cmd check
set CARGO_BUILD_JOBS=1
scripts\build\build.cmd test
```

After compilation, verify the GUI Python Console with the `Document` example, then create and close a PySide window repeatedly, test native ownership, and test MCP with an MCP Inspector or client. Explicitly verify that MCP refuses Read/Write/OFX commands, rejects stale revisions and does not touch the project directory. The code has been checked with Python unit tests in a non-Windows environment; Cargo, the installed PySide6 runtime and GUI/Windows integration were not executed there.
