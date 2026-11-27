# 2026-11-21 — Node bypass via X, bundled with performance corrections

## Request

During the Read-performance and Timeline polish update, the operator requested `X` in Node Graph to disable the node under the mouse pointer, without relying on selection. A disabled node must forward its first incoming image directly, appear gray rather than use its custom or class color, and be restored by another `X` keypress.

## Implementation

- Added a serde-defaulted `disabled: bool` to `compositor_core::Node` without changing the project JSON version. Legacy node JSON deserializes as enabled.
- `Graph::set_disabled` is the core state transition. `Renderer::eval` forwards input 0 when disabled. A missing first input produces a premultiplied opaque-black image, including for source-only nodes; disabled OFX plugins never run their external callback.
- The automation/controller command `graph.bypass` toggles when `disabled` is omitted, or sets the supplied boolean explicitly. Render revision and Undo/Redo use the established controller transaction mechanism; duplicate copies the state.
- The local authenticated remoting allowlist supports `graph.bypass`, without introducing file operations or native plugin loading.
- Node Graph handles `X` only over a node rectangle and outside text-entry contexts. The node header/border becomes neutral gray and the summary displays `BYPASS`.
- Core and controller regression tests cover first-input forwarding, multi-input selection, source-only black output, project JSON compatibility, toggle, Undo/Redo, and duplication.

## Validation and limitations

The patch also includes the pending decoded-frame cache and Timeline spacing updates; do not omit their source files when distributing this release. The current Linux agent environment does not contain `cargo`/`rustc`; compile and GUI interaction must be tested on Windows with `scripts\build\build.cmd rebuild`, `test`, and `run`. The primary RGBA output is the only evaluated output; auxiliary output evaluation remains unimplemented. First-time loading large images is still synchronous.

The Read scheduler prunes disabled nodes and ignores non-primary branches beneath bypassed multi-input nodes, so bypassing a Merge does not decode files or invoke OFX effects that are only connected to its ignored inputs. A controller test verifies that a missing secondary Read does not prevent rendering a bypassed Merge.
