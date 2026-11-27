# 2026-11-22 — Timeline frame event source and engine evaluation context

The GUI's independent mutable integer playhead is replaced with an invisible Timeline channel. Event subscribers receive an initial snapshot followed by changes carrying frame, revision and timestamp. Read, Write and Viewer UIs opt in; they do not require extra graph connections or polling. Playback publishes even when the Timeline widget is not visible. Unused UI bindings are removed.

`composition-engine` now exposes an immutable `EvaluationContext` frame parameter and context-aware entry points for a selected ROI, Viewer sink, Writer disk export, synchronous pull render and streaming pull render. Old APIs remain compatible. A new engine test compares cache requests for two different frames; Timeline tests check initial delivery, deduplication and unsubscribe.

This source patch changes no PhotoCraft files, profile settings, cargo cache paths or project serialization format. It is statically reviewed, not compiled on Windows.
