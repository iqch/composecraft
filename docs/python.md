# Embedded Python and interactive console

ComposeCraft embeds CPython through PyO3 0.27.2 and targets Python 3.14 on Windows. Initialization is deferred until after the GUI starts and does not create QApplication or start a Qt event loop. `COMPOSECRAFT_SCRIPTS_DIR` is a semicolon-separated, ordered list of script directories. All existing entries are inserted into `sys.path` for importing additional modules, preserving the listed priority. **Every distinct `userSetup.py` executes once in discovery order**, including fallbacks. Directory/file aliases resolving to the same canonical file are deduplicated. Each script can import modules from any configured root. An exception in one script is logged but execution continues with remaining scripts. Executable-relative and workspace-relative `scripts/python` are fallback directories, and all existing fallbacks are also importable.

## Host API

The in-process `composecraft` Python module provides `execute`, `get_metadata`, `set_metadata`, `update_metadata`, `metadata`, and `menu`. Graph and render mutations go through `composecraft-automation::Controller`, shared with GUI, headless and restricted remoting. The same persistent Python namespace is used for console input, `userSetup.py` and application menus. The historical `composecraft._repl` helper remains for script execution and menus.

## Document metadata API — AniCraft compatibility

ComposeCraft stores script metadata **in the active document**, not in the Python module. The data is persisted as the top-level `user_metadata` JSON value in a saved ComposeCraft project. Documents without that field read as empty metadata. A new document starts with empty metadata. Metadata edits participate in Undo/Redo, increase the document revision, and mark the document as modified without triggering a new raster render.

The following functions follow the AniCraft document-metadata contract (replace `anicraft` with `composecraft` in shared scripts):

| Python API | Behavior |
| --- | --- |
| `composecraft.get_metadata()` | Return the document metadata; an empty/null document returns a new `{}` dictionary |
| `composecraft.set_metadata(value)` | Replace the **whole** document metadata with a JSON-serializable value, return its stored value (or `{}` for `None`) |
| `composecraft.update_metadata(values)` | Shallow-merge a dictionary into document metadata; both the existing value and the supplied update must be dictionaries; return the updated dictionary |

`composecraft.document().metadata`, `.user_metadata` and `.get_metadata(key=None, default=None)` expose document snapshot values; use `.refresh()` after edits performed through another handle. `Document.set_metadata(value)` and `.update_metadata(values)` write to the root document through the same command registry. For convenience, ComposeCraft also supports `composecraft.metadata(key)` / `.metadata(key, value)`, `.delete_metadata(key)` and `.clear_metadata()`. Keyed operations require object metadata; they do not modify a non-object value silently.

Example shared between AniCraft and ComposeCraft, using the appropriate module alias:

```python
import composecraft as cc
state = cc.get_metadata()
state.setdefault('vision', {})['status'] = 'ready'
cc.set_metadata(state)
print(cc.document().get_metadata('vision'))
cc.update_metadata({'revision_label': 'R103'})
```

A returned dictionary is a detached JSON value: changing it in place **does not save** anything until `set_metadata` or `update_metadata` is called. Python values must be JSON-serializable; metadata payloads are limited to 8 MiB. Metadata is not a node-level parameter and does not require modifying Craft Compositor.

## Menu and PySide6 API parity with AniCraft

The in-process module is `composecraft`; native application and FX-graph commands continue to use `composecraft.execute`. Its Python menu and Qt window API follows the public AniCraft `anicraft` API; only the module prefix changes. Existing `composecraft.menu(label, callback)` remains available and creates a menu entry under Window → Python Actions. New menus are located in the actual native egui menu bar.

