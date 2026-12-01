# Implementation: foundational OpenFX CPU rendering host

Requested: advance from plugin discovery to implementing host API suites needed for actual OpenFX execution.

Changed: `composecraft-ofx` C ABI host and Rust façade, shared compositor callback, controller commands and native loading policy, GUI parameter inspector, OpenFX test fixture, agent contract and subsystem documentation.

Independent C test: GCC C11 compilation with ASan/UBSan completed and the original OFX host self-test returned zero. Tested Source/Output clips, Property/Image Effect/Parameter suites, instance actions, parameter override and float RGBA pixel output.

Unavailable in authoring environment: Rust/Cargo compilation, Windows MSVC build, real installed OFX plugin verification and GUI smoke test.

Follow-up: operator builds and reports the first compiler error (if any), then tests simple trusted OFX effects. Extend Image Effect actions, parameter keyframes, clip preferences, persistent instances and vendor interoperability based on actual plugin tests.
