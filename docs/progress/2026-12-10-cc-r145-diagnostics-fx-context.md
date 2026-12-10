# ComposeCraft CC-R145 — full-height Diagnostics and live AniCraft context

## UI

Diagnostics remains in the same bottom dock as Node Graph and Curve Editor. The toolbar is separate from the fill-height plot area. A resizable narrow split separates a scrollable full-height node list from the graph. The chart size follows the dock rather than imposing a larger minimum. The curves remain selectable and use the node's own color.

Near a curve segment or data point, show a tooltip at the pointer containing the node name, frame, and execution time. Between adjacent sampled frames the chart reports interpolated frame/time values at the pointer position (not the nearest endpoint). Missing values are not invented across gaps.

## Context integration

DataFilter's Refresh reads from the AniCraft host source and applies the live ContextNode before executing the graph. The inspector cache key also incorporates the host-context revision, which changes when the `.bounds.json` sidecar publishes new resolved geometry even on the same frame. Missing selectors are visible in the Context editor and DataFilter inspector. Host raster buffers remain in memory for this inspection.

## Checks and compatibility

New source tests cover line-sample interpolation, typed `points.OBJ.emitter` inspection, and host-context revision at a fixed frame. No change to Graph JSON, project format, or Craft Compositor CORE API; use alongside AniCraft AC-R216. Static source inspection only; no Cargo/Windows execution here.
