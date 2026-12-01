# 2026-11-20 — foundation, shared core, GUI bootstrap and API repair

## Foundation

The first code delivery established a Rust workspace with CLI/headless sample graph, a small automation dispatcher and `scripts/build/build.cmd`. The operator reported successful compilation of that initial version; there was no GUI yet.

## Shared architecture

The next source delivery introduced application-neutral `compositor-core`, retained the retired core crate as a re-export, added a native egui GUI with node graph, viewer and timeline layout, and started embedded Python 3.14 integration via PyO3.

## Operator build feedback

The GUI build failed in the pinned `storytold/egui` fork because code had been written against stock eframe/egui panel APIs. Compilation errors named missing `egui::TopBottomPanel`, missing `egui::SidePanel`, `eframe::App::update` not being a trait member, the required `ui` method not implemented, and `CentralPanel::show` receiving a `Context` rather than mutable `Ui`. Warnings also reported deprecated `Id::new` and PyO3 `downcast` usage.

## This patch

- Reworked the UI around `eframe::App::ui(&mut egui::Ui, &mut eframe::Frame)` and nested mutable-UI layout regions.
- Removed the incompatible panel types and fixed the central panel argument.
- Replaced `egui::Id::new` with `egui::Id::unique` and deprecated PyO3 casts with `cast`.
- Removed code comments/documentation strings; moved explanations to Markdown.
- Added portable agent handoff instructions and subsystem documentation modeled on PhotoCraft's documentation organization, without copying its source-code instruction template.

## Validation

The workspace file structure and transformation targets were inspected. The patch was not compiled in this environment because `cargo` and `rustc` are unavailable. **The operator must test this revision before the GUI repair can be marked completed.**
