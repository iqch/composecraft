# ComposeCraft R12.68 — aligned Python and asset roots

- `COMPOSECRAFT_SCRIPTS_DIR`: `;`-separated ordered directories. Every existing root is inserted into `sys.path` in precedence order. All unique `userSetup.py` scripts from configured and fallback roots run once, in order; aliases to the same file do not repeat it. An error is logged and later scripts continue.
- `COMPOSECRAFT_HOME`: application root for settings and primary `<home>/assets` directory. `COMPOSECRAFT_ASSETS`: additional ordered `;`-separated resource roots; application assets always take priority.
- The compatibility aliases `CC_HOME` and `CC_ASSETS` are removed from the code (the fixed app icon remains embedded).
- Existing user preset storage under Documents is a separate editable preference location and still precedes asset-derived presets; within asset-derived presets the application home has priority.
- `COMPOSECRAFT_PYTHON_HOME` remains the Python runtime selector; other build and application environment variables are unaffected.

Updated against the R12.67 source snapshot. Static source and ZIP verification only; Windows Cargo/Python smoke testing still required.
