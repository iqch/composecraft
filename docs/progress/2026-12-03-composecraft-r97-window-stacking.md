# ComposeCraft R97 — explicit always-on-top launch

Base: supplied `cc.R94.zip` followed by `cc-R95-20261203_2109.zip` and
`cc-R96-20261203_2123.zip`. This delta is for ComposeCraft only.

## Defect

The GUI called `ViewportBuilder::with_always_on_top()` if `remoting`,
`composition` **or** `effect_file` was enabled. Hence using `--control 7985`
made an otherwise normal ComposeCraft window remain in front of other apps.

## Changes

- Normal GUI launches, including `--control`, `--control-port`, `--remoting`
  and `--composition-session`, use normal stacking.
- `--topmost` and synonym `--always-on-top` enable always-on-top explicitly.
- AniCraft editor sessions opened via `--anicraft-effect-file` preserve the
  existing topmost behavior. Other launch paths from AniCraft should pass
  `--topmost` when that is desired.
- Centralized the policy in `GuiOptions::wants_topmost()` so GUI and tests
  use exactly the same decision.
- Updated command-line help and control protocol documentation.
- Added parser/policy unit tests for ordinary launches, optional control,
  explicit topmost and AniCraft effect-file sessions.

## Validation status

Source and ZIP verified statically; Cargo/Rust toolchain unavailable in the
assistant environment. GUI behavior and tests are not runtime verified.
No modifications to Craft Compositor or Craft Patterns.
