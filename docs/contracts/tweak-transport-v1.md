# ComposeCraft tweak transport, version 1

**Status:** candidate implementation, not validated with Windows/Cargo; host integration must opt in explicitly. No document format migration.

## Semantics

A *tweak* is a time-local override of a parameter with an existing binding. It is not an authored node parameter and is not a keyframe until the user deliberately commits it. Both Properties and on-screen control edits use the same controller pathway.

- **Auto Key off** — editing a bound parameter records a transient override, evaluated in a private render graph. `Ctrl+K` commits all current overrides to their source AnimCurve splines, overwriting a key at the same time or inserting it. Changing the frame/time clears all preview overrides, without committing.
- **Auto Key on** — edits are written into the source curves immediately using the same atomic key insertion API.
- **Failure** — if a binding is not a writable AnimCurve (`$context`, non-curve source, ambiguous component alias, incorrect component count), commit fails and the original graph remains unchanged. Preview can still exist independently.
- **Unbound parameters** — existing editing behaviour is unchanged; no new key is created automatically.

## Host-neutral interface

The application-local controller exposes `tweak.preview`, `tweak.commit`, `tweak.clear`, `tweak.export`. A bridge may map these commands to in-process callbacks, IPC or session files. The core `Graph::preview_bound_tweak` and `Graph::key_bound_parameter` contain no dependency on AniCraft, Qt or any product UI.

For an AniCraft file-based FX editing session named `fx-123.json`, ComposeCraft writes a separate sidecar `fx-123.tweaks.json` whenever its generation changes. The durable `fx-123.json` remains strictly the FX graph/script and **never contains pending tweaks**. An old host ignores the sidecar safely. A new host should parse and validate it, maintain a per-editor session generation, reject out-of-order events and apply preview values only to its own ephemeral evaluation context. It must not write them to layer documents or author keyframes implicitly.

### Example batch

```json
{
  "version": 1,
  "generation": 3,
  "operation": "preview",
  "document_revision": 17,
  "entries": [
    {
      "scope": [],
      "node": 24,
      "node_name": "ColorCorrect",
      "parameter": "gain",
      "binding": "Channels",
      "value": [1.1, 0.8, 0.9],
      "frame": 76,
      "time": 76.0
    }
  ]
}
```

`operation` is `preview` (full replacement snapshot of pending tweaks), `commit` (full list of values explicitly written as curve keys), or `clear` (empty entries). `generation` is monotonic for one editor/session; not globally unique. A receiver should associate events with a session-file identity and the source document/layer/effect identity it already knows; never apply them solely by display name. The `scope` path contains container NodeIds relative to the FX graph.

`value` may be scalar or a JSON array matching the bound parameter's shape. The underlying binding expression is unchanged. Component-to-source mapping follows the engine's common rules: comma-separated explicit references or automatic spline aliases (`x/y/z/w`, or `red/green/blue/alpha` and `r/g/b/a` for RGB/RGBA).

### Receiver lifecycle

1. Validate `version`, schema/size, valid finite numbers, current graph and session identity; ignore partial/invalid file updates.
2. On a newer `preview`, replace *all* pending tweaks in the host's transient evaluation layer, without changing document dirty state.
3. On `commit`, discard the transient override. The durable FX graph will be published on its existing script channel and is the source of truth; hosts must **not** independently insert duplicate keys.
4. On `clear`, discard pending tweaks immediately. Changing time in ComposeCraft emits this action.
5. On editor exit, reset the host preview state even if a final `clear` message was missed; delete the sidecar alongside the session files when ownership permits.

**Current limitation:** AniCraft R78 does not yet consume this sidecar. A receiver adapter in AniCraft (or another host) is required before live tweaks appear in that application's viewport. ComposeCraft only publishes the protocol now. The existing FX script transfer continues unchanged.

## Validation checklist

- Same-frame repeated edits replace the previous tweak rather than accumulating keys.
- Preview does not change `project.is_dirty`, undo history or the saved script.
- `Ctrl+K` writes exactly one key at the current time and is undoable as a single Controller transaction.
- Auto Key on/off works in Properties and on-screen controls with single/array parameters and OFX parameters.
- Color aliases `red/r, green/g, blue/b, alpha/a`, and vectors/components of other lengths are resolved consistently.
- Frame change, undo/redo, project load and graph replacement remove stale previews.
- A host that misses intermediate generations receives the latest complete snapshot and can recover.
- The host does not persist a `preview` into the serialized FX graph.
