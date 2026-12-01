# Embedded Python and interactive console

ComposeCraft embeds CPython through PyO3 0.27.2 and targets Python 3.14 on Windows. Initialization is deferred until after the GUI starts and does not create QApplication or start a Qt event loop. `COMPOSECRAFT_SCRIPTS_DIR` is a semicolon-separated, ordered list of script directories. All existing entries are inserted into `sys.path` for importing additional modules, preserving the listed priority. **Every distinct `userSetup.py` executes once in discovery order**, including fallbacks. Directory/file aliases resolving to the same canonical file are deduplicated. Each script can import modules from any configured root. An exception in one script is logged but execution continues with remaining scripts. Executable-relative and workspace-relative `scripts/python` are fallback directories, and all existing fallbacks are also importable.

## Host API

The in-process `composecraft` Python module provides `execute`, `metadata` and `menu`. Graph and render mutations go through `composecraft-automation::Controller`, shared with GUI, headless and restricted remoting. The same persistent Python namespace is used for console input, `userSetup.py` and application menus. The historical `composecraft._repl` helper remains for script execution and menus.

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
