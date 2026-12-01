# ComposeCraft R12.63 — Auto Key and transient tweak transport (candidate)

This patch adds an Auto Key toggle to Curve Editor, Ctrl+K to commit current tweaks to bound curves and a preview-only controller overlay. Existing unbound parameters use their previous editing path. A `tweak.export` command and the effect-session `.tweaks.json` sidecar expose a host-neutral full-state batch for future consumers.

See `docs/contracts/tweak-transport-v1.md`. This is **not yet** proof of an AniCraft-side adapter. No Cargo/Windows/GUI test was run in the generation environment.
