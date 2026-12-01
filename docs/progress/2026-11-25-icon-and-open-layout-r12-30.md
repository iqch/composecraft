# ComposeCraft R12.30 — application icon and clean document opening

## Reported defects

- The supplied `assets/icons/cc-icon.png` was available for toolbar icons but was not registered as the native window/executable icon.
- An existing project that had just been loaded could trigger the Unsaved changes dialog before any deliberate editing. The GUI wrote back normalized/automatically established layout state through `project.ui.set` during its initial repaint, which changed the controller fingerprint.

## Implementation

- The window's `ViewportBuilder` receives embedded icon pixels decoded directly from the required `assets/icons/cc-icon.png`. No environment variable or external asset path is needed at runtime.
- A multi-resolution `assets/icons/cc-icon.ico` is derived from that PNG and embedded in Windows executables by `apps/earlier editor application/build.rs` using `winres`. This enables File Explorer, taskbar and shortcut icon display independent of the running egui window.
- The controller maintains a saved graph/settings fingerprint in addition to the complete document fingerprint. After a successful `project.load`, and only after the GUI finishes the first repaint/layout synchronization, `accept_loaded_layout_baseline()` accepts the newly serialized UI state if graph/settings still match the loaded document. It never accepts graph or settings edits as a consequence of layout synchronization.
- The same initial-layout handling applies when loading a startup project or reverting to the saved project. Subsequent manual layout updates remain dirty, as do graph/parameter edits.
- Regression test covers loading a saved graph, first passive UI synchronization, a later user UI edit, and a graph edit that cannot be silently accepted.

## Packaging

Copy full root-relative paths from the patch, including the binary ICO file, before building. The build adds the Windows-only `winres` build dependency; Cargo updates the local lockfile on dependency resolution. The PNG remains the authoritative image source; regenerate the ICO from it when it changes.

## Verification

Static checks: icon content and dimensions, archive structure and changed-file scope. Windows Cargo compilation and runtime behavior are unverified in the authoring environment. Validate with `scripts\build\build.cmd check` and `scripts\build\build.cmd release`, then check taskbar/File Explorer icon, close an untouched newly opened saved project, and verify that edited graph and dragged node layout still prompt to save.
