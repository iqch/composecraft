# ComposeCraft CC-R123 — Push/Pull canvas resolution

- Matches CORE-R42 temporal feedback sizing in the automation pipeline; its output-size resolver no longer hides a Push/Pull feedback cycle by selecting project dimensions when Fallback has a valid raster size.
- Restores explicit size propagation for Displace in the ComposeCraft automation size resolver, aligning it with the core runtime.
- Adds regression test for feedback through Pull and an explicitly connected Fallback with a different project size.
- Does not change Push/Pull UI parameters or persisted graph format.
- Validate after publishing CORE-R42, refreshing Cargo.lock and running a release build. The patch was statically reviewed but not compiled in this environment.
