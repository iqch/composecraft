# CC R12.29 — AniCraft remote source preview and Crop controls

- The `--anicraft-effect-raster FRAME.png` option accompanies `--anicraft-effect-file`. The source PNG is present before ComposeCraft starts. Viewer loads it immediately and checks the session file for updates every 200 ms. `V` and Viewer Refresh create a request marker; the AniCraft host answers it by atomically updating the PNG.
- The source snapshot is read only: ComposeCraft never writes raster pixels back into AniCraft. Graph edits continue through the existing atomic script session file. The PNG and request marker remain local in the private per-process temporary session folder and are deleted after the editor exits.
- Onscreen controls are drawn over the remote source just as for an ordinary Viewer image. Crop has two unnamed corner handles. Crossing handles normalizes nonnegative origin and size while preserving the dragged anchor. A rectangular guide outlines the current crop. Zero width/height still mean the existing edge-extension behavior.
- `composecraft_runtime::render_with_metadata` returns the Writer-input's unaltered sample array and its raster-info crop bounds; the existing `render` API remains backwards compatible.
- The report that R12.28 built on Windows applies only to that revision. R12.29 has not been compiled in this environment; compile and GUI test on Windows are required.
