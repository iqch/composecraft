# ComposeCraft R110 — all-node bindings audit

## Scope

Static review of all 33 `composition_core::NodeOp` variants, the common `GraphWire` deserialize path, `Graph::add`, `set_op`, `replace`, `replace_parameter_state`, `graph.binding.set`, `graph.export/import`, clipboard paste, direct duplication, and the embedded FX publication path.

The R28 fix in Craft Compositor already removed the default `$time` reinjection from graph deserialization. No further deserialization-side binding insertion exists in the inspected source for any node variant. The only explicit `$time` initializers in the shared core remain node creation and operation-type transitions to AnimCurve/Pattern/VectorField.

## Additional defect found

`composecraft-automation`'s `graph.duplicate` created a new node through `Graph::add` and copied only explicitly present bindings. A cleared `time` binding is absent from the map, so duplicating Pattern, VectorField or AnimCurve silently restored `$time`. The same path also discarded the original node's animation keyframes and reference origin.

## R110 correction

`graph.duplicate` now calls `replace_parameter_state` with the copied node's authored operation, exact binding map (including empty), and animation tracks. The copied node retains its new ID. Reference origin is copied explicitly. GUI node style, inputs/outputs, disabled state, and layout metadata retain the previous behavior.

Regression tests cover duplicate/export/import of 17 representative families and clipboard paste/export/import of Pattern, VectorField and AnimCurve with manually removed time bindings and animated parameters.

## Validation

Performed static source audit and source-delta/ZIP integrity checks. The environment does not provide cargo/rustc; tests and Windows UI integration have not been run. All node variants pass through the same serialization/deserialization mechanics, but executable validation of every operation and live AniCraft/ComposeCraft sync must be performed on the target Windows build.

## Integration

Apply `cc-R110` over ComposeCraft R109. Continue to use published Craft Compositor R28 (or newer containing its cleared-binding deserialization fix) and the corresponding rebuilt AniCraft. No new Core source patch is needed for the duplication defect.
