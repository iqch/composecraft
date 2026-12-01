# CC-R12.33 — ComposeCraft naming and preset-list interaction

Four active Cargo workspace packages and their directories are renamed together: `earlier editor application` → `composecraft`, the retired automation crate → `composecraft-automation`, the earlier composition bridge crate → `composecraft-composition`, `composecraft-ofx` → `composecraft-ofx`. Binaries are `composecraft.exe`, `composecraft-cli.exe`, and `cc.exe`. The former `nr.exe` is not generated. Cargo manifests, lockfile, Rust imports, C ABI bridge names, source fingerprinting, commands, diagnostics and embedded Python import are updated consistently. The embedded Python API is now `import composecraft`, with the same command behavior.

The supplied one-time `scripts/build/prune-legacy-names.ps1` verifies all obsolete source files against the archived R12.32 baseline before removing their directories. On unknown local edits it stops without deleting. The migration is necessary because extracting a source ZIP does not delete files. No project JSON schema, command name, native OFX plug-in identifier or renderer algorithm is changed. External OFX specification headers and historical progress records are not rebranded.

The Node Info Presets section retains Rescan presets and Save preset, and displays a simple vertical list of names with source details in hover tooltips. Double-click applies the clicked entry at the active frame using the existing `preset.apply` controller command. Single click does nothing; the button label Apply is removed.

The user must update AniCraft `COMPOSECRAFT_EDITOR_EXE` and any local shell commands targeting old binaries, and use `COMPOSECRAFT_PYTHON_HOME`, `COMPOSECRAFT_ENABLE_PYTHON`, `COMPOSECRAFT_SCRIPTS_DIR`, or `COMPOSECRAFT_CONTROL_TOKEN` as appropriate. The existing OFX and raster integration protocols otherwise remain unchanged.

Validation performed: static consistency checks and ZIP member validation. Rust/Cargo and Windows execution were not available in the patch environment. Run `scripts\build\build.cmd check`, `scripts\build\build.cmd test` and then release build, and check the double-click preset behavior in Node Info.
