# ComposeCraft R98 — Craft Patterns node editors

Requires Craft Compositor CORE-R17 published on GitHub `main`. Three built-in nodes in the shared node catalog: Pattern and Vector Field (Draw category), Displace (Image category). They are available from Tab search and both right-click menus via `CREATE_NODE_TYPES`. The semantics are owned by the external Craft Compositor kernel; ComposeCraft adds inspectors and controls without cloning `craft-patterns` math.

Pattern/VectorField inspectors include all 25 upstream presets, seed, frequency, octave count, lacunarity/gain, pixel scale, optional X/Y period, time in frame units and output dimensions. VectorField exposes Independent, Gradient and Curl. Displace exposes X/Y amount, interpolation and border mode; first input is Source, second Vector Field. Grade/ColorCorrect Mask accepts the Pattern grayscale output.

This is a source-only delta based on ComposeCraft R97. Cargo compiler, tests and Windows GUI are unverified in the assistant runtime.
