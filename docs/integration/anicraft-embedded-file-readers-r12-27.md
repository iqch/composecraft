# AniCraft embedded runtime: independent file Readers — R12.27

The embedded script has one reserved `AC_LAYER` input and `AC_RESULT` output. Additional ordinary file-backed `Read` nodes are allowed, and can be connected to ordinary effects and nested containers. Each file Reader loads through `FileSource` inside the embedded ComposeCraft library, not through the remote GUI process. Existing file path permissions and formats apply. Additional external `ImageInput` nodes remain forbidden.

Errors reading an unavailable file are returned by the runtime; the host decides how to report/handle a failed FX. For AniCraft AC-FX-R07, the selected FX acts as a no-op on failure, other FX continue and the diagnostic is logged.

Apply over R12.26 and rebuild ComposeCraft plus AniCraft to link the new runtime. Run `cargo test -p composecraft-runtime` to check the reader source and script contract. Windows/native build unverified.
