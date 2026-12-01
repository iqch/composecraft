# GUI compilation repair — 2026-11-21

## Source of the issue

The Windows release build log `historical build log-20261121_004256-release-6096.log` reported two compiler errors in the earlier GUI source file. Earlier logs had also shown both issues, but the report at 00:42:56 +02:00 confirms their presence in the current GUI compatibility patch.

## Fixes

- `E0308`, line 25: `start(options: GuiOptions)` shadowed its `options` parameter with an `eframe::NativeOptions` local. Rename the local to `native_options` and pass it only as the `run_native` window configuration; pass the original `GuiOptions` into the earlier GUI constructor.
- `E0599`, line 846: The pinned `storytold/egui` fork exposes `Context::egui_wants_keyboard_input()` rather than `Context::wants_keyboard_input()`. Use the available method.

Both changes are narrowly scoped and preserve existing menus, widget layout and remote control launch options.

## Validation

The full Rust source file was checked for the three exact edits. The original error-causing expressions are absent and no Cargo or application behavior was changed elsewhere. Rust compilation and Windows execution remain unverified in this environment because `cargo` and `rustc` are unavailable.

The operator should run `scripts\build\build.cmd check`, followed by `scripts\build\build.cmd` and `scripts\build\build.cmd run`.

## Operating rule

An error report during a separate active development task is included in the ongoing consolidated patch unless urgent handling is requested. When the agent is idle, a reported build failure is a standalone repair task and should be addressed immediately.
