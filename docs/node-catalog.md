## Particle system nodes (CC-R128)

The implemented graph-node category **Other** includes **Particle Emit**, **Particle Simulate**, **Particle Modify**, and **Particle Render**. This is distinct from the separately documented Natron plugin catalog. See [Particle nodes](particles.md).



## Editor-only Diagnostics (CC-R125)

The **Other → Diagnostics** entry is a temporary visual probe, not a Craft-Compositor node type. It accepts one editor-only connection from any output, writes one channel/geometry report into the existing Diagnostics window, and has a **Log Input Now** action in Properties. It is excluded from graphs, render and serialization. See [the editor Diagnostics contract](editor-diagnostics-node.md).

## Particle Render (CC-R130)

Renders points, circles or streaks into RGBA, compositing onto an optional background raster. `Blend with raster` uses shared PolyCurve-style operations. Input 1: particles (can also include raster), input 2: `Background raster (optional)`. The output retains the particle metadata. Particle Emit inherits the initial color from curve or raster sources and multiplies it by the Particle Color control; this does not constrain downstream particle attributes.
