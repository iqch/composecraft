# ComposeCraft CC-R135

The GUI application build script remains the sole owner of its `CC-R135` stamp. The embedded Craft Compositor revision and Git commit are read from the linked runtime and lockfile. Changing the GUI revision does not require touching library crates, and changing the library revision no longer recompiles the foundational `composition-core` crate merely to display its value.
