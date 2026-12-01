# R12.19 — Rust compilation repair for R12.18

## Windows compiler evidence

The operator ran the R12.18 release build on 2026-11-24 and reported three Rust compiler errors in `earlier editor application`:

- E0277, `apps/earlier editor application/src/ofx_layout.rs:118`: the generic `id: impl Hash` passed to the pinned egui `ComboBox::from_id_salt` did not also implement `Debug`, which is required by `AsIdSalt`.
- E0308, `apps/earlier editor application/src/gui.rs:1867` and `1870`: `composition_core::ofx_hidden_parameters` returns `BTreeSet<String>`, but `ofx_group_rows` expected `HashSet<String>`.

## Corrections

- Add `std::fmt::Debug` to the `choice_field` ID parameter bound. Call sites already pass a tuple of `NodeId`, a string literal and a parameter name; these types implement both `Hash` and `Debug`.
- Change the two affected OFX inspector helper signatures to accept `BTreeSet<String>`, matching the core parser. Keep `HashSet` for unrelated GUI state where it already applies.
- Replace all ten `egui::Id::new` uses in the GUI (eight production usages and two regression-test IDs) with the pinned fork’s supported `egui::Id::unique`, preserving the same ID salts and stable widget identities.
- Update the application revision identifier to `CC-OFX-RUST-COMPILE-FIX-R12.19`.

This patch also resolves the eight reported deprecation warnings. No plugin DLL, UI routing, graph storage, effect execution, or parameter behavior was changed. The existing window/widget ID values remain unchanged; only the pinned egui API entry point is updated.

## Verification

Static checks confirm exact symbol/signature replacements, compatibility with the `BTreeSet` return type in the baseline core and correct archive paths. The Rust toolchain and Windows GUI are unavailable in this environment, so Cargo compilation and runtime tests are not claimed.

In Windows run `scripts\build\build.cmd check`, then `scripts\build\build.cmd` and inspect the next log for any additional errors.
