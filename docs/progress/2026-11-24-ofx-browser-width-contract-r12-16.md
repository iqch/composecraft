# OpenFX Browser width contract — R12.16

## Reported regression

Following R12.15 (the first operator-confirmed working Arena Swirl render), the OpenFX Plugins floating window still grows across most of the screen. The operator's screenshot shows a yellow scan warning for `C:\Program Files\Common Files\OFX\Plugins\Sapphire.ofx.bundle\Contents\Win64\Sapphire.ofx: LoadLibraryExW failed`. The Scanner returns 590 effects, so the problem happens with a populated tree, not just an empty browser.

## Layout correction

The pinned PhotoCraft egui fork retains `Resize::State::last_content_size` and automatically expands an unconstrained window if a child reports a wider intrinsic content size. The Browser previously used two columns, but long error tokens and panel rows could still contribute an oversized width. R12.16 keeps the right diagnostic and warning text in a bounded column and introduces safe text-only breaks into long runs and Windows paths, preserving the true error in the original stored strings and Copy button. The left search field is sized from the *remaining width after* its label and with space reserved explicitly for both navigation buttons and their gaps. The Browser window's persisted layout ID changes to discard an already expanded state.

The display-only formatting uses U+200A hair-space (recognized as whitespace by the text line breaker), after slashes, backslashes, colons, periods and as a fallback every 22 consecutive characters. Ordinary short messages are not altered. Path/string punctuation and all original characters are retained when these inserted break opportunities are removed.

## Scope and testing

`apps/natron-rust/src/gui.rs`, `apps/natron-rust/src/ofx_browser.rs`, `apps/natron-rust/src/diagnostics.rs`, documentation and patch contract only. No modification to external OFX packages or native OFX rendering. Unit tests cover a Sapphire DLL path, Unicode, short text, and exact reversibility of display-only line breaking. Static/source checks performed. Rust toolchain and Windows runtime are unavailable in this container, so the actual egui resize behavior and Cargo test result remain unverified.

## Operator acceptance

1. Apply R12.16 over R12.15. Run `scripts\build\build.cmd check` followed by the normal build.
2. Open OpenFX Plugins, rescan installed libraries, retain the missing-Sapphire warning, resize window down to approximately 700–800 points width, and leave it open for several seconds.
3. Rescan and Inspect a plugin with a long diagnostic path; window must remain at the user-selected width, with right-column text wrapping and both columns scrollable.
4. Ensure the Copy action returns the exact original error (no inserted hair spaces), and close/reopen Browser to confirm previous manually selected size persists within this new revision.

## Hidden OFX control descriptions

The operator additionally requested a `hidden` marker for OFX parameters. R12.16 accepts `"parameter":"hidden"` in an OFX node's `controls_description` JSON. The `composition-core` parser excludes this marker from Viewer onscreen controls, and the GUI filters these names from Properties rows. Parameter values remain in the `parameters` map, are serialized unchanged, and are still sent to the original OFX plugin. A test covers parsing, case-insensitive hidden markers and hidden names not required to exist in the current parameter map. An additional core test covers serde roundtrip with hidden OFX values. This is a manual UI annotation, not native `OfxParamPropSecret` detection, which is intentionally outside this patch. Windows GUI verification remains pending.
