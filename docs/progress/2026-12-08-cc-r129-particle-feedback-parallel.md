# CC-R129 — Particle emitter feedback UI and parallel worker integration

- Particle Emit Properties now expose the name for a newly created ParticleSystem. If an incoming system exists, the emitter keeps the existing identity and matrix.
- Input description no longer calls the second port Previous particles: the first port carries state or geometry; the second is optional separate geometry (useful with feedback from Pull).
- Large-batch processing is parallel inside the shared Craft-Compositor CORE-R45 kernels, not inside the GUI.
- Push/Pull remain completely generic packet cache/transport nodes. No new ComposerCraft or AniCraft IPC data type required; `particles` is already typed in CORE-R44.
- Regression tests authored upstream for deterministic feedback and serial/parallel raster equivalence. No Rust/Windows GUI build run in this environment.
