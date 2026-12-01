# OFX and Writer execution serialization

Revision: `CC-OFX-WRITER-SERIAL-R09.3`  
Base: `CC-OFX-GMIC-RGBA-COMPAT-R09.2`.

## Trigger

The operator confirmed successful G'MIC rendering after R09.2, then saw an application hang and native access violation `0xC0000005` in `C:\App\reference editor\bin\libstdc++-6.dll` when a Writer was added. Event 1000 alone does not establish the original memory-corruption site or whether two native calls overlapped.

## Implementation

- The `composecraft-ofx` crate owns a shared process-wide mutex around native plugin operations and library loading/unloading, including scanning. OFX initialization, plugin callbacks, render and host destruction are executed inside the same lock; no OFX plugin is allowed to have two concurrent in-process host lifetimes through this API.
- `former automation crate::Controller` owns a per-controller Writer execution gate, shared by asynchronous Writer preview tasks and explicit queue rendering. This prevents a superseded preview and a new disk job or preview from running concurrently on the same controller.
- Render-relevant document changes cancel and discard the current Writer preview. A worker blocked behind the gate checks cancellation immediately before starting. Cancellation is cooperative at Writer stripe boundaries and cannot abort an executing native DLL callback.
- Cancelled previews no longer report a stale render error as the current Viewer failure. G'MIC R09.2 RGBA negotiation, native effect math, output-size selection and other node kernels were not changed.

## Verification

Two Rust tests exercise mutual exclusion of the native runtime lock and Writer execution gate. A controller regression test covers cancellation after a pixel-changing command. Existing OFX native C fixtures remain available. Authoring environment has GCC/Clang but no Cargo or rustc; the new Rust tests and GUI were **not** executed locally.

## Operator verification

Apply the patch over R09.2. Run `scripts\build\build.cmd check` and `scripts\build\build.cmd test` on Windows. Then test `Background → eu.gmic.Sierpinski5Triangle → Viewer` and `Background → eu.gmic.Sierpinski5Triangle → Write → Viewer`, including a sequence render and edits while an earlier preview is active. Check for responsiveness, output correctness and repeated plugin processing. For remaining native faults, provide the Diagnostics log and a native dump with the faulting thread stack.

## Remaining risk

A native plugin can still crash the application when invoked incorrectly or through an internal plugin bug. Safe process isolation and complete threading negotiation require additional architecture work. Serializing native calls deliberately reduces parallelism but favors stability during compatibility validation.
