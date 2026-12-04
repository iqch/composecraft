# ComposeCraft R102 — Python runtime DLL resolution

## Diagnosis

In the supplied AniCraft R99 source, `docs/iqch/python-embedding.md` documents staging `python314.dll` and optionally `python3.dll` beside the executable. The ComposeCraft R94 `docs/development.md` documents staging only `python314.dll` and `python314._pth`. This difference is relevant when importing PySide6 `shiboken6.Shiboken`, which requires native Windows DLL resolution separate from `sys.path`.

## Change

The Python bootstrap registers the actual Python installation directory (derived from `sys.base_prefix`, `sys.prefix`, and stdlib/site-packages paths) and its `DLLs` subdirectory with `os.add_dll_directory`, in addition to the existing Shiboken/PySide6 package folders. When `python3.dll` is found in that Python installation, it is explicitly loaded from its absolute path before user imports. No external or older Python distribution is used; the installed runtime remains authoritative. Retained module and directory handles stay valid for the lifetime of the Python host.

`composecraft.python_dll_diagnostics` lists the registered directories, selected `python3.dll`, and native-loader errors for further diagnosis. The existing R101 REPL traceback fix is preserved.

## Test status

- Python bootstrap parsed with `ast.parse`: passed.
- Static checks for python3.dll lookup, handle retention and direct PySide6 import path: passed.
- Rust/Cargo compilation: not run (toolchain unavailable here).
- Actual Windows Shiboken import: not run (must be checked on user's workstation).

This is an isolated ComposeCraft-only patch applied atop R101. No changes to Craft Compositor or Python installation.
