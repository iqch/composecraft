# Embedded Python and interactive console

ComposeCraft embeds CPython through PyO3 0.27.2 and targets Python 3.14 on Windows. Initialization is deferred until after the GUI starts and does not create QApplication or start a Qt event loop. `userSetup.py` is found through `COMPOSECRAFT_SCRIPTS_DIR`, executable-relative `scripts/python`, or workspace-relative `scripts/python`.

## Host API

The in-process `natron` Python module provides `execute`, `metadata` and `menu`. Graph and render mutations go through `composecraft-automation::Controller`, shared with GUI, headless and restricted remoting. The same persistent Python namespace is used for console input, `userSetup.py` and application menus. The historical `natron._repl` helper remains for script execution and menus.

## Interactive REPL

Natron uses Python's standard `code.InteractiveConsole` with persistent session locals, `push()` and `resetbuffer()`. A submitted line may enter a continuation prompt (`... `), including Python suites, until a terminating blank line is entered. Enter submits the current command; Shift+Enter inserts a literal newline; Up/Down recall history; Escape resets incomplete Python code and emits `KeyboardInterrupt`; Ctrl+L clears the transcript without resetting locals; transcript text is selectable and copyable. Multi-line pasted code is submitted line by line. The GUI provides separate colors for commands, errors and normal output, with stdout/stderr redirected into a scrollable transcript.

The interaction model was checked against the public `src/python.rs` from the user's AniCraft fork at `https://github.com/iqch/anicraft` on 2026-11-21, and adapted independently to Natron's host/Controller. It is not a source-code copy and does not yet reproduce all of AniCraft's docking/window features or icon/menu customization. If the user's locally modified AniCraft REPL differs from the published fork, its current `src/python.rs` should be supplied before parity work continues.

## Limitations

The console executes Python synchronously. There is no asynchronous debugger, completion protocol, PySide6 window parenting, Qt callback pumping or background asyncio integration. Python can manipulate the document through `natron.execute`, but no arbitrary file access is granted to remote TCP clients.
