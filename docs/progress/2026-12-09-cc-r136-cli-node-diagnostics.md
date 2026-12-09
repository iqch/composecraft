# ComposeCraft CC-R136 — node timings and production CLI

## GUI

- Under `COMPOSECRAFT_NODE_DIAGNOSTICS=ON`, the graph overlays per-node execution count, inclusive elapsed time and cache hits for the current frame.
- Writer has `renderable` (off by default). It controls explicit batch/HTTP rendering but does not disable Viewer previews.
- Packet inspection displays `dirty` names and the creator/last modifier with node, frame, composition time and wall-clock nanoseconds.

## Production binary

`craft-compositor_cli.exe` is built by the normal ComposeCraft workspace build alongside `composecraft.exe` (no optional feature and no separate script). Its Cargo target is `craft-compositor_cli`.

CLI mode:

```
craft-compositor_cli.exe --render --script shot.json --frame 12 --stats node-stats.json --override '{"Write":{"renderable":true,"filename":"D:/renders/shot.png"}}'
```

HTTP mode (loopback default):

```
craft-compositor_cli.exe --server --script shot.json --bind 127.0.0.1:8765 --endpoint /render
```

- GET `/render` serves the browser form. GET `/render?frame=12` returns image and statistics. GET `/render/image` retrieves the most recent image.
- POST `/render` accepts `{"frame":12,"override":{"Write":{"renderable":true,"filename":"D:/renders/shot.png"}}}` and returns diagnostics as JSON.
- `--override` must be a JSON object mapping exact node names to parameter names and typed values. Wrong node names, fields and incompatible JSON types are rejected.
- Explicit CLI rendering runs only Writer nodes with `renderable=true`; HTTP preview can use a connected Viewer if there are no enabled Writers.
- The CLI reuses the same composition engine and runtime pipeline; no independent rendering implementation is introduced.

## Integration and verification

First publish/test Craft Compositor R61, then update the ComposeCraft Cargo.lock Git dependency to it and build CC-R136. The authoring environment had no rustc/cargo, so compile and GUI behavior have not been verified.
