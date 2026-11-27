# CC-EMBEDDED-RUNTIME-COMPILE-FIX-R12.22

## Reported Windows failure

R12.21 failed when compiling `composecraft-runtime`:

- E0505 at `crates/composecraft-runtime/src/lib.rs:47`: `script` moved into the tuple before reading `reader.id` and `writer.id` from references to `script.graph`.
- Warning: unused `GraphInputAdapter` import in the same file.

## Correction

Materialize `Boundaries` from the node IDs before returning `(script, boundaries)`. IDs are `NodeId` (`u64`) values and do not borrow the graph. This lets the borrow end before moving the `PreparedGraph` without cloning it. Remove the unused import.

The `validate_script` signature and its existing tests are unchanged. Script output validation, OFX execution and the AniCraft FX interface are unchanged.

## Verification

Static source checks confirmed that `Boundaries` is created before moving `script`, `GraphInputAdapter` is absent from the import, and all patch files are complete. Cargo and rustc are not installed in the authoring environment; no successful compiler or GUI execution is claimed. Run `scripts\build\build.cmd check`, then the regular Windows build. If Cargo reports subsequent diagnostics, use those to guide the next patch.
