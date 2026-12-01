# reference editor Writer revision correction — 2026-11-21

The composition graph revision and the render engine's cancellation generation are
different counters. `RenderStream` emitted stripes with the internal generation,
but `CompositionRuntime::poll` compared it against the graph revision and silently
discarded all otherwise-valid stripes.

The poller now accepts only stripes belonging to the active render generation, then
restamps them with the composition graph revision before sending the Writer data to
PhotoCraft. This preserves internal cancellation while keeping the IPC protocol's
graph revision semantics. The patch has not been compiled or exercised through a
Windows IPC session in the preparation environment.
