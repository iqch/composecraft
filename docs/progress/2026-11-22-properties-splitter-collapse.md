# ComposeCraft — Properties splitter collapse correction

## Symptom

The vertical separator between the workspace and Properties appeared as a dark band 8 px wide, or 14 px while a panel was collapsed. Dragging Properties below its minimum permitted width did not hide the panel.

## Cause

The interaction rectangle and painted separator used the same width, making the entire drag surface visible. The drag result was clamped to the minimum and maximum widths before being interpreted, so it could never reach a collapse state.

## Change

The displayed separator now occupies 2 layout pixels and is painted as a 1 px line (2 px on hover). A wider, invisible interaction area retains reliable mouse targeting. The collapsed state has a small visible handle centered on the separator, not a full-height band.

The drag calculation uses the size at the beginning of the gesture and the pointer's current position. Widths below the Properties minimum collapse Properties; widths above the workspace minimum threshold collapse the workspace; widths between these boundaries reopen both panels at the requested size. Clicking a collapsed separator restores the previous usable Properties width. The drag identifier remains stable between UI frames.

## Validation

Added unit tests for both collapse directions, immediate reopening on reversing a drag, and the exact minimum/maximum boundary sizes. These source tests have not been executed with Cargo in the patch-authoring environment. The Windows GUI should be checked with Properties on both sides and with a saved project that has collapsed panels.
