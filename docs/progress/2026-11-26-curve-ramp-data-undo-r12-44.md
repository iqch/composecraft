# R12.44 — PolyCurve insertion, typed drawing outputs, Conical and Undo

Base: ComposeCraft R12.43, source archive verified byte-for-byte. No new dependencies.

## PolyCurve

The movable plus control chooses the closest point on the existing segments in image-pixel coordinates. Within 12 logical Viewer pixels, the interior projection is previewed as a cyan marker and insertion uses the projected position. Beyond this threshold, the new vertex is inserted at the actual plus position between the ends of the nearest edge; the old edge is replaced by two. The closing segment of a closed curve is considered. An open curve can extend from either end when its nearest vertex is an endpoint and there is no nearby interior projection; this priority still permits splitting a single-segment open curve. An existing identical vertex is not duplicated. The insertion threshold stays visually constant across zoom levels. The command is the existing `graph.set_op` and remains undoable.

## Data outputs

`OutputKind::Curve` and `OutputKind::Ramp` are separate typed output kinds. The primary `raster` output retains index zero, and graphs from R12.43 gain the missing socket on deserialization. `PolyCurve.curve` provides an immutable `Channel::Curve(Arc<PolyData>)` with ordered image-space vertices and `closed`. `Ramp.ramp` provides `Channel::Ramp(Arc<RampOutput>)` with mode, two endpoints and additional RGBA vertices. Data is sampled from the evaluated operation at the requested frame. The two channels have distinct descriptions and independent dirty stamps, with no raster allocation or request to the generator's raster input. `PacketExecutor::request_data_frame` is an ROI-independent convenience for requesting these data sockets. No existing node has a curve/ramp input yet, so the controller rejects attempts to wire them to raster-only inputs instead of pretending they are images. Containers still carry raster outputs only. Rebuild consumers including AniCraft against the new core/runtime before loading new graph JSON.

## Conical Ramp

The start point defines the angular center and end defines the zero-angle ray. Additional color points define stops by their direction (angle relative to that ray), regardless of radius; interpolation is cyclic at 360 degrees in clockwise image coordinates. Same-angle stops are collapsed for evaluation; points exactly at center are ignored. The two geometry handles are neutral, and the additional stops have color swatches and rays. Mode change with no extra stops seeds two editable colors from the former endpoint colors; existing empty Conical data uses those colors at 0 and 180 degrees as a fallback, and seeds the actual stops on first insertion. The preview strip uses the same angular ordering and interpolation. Other Ramp modes retain their projection behavior.

## Undo/Redo

The automatic GUI layout write after deletion had added an independent history item, obscuring the graph removal. The GUI captures the layout before deletion, then sends its cleanup through `project.ui.sync` without a new Undo item or clearing Redo. The same non-history synchronization is used immediately after restoring a history snapshot; explicit layout changes still use `project.ui.set`. Remote Viewer selection is checked after deletion and Undo/Redo; valid remote Viewers rerender and invalid selections fall back to the source image. Tests cover removal, wiring, layout and redo, migration and typed packet contracts, angular wrap and curve insertion.

Validation: static source review and archive integrity; Rust/Cargo is not installed in this session and Windows GUI behavior has not been tested. Run `cargo test -p composition-core -p composition-engine -p composecraft-automation`, then `scripts\build\build.cmd check` and the normal build. Rebuild AniCraft if it executes graphs produced by R12.44.
