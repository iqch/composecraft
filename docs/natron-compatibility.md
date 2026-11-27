# Original Natron compatibility contract

## Authoritative references

The supplied original Natron 2.6 sources, application screenshots and official Natron documentation bundled in the source archive are authoritative for UI behavior. The main comparison screenshot is `Documentation/source/guide/_images/interface_full_02.jpg`. For graph interactions, consult `Documentation/source/guide/getstarted-environment-nodegraph.rst` and `Documentation/source/guide/getstarted-environment-nodes.rst`. Avoid depending on guesses from another compositing application.

Original panel arrangement: Viewer at upper left, timeline immediately below, Node Graph/Curve Editor/Dope Sheet at lower left, and Properties to the right. Original top-level menus appear in the order File / Edit / Layout / Display / Render / Cache / Help / Tools.

## Implemented compatibility subset

- Main panel placement and resizing across Viewer/graph and graph/Properties boundaries.
- Compact graph category toolbar instead of permanent wide node list.
- Node Graph mouse-wheel zoom, middle-button pan and F framing.
- Tab node search, Ctrl+F find existing node and N rename selection.
- Native node creation shortcuts R, W, G, C and M; Ctrl+I creates Viewer.
- F5 renders all Write nodes; F7 renders selected Write nodes.
- Viewer selectable output node, RGB / individual color / alpha / luma display.
- Controls in Properties for currently implemented Read, Write, Merge, Grade, ColorCorrect and other engine nodes.
- Python-registered Tools menu; separate small remoting toggle remains an intentional extension.

The lower editor still lacks functional Curve Editor and Dope Sheet. Input port interaction uses click-to-select/click-to-connect rather than the original drag-wire model. Mouse and keyboard commands are not yet scoped by docked-pane focus. The Viewer has no real A/B inputs or native Natron image display transforms. Scene-layout persistence, draggable docking tabs and custom panel configurations remain unfinished. Full OFX node parameter parity is not claimed.

## Design review checklist

1. Trace a change back to the original ComposeCraft source or bundled guide before editing the Rust GUI.
2. Keep the name, menu hierarchy, keyboard shortcut, mouse operation and typical default consistent with Natron.
3. Never silently substitute an unrelated command for a missing Natron node or shortcut. In particular B remains reserved for Blur, not Background.
4. Keep graph operations in Controller and rendering operations in compositor-core/Controller; GUI owns only layout and interaction state.
5. Maintain and update `docs/gui.md`, `docs/project-status.md` and regression cases whenever the interaction model expands.
