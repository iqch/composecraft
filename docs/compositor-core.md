# Shared compositor core

## Purpose and stability

`crates/compositor-core` is the sole implementation of compositing calculations for ComposeCraft and the planned PhotoCraft FX. It has no GUI or application-specific dependencies, and it is intended to become an independently versioned crate. `composecraft-core` re-exports this crate for the ComposeCraft application's transition period.

## Public data contracts

- `NodeId = u64` with nonzero, graph-local identity.
- `Node` contains `id`, `name`, a typed operation and ordered `Vec<Option<NodeId>>` inputs.
- `Graph` contains a serializable version, next identifier and list of nodes. JSON version is currently `1`.
- `NodeOp` is a tagged Serde enum (`kind` in snake_case): `solid`, `image_input`, `exposure`, `invert`, `over`, `output`.
- `Pixel` stores **premultiplied linear RGBA, f32**. `Pixel::from_straight` premultiplies; `Pixel::straight` unpremultiplies with zero-alpha protection.
- `Frame` holds width, height and a contiguous pixel vector. The API returns `Arc<Frame>` to share images without immediate copies.

## Evaluation

`render(graph, output, width, height)` evaluates without external inputs. `render_with_inputs(graph, output, width, height, inputs)` additionally takes `HashMap<NodeId, Arc<Frame>>`. Every referenced external `ImageInput` must be present, have the requested dimensions and contain the expected number of pixels.

The evaluator validates graph topology, prevents cycles, caches nodes within one evaluation, uses premultiplied alpha for `Over`, applies exposure to RGB only, and rejects missing edges. `Over` uses input slot 0 as foreground and slot 1 as background. The current implementation limits a graph to 1,024 nodes and a rendered frame to 4,194,304 pixels. Exposing those constants as runtime policy is future work.

## Example command-driven graph

```json
{"method":"graph.add","params":{"name":"Source","op":{"kind":"solid","rgba":[0.4,0.6,0.9,1.0]}}}
```

The command returns a node ID, which is then used in `graph.connect`. See [control protocol](control-protocol.md).

## Required evolution for production

Animation time and frame context, channels/bit depth, color spaces and metadata, region-of-interest and tiled evaluation, frame cache invalidation, concurrent workers, GPU execution, stream/video IO, OFX plugin host, graph serialization migrations, and deterministic render diagnostics are not yet implemented. Do not build PhotoCraft's FX around private reference editor UI types or around a second copy of this evaluator.

The future PhotoCraft adapter must establish conversion rules between its internal image color representation and premultiplied linear pixels, including zero alpha, HDR and invalid numeric inputs. Those rules belong in a tested boundary layer, not duplicated throughout the graph engine.

## Initial image operations and host boundary

The graph schema now supports `Read`, `Write`, `Background`, `Merge`, `Grade`, `ColorCorrect` and `Viewer` alongside prior compatible variants. The pure renderer treats Read as external input and Write as a pass-through output. File decoding, sequence expansion and saving are deliberately handled by `composecraft-automation`, which provides frames through `render_with_inputs`. This allows a later PhotoCraft FX host and frame sockets to feed the same engine without using the ComposeCraft GUI or making the shared library depend on disk/network APIs.

The current compositing/color implementation is a functional CPU subset, not exact complete OpenFX implementation. Before expanding shared versions, introduce stable schemas, operation fixtures, frame-color tests and backward-compatible serialization. See [I/O transports](io-transports.md) and [ComposeCraft editor contract](editor-contract.md).

## Editing topology without severing a pipeline

`Graph::remove` performs primary-input bypass before deleting the node. `Graph::detach` supports `All`, `Outputs`, and `Inputs` modes. `Graph::insert_into_connection` splices a node into a target input connection and allows multi-input nodes by using input zero. `Graph::insert_after` adds an already created node immediately after a source's primary image output, reconnecting its existing consumers. All these operations stage changes in a cloned graph and validate the candidate before committing it.

The public `composecraft-automation::Controller` methods are `graph.remove`, `graph.detach`, `graph.splice`, `graph.insert_after`, and `graph.add_after`. `graph.add_after` creates the node and connects it into the pipeline as one undoable command, preventing an abandoned node when insertion fails. Reference-owned nodes cannot be removed. Output indices from the first upstream source are preserved during bypass. This is graph topology editing, not automatic type conversion for future non-image outputs.
