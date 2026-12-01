# CC-NESTED-CONTAINER-INDEX-FIX-R12.26

## Evidence and ownership

The operator's Windows build of R12.25 reaches `earlier editor application` and reports two E0369 type errors in the earlier GUI source file on lines 2036–2037. Within the mutable `NodeOp` match, `ContainerInput { index }` and `ContainerOutput { index }` bind `index` as a mutable reference (`&mut usize`). The code attempted `index + 1` for inspector labels.

## Change

Dereference each `index` in its formatting expression (`*index + 1`). This is presentation-only and preserves the underlying zero-based port index, graph serialization and nested execution. Update ComposeCraft GUI and embedded runtime source revision markers to R12.26.

## Verification and use

Confirmed the only code change in `gui.rs` is the two dereferences and verified that they apply to the R12.24 GUI source, which is unchanged by R12.25. Checked replacement file paths and ZIP integrity. The authoring environment has no Rust/Cargo toolchain; compilation is not confirmed. Install over R12.25, run `scripts\build\build.cmd check`, then the normal Windows build. If more compile errors emerge, report the fresh diagnostic log. Rebuild AniCraft only when a change to the embedded runtime is relevant to its behavior.