| API | Behavior |
| --- | --- |
| `composecraft.add_menu(path, before='Help', icon='', monochrome=False, icon_color=None)` | Register a root or nested menu; slash-separated path or string list |
| `composecraft.get_menus()`, `composecraft.find_menu(path)` | Enumerate registered menu handles and look one up |
| `Menu.add_item(label, callback, icon='', bold=False, italic=False, color=None, enabled=True, monochrome=False, icon_color=None)` | Register a callable action with styling and enable state |
| `Menu.add_menu(label)`, `Menu.set_icon(...)`, `Menu.add_qmenu(label, menu)` | Nested menu, icon and pop-up QMenu support |
| `composecraft.add_qmenu(menu, path=None, before='Help')` | Register a QMenu entry |
| `composecraft.ui.menu.add(path, callback)`, `.add_menu(path)`, `.add_separator(path)`, `.remove(path)`, `.remove_menu(path)`, `.set_enabled(path, enabled)`, `.find(path)`, `.get_menus()` | AniCraft-compatible menu registry methods |
| `composecraft.asset_icon_path(name)` | Resolve an icon through the same asset roots (home first, then `COMPOSECRAFT_ASSETS`) |
| `composecraft.log(text)`, `composecraft.show_log()` | Append to Console log and bring the dock forward |
| `composecraft.qt_application()`, `composecraft.qt_callback(callback)`, `composecraft.run(coroutine)` | Lazy QApplication, queued GUI-thread callbacks, asyncio task scheduling without QApplication.exec |
| `composecraft.parent_external_window_to_main(hwnd_or_qwidget)` | Attach a Windows PySide top-level HWND or QWidget as an owned window; detach on explicit close/hide |

All user menu handlers are executed in the GUI thread. Their output and exceptions appear in the Python Console. `qt_callback` queues work for the next GUI tick; it is intended for Qt signal handlers rather than direct reentrant document modification during Qt event dispatch. The main frame pumps posted Qt events and an asyncio tick when active; on Windows a nested native Qt event pass remains **disabled by default** because the winit message loop owns native events. `COMPOSECRAFT_QT_NATIVE_EVENTS=1` opts into the periodic nested native pump for diagnostics, with the same reentrancy considerations as `ANICRAFT_QT_NATIVE_EVENTS`. Never call `app.exec()` or `QApplication.exec()` from a script.

Example usage from the Python Console or a discovered `userSetup.py`:

```python
import composecraft as cc
app = cc.qt_application()
from PySide6.QtWidgets import QDialog, QVBoxLayout, QLabel


def open_tool():
	window = QDialog()
	window.setWindowTitle('ComposeCraft Python Tool')
	layout = QVBoxLayout(window)
	layout.addWidget(QLabel('Hello from PySide6'))
	cc.parent_external_window_to_main(window)
	cc._demo_tool_window = window
	window.show()
	return


cc.ui.menu.add('Tools/Python Tool', open_tool)
```

The Qt window helper requires Windows and a live native ComposeCraft window. Python exceptions are not swallowed in startup files or user callbacks; startup continues to subsequent scripts, while callback failures are reported to the Console. Menu names, enabled state and nested ordering are reflected in the following GUI frame. For reliable Windows verification, test opening, closing, hiding, reopening, moving and resizing several PySide windows, including when native dialogs are open.

## Interactive REPL

ComposeCraft uses Python's standard `code.InteractiveConsole` with persistent session locals, `push()` and `resetbuffer()`. A submitted line may enter a continuation prompt (`... `), including Python suites, until a terminating blank line is entered. Enter submits the current command; Shift+Enter inserts a literal newline; Up/Down recall history; Escape resets incomplete Python code and emits `KeyboardInterrupt`; Ctrl+L clears the transcript without resetting locals; transcript text is selectable and copyable. Multi-line pasted code is submitted line by line. The GUI provides separate colors for commands, errors and normal output, with stdout/stderr redirected into a scrollable transcript.

The interaction model was checked against the public `src/python.rs` from the user's AniCraft fork at `https://github.com/iqch/anicraft` on 2026-11-21, and adapted independently to the reference implementation's host/Controller. It is not a source-code copy and does not yet reproduce all of AniCraft's docking/window features or icon/menu customization. If the user's locally modified AniCraft REPL differs from the published fork, its current `src/python.rs` should be supplied before parity work continues.

## Limitations

The console executes Python synchronously. There is no asynchronous debugger or completion protocol. Menu injection, queued Qt callbacks and cooperative asyncio ticks are available, but Windows native Qt event interaction and cross-window modal behavior still require local GUI validation. Python can manipulate the document through `composecraft.execute`, but no arbitrary file access is granted to remote TCP clients.
