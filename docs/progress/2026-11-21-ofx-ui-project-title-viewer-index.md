# OpenFX UI, project title and Viewer indices — 2026-11-21

## Scope

- The application window title shows the project filename, or `Untitled` before the first save, together with a modification indicator.
- The Viewer strip prefixes Viewer nodes with their index. Other output nodes retain their normal name.
- The OpenFX browser describes supported host behavior accurately: compatible OpenFX V1 Image Effect plugins can render on CPU using RGBA float. Unsupported suites or formats can still prevent initialization or execution.
- The OpenFX Add action no longer hardcodes an input count of one. `ofx.add` derives the number of input clips from the plugin descriptor.

## How to test on Windows

1. Rebuild with `scripts\build\build.cmd rebuild`.
2. Create a new document. Expect `Untitled — reference editor Rust` in the title; change a node and check the modification indicator; save and check the filename.
3. Create multiple Viewer nodes. Check that their Viewer strip buttons start with numeric indices.
4. Open `Layout → OpenFX Plugins…`, choose a discovered compatible effect, and press `Add effect node`.
5. Confirm that the node is created without an input-count mismatch and its controls appear in Properties.
6. Connect it into a graph and render a frame. If initialization or rendering fails, preserve the exact status and the name of the plugin.

## Current limitations

- A plugin can be discovered even if it requests an unsupported OFX host suite or image format. Discovery alone does not prove render compatibility.
- The current host implements only a subset of OpenFX functionality, primarily CPU RGBA float Image Effect processing.
- This patch has not been compiled on Windows in the preparation environment.
