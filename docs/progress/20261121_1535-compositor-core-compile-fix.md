# Fix: compositor-core Rust borrow and callback lifetimes

Source baseline: `earlier patch from 20261121_1528.zip` (the already-delivered node topology patch). All previously implemented topology operations are preserved.

Reported build: `historical build log-20261121_153354-release-27752.log`.

## Changes

- `E0502` in `Graph::bypass_consumers`: resize `input_outputs` before iterating mutably over `consumer.inputs`, preventing simultaneous immutable and mutable borrows of the same vector.
- Callback lifetime in `render_internal`: separate the borrow lifetime of the effect processor from the lifetime of values captured by its `FnMut` closure. The `Renderer` type now represents those lifetimes independently.

No public graph schema, document format, or user-facing behavior is changed. No GUI, OFX host, or automation files are replaced in this patch.

## Verification

The exact source matches from the latest node topology ZIP were changed and no other source regions were modified. Rust compilation is not available in the authoring environment; validate using:

```cmd
scripts\build\build.cmd rebuild
scripts\build\build.cmd test
scripts\build\build.cmd run
```

If the build stops at another crate, share the new full build log. The absence of errors from `compositor-core` must be confirmed by the Windows compiler; it is not implied by these static checks.
