# Bottom dock: Python Console and Render Queue

## User reports

After GUI shortcut and splitter fixes, the user requested that the Python console not be permanently detached, and that the code input support several lines and use the available area. The user preferred the previous placement below Viewer/Node Graph and requested that Render Queue live in the same region.

## Implementation

- Added two bottom-dock tabs that share the same workspace and open by default: Python Console and Render Queue.
- Added drag-resizable bottom divider with fixed-origin gesture state, compatible with the existing Viewer/Node Graph divider.
- Kept Float and Close actions for individual tabs, without duplicating the console or queue state.
- Refactored Render Queue content into a shared renderer for embedded and detached windows.
- Changed Python Console input into a full-width, multiline TextEdit sized to the remaining area below a scrollable transcript.
- Persisted dock height, active tab, and visible tab state through `GuiDocument`, including defaults for old document JSON.
- Preserved Python execution, transcript, history, and rendering status workflows.

## Combined changes delivered with this patch

- R/W/G/C/M keyboard shortcuts create nodes under the cursor in Node Graph graph coordinates, respecting pan/zoom.
- Vertical and horizontal splitters retain stable drag origin, stop dragging on mouse release, and avoid repeated collapse/expand oscillation.
- The default Windows GUI executable runs without creating a separate console, while the retired CLI binary continues to support terminal/headless modes; the `build.cmd` terminal still displays build logs.

## Verification

Static consistency, Cargo dependency references, asset-path checks, serialization round-trip test presence and ZIP contents are checked. A Rust toolchain and Windows GUI are unavailable in this environment, so successful compilation and runtime interaction have not been established.
