# CC-R124 — AniCraft named geometry Context in the FX editor

AniCraft's Layer FX Context JSON is an authored *selection of objects*, not a file containing frame-resolved positions. Example:

```json
{
  "geometry:points": ["Hand", "Rig.Tip"],
  "geometry:frames": ["Rig.Tip"],
  "geometry:curves": ["Body", "Nurbs.Wave"]
}
```

Short names search only the FX owner's AniCraft layer; `Layer.Name` qualifies a different same-scene layer. `geometry:points` evaluates MovieClip origins; `geometry:frames` evaluates full stage-space MovieClip affine matrices; `geometry:curves` is delivered separately through ExternalSource's `native.curves` typed native NURBS channel. AniCraft emits zero points, identity matrices or a four-control-point square curve for missing objects; the standalone compositor likewise accepts point/frame selector arrays and provides typed zero/identity defaults.

## External-editor exchange

AniCraft launches the editor with the **authored list JSON**, persisted in the graph's `context_fields` and a top-level copy. On each host source refresh, the `.bounds.json` sidecar contains evaluated `context` (including the map of geometric values), and `context_selectors` (the unchanged authored lists). This editor patch retains both. Its Context dialog displays a **read-only** `AniCraft geometry (live preview)` section, while the writable JSON stays the list form. The external viewer temporarily replaces selectors with computed values **only for the same host frame, and only when the selectors match what the host resolved**. Publishing a script never saves or transmits those computed values as user-authored context. Scrubbing locally without a matching host refresh gives standalone typed zero/identity defaults; it does not invent new AniCraft samples.

The common engine API comes from `https://github.com/iqch/craft-compositor` branch `main`. Publish the CORE-R43 source changes to that branch and refresh `Cargo.lock` to HEAD before compiling this app; there is no dependency on a named CORE release. Source code and tests are not equivalent to a successful Cargo or GUI build.
