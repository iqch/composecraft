# Timeline, wire editing, node styling and source catalog

Date: 2026-11-21. This update builds on the user's confirmed working GUI and the UI patch from 04:00.

## Scope

1. Replace the thin transport overlay with a ruler: tick labels, playhead, scrub input, project range, transport actions and pinning. Playback is updated on every application frame, not only while the overlay is visible.
2. Route graph cables orthogonally based on their actual output and input side, so both socket ends are perpendicular to the node boundary.
3. Support rewiring at either end of a cable, dropping an endpoint to disconnect and inserting an unconnected one-input node on a cable through `graph.splice`.
4. Add saved `Node.description` and `Node.color`, a class-derived default and proportional brightened selection border. Preserve the metadata when duplicating and importing older documents.
5. Display a large index on each Viewer node. Select among up to ten Viewer nodes using numeric keys when hovering the Viewer canvas.
6. Add a searchable list of 572 documented legacy reference editor 2.6 plugin entries from the reference archive. Only real Rust processors are enabled. This is a compatibility inventory, not OFX implementation.

## Validation

Static source, manifest and path checks performed. Rust/Cargo and Windows GUI execution are not available in this environment; compilation and interactive behavior are **unverified**. Added graph and GUI unit tests; they have not yet run.

## Operator verification

Run `scripts\build\build.cmd rebuild` and `scripts\build\build.cmd test`. Verify cable routing after moving socket sides with Ctrl; tear/reconnect from input and cable ends; insert a standalone Grade onto a Background→Viewer wire; edit description and color, save/reopen and duplicate; create several Viewer nodes and press 1/2 over Viewer; test timeline pop-up, pin and scrubbing; inspect the disabled catalog entries.

## Deliberate limits

Automatic insertion supports only an unconnected node with one input. The catalog does not execute unsupported OFX or third-party plugins. The Viewer has one image stream; legacy reference editor A/B view, curve editing and Dope Sheet remain future work.
