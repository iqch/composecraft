# CC-R134 — actual Craft Compositor revision in window title

ComposeCraft now follows AniCraft: when `COMPOSECRAFT_REVISION=ON`, window title shows `[CC-R134 / <Craft Compositor runtime revision>]`. The library revision comes directly from the linked `composecraft_runtime::SOURCE_REVISION` rather than a hand-updated app constant or Cargo.lock guess. This applies to regular, composition, and FX sessions because each uses `title_revision_suffix()`. Existing Diagnostics continues showing the runtime revision and Git commit. No graph/runtime changes.

Rust build not executed in patch environment.
