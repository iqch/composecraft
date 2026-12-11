# CC-R147 — Project Settings and Particle Render controls

Status: source delta; Windows GUI build not verified.

- **File → Project Settings…** edits project resolution, first/last Timeline frame, and FPS, applies via `project.configure` and stores the result in the JSON project. The Writer node can override the project size using its existing Force resolution setting.
- Particle Render properties expose **Circle falloff** for Circles and **Streak falloff power** and **Streak peak position** for Velocity strokes. Peak position defaults to `0.75` (tail=0, head=1). These fields require CORE-R74.
- Particle Emit has no new color-widget or custom NURBS color interpolation. Color sampling and knot refinement are delegated to the pinned `craft-nurbs` library by CORE-R74.

Acceptance: change settings, save and reopen project; validate frame range, FPS, output resolution and rendering controls. Confirm a PolyCurve with colored NURBS emits matching colors before and after vertex insertion.
