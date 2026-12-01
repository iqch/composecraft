# 2026-11-21 — ComposeCraft GUI and compositor workflow update

This entry describes a source patch, not a successful Windows build. The operator confirmed the previous GUI compiled, launched and rendered. The present patch has not been run with Rust/Cargo in the agent environment.

## Requested interface behavior

1. Remoting uses an API button at the far-right end of the menu strip. The popup identifies the loopback JSON TCP service, its address and enable/disable action; the existing token-copy operation is retained. Remoting security and CLI activation are unchanged.
2. Ctrl-drag on any node connector moves it to the nearest of the four sides. Connectors on the destination and vacated sides are redistributed with equal spacing, with live updates. Ordinary port dragging connects nodes. The new `graph.duplicate` command copies operation settings and upstream connections; the GUI duplicates connector placement and creates an offset node position.
3. Horizontal and vertical splitters use 4-pixel hit strips and the corresponding resize cursors. Double-click flips the corresponding two areas without resetting their allocated sizes. Layout metadata is stored inside the project file under `ui`.
4. Read/Write have browse buttons and support JPG/JPEG, PNG, TIF/TIFF, BMP, TGA, WebP and EXR. A Read file chooser recognizes numbered neighboring files and selects a `####` sequence where present; the Write chooser inserts a `####` frame pattern for a multi-frame range. `####`, `%d`, `%04d`, `%v` and `%V` are resolved in the automation layer. A Read node shows a reduced image from its first frame, on an alpha checker. Formats and sequence matching follow a limited subset of the legacy documented sequence filename pattern reference, without copying its C++ code.
5. Solid and Background use the same RGBA color-popup control instead of four sliders; their small node-header swatches composite alpha over checker. This is the native egui RGBA control, not yet PhotoCraft's full craft-libs ColorPickerDialog.
6. Help is last among the ordinary named menu sections. The API control follows it as an application status control, not as a menu section.
7. Python Console is a separately resizable non-modal window backed by CPython `code.InteractiveConsole` in the PyO3 host. It has persistent locals, continuation prompts, Enter-to-execute, Shift+Enter newlines, history recall, Escape-to-cancel, Ctrl+L clearing and scrollback/error colors. The public `src/python.rs` from the AniCraft fork was reviewed for behavior. This adapts the interaction model without copying the AniCraft implementation verbatim or claiming identical docking.
8. Timeline is no longer a permanently narrow strip. Hovering near the lower edge of Viewer for approximately 450 ms reveals a full-width overlay with frame controls. Pin holds it open independently of pointer position. The pinned state is saved in the project.
9. The queue now supports pause, resume, retry, removing individual non-running jobs and clearing completed jobs. Frames distinguish completed (green), queued (orange), paused (yellow-green), failed (dark red) and running (blue).

## Persistence and command contracts

`project.ui.set` and `project.ui.get` manage UI metadata independently of the compositor graph. The application keeps this metadata synchronized so a project saved from the GUI or from the in-process command registry contains the current panel/connector configuration. `project.load` reads the optional `ui` key; older project documents without it still work. The saved graph format and `compositor-core` remain unchanged. Existing files may be opened and resaved into the extended JSON format.

`graph.duplicate` is available to headless/Python/local-agent commands and duplicates port/position metadata in the controller. `Ctrl+D` uses the same command and applies an additional visual offset. The local TCP allowlist permits duplicate and UI inspection only, not remote disk I/O or unrestricted UI mutation.

`render.pause`, `render.resume`, `render.retry`, `render.remove`, `render.clear_completed` are exposed by the controller. The worker checks pause state between frames; it does not interrupt an in-progress frame. Removing an active running job requires pausing it first. Retry queues a completed/failed job with reset progress; the GUI starts the queue immediately if no render worker is active.

## Compatibility and restrictions

- The initial EXR implementation uses float RGBA in linear space; LDR reads are converted approximately from sRGB to linear. OCIO metadata, multichannel EXR, multipart/deep EXR and advanced color-management remain outside this patch.
- `JPG` output drops alpha. Most non-EXR output is written in standard 8-bit display format. The processing pipeline itself remains float-linear and premultiplied.
- There is no native project-file browse button yet: this patch addresses Read/Write file paths.
- PhotoCraft files are not modified. The compositor remains one independently developed core crate in the ComposeCraft workspace.
- Read thumbnail construction is synchronous and may be slow for very large sequences; caching is per node and invalidated by graph changes.
- The embedded REPL remains synchronous with the GUI when executing code. Python-initiated Qt window hosting and exact AniCraft REPL parity are separate work.
- No binary socket frame transport is added. Authenticated JSON-lines control remains restricted and file operations are not remotely exposed.
- Strict legacy reference editor docking, Viewer A/B, Curve Editor and Dope Sheet remain unimplemented.

## User validation checklist

Run `scripts\build\build.cmd rebuild` once after unpacking, then `scripts\build\build.cmd test` and `scripts\build\build.cmd run`. On Windows, test remoting while enabled and disabled; Ctrl-drag each kind of connector to each side; duplicate the node; save and reload the project; double-click both splitters; load numbered RGBA/EXR files; check alpha checker thumbnails; pick a Background color; verify Help/API placement; execute multi-line Python; reveal and pin the timeline; render, pause, resume, retry, remove and clear queue entries. Send historical build logs for compiler failures.
