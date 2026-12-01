# ComposeCraft R12.64 — hold Space over Viewer to play

## Behavior

- Press and hold **Space** while the mouse cursor is over the View Area (the image viewport, not the toolbar) to start forward playback.
- Release **Space** to stop playback, including if the cursor moved away from the viewer after the key was pressed.
- Holding Space while the cursor enters the viewport does not start playback; a fresh press over the viewport is required.
- No shortcut is activated while a text field has keyboard focus or when Ctrl, Alt, Shift, or Command is pressed.
- Auto-repeat does not toggle playback; a released key, including after keyboard focus loss, stops a Space-initiated playback.
- Timeline transport buttons keep their existing toggle behavior, and the underlying renderer or effect graph is not modified.

## Implementation

Uses the existing `playing`, `play_direction` and `last_playback_step` fields. A new `viewer_space_held` flag indicates that the keyboard shortcut, rather than the transport buttons, currently owns the playback. The application checks key release before advancing the timeline, while the viewport checks fresh key press only if it is the topmost UI layer under the cursor.

## Validation

Three Rust unit tests cover eligibility, fresh key press and release outside the viewport. Rust/Cargo and interactive Windows GUI checks have not been run in the patch-authoring environment.

## Source baseline

Full `cc.R20.zip` with deltas R12.58–R12.63, including the latest version of `apps/composecraft/src/gui.rs` from R12.63. Apply this revision only after R12.63.
