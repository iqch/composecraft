use std::collections::VecDeque;
use std::time::Instant;

pub const REVISION: &str = env!("COMPOSECRAFT_BUILD_REVISION");
pub const CORE_COMMIT: &str = env!("COMPOSECRAFT_CORE_COMMIT");

pub(crate) fn title_revision_suffix() -> String {
    if std::env::var("COMPOSECRAFT_REVISION").is_ok_and(|value| value.trim().eq_ignore_ascii_case("ON")) {
        format!(" [{REVISION} / {}]", composecraft_runtime::SOURCE_REVISION)
    } else { String::new() }
}
const LIMIT: usize = 2400;

pub(crate) struct Diagnostics {
    started: Instant,
    lines: VecDeque<String>,
    trace_ofx: bool,
}

impl Default for Diagnostics {
    fn default() -> Self {
        let mut result = Self { started: Instant::now(), lines: VecDeque::new(), trace_ofx: true };
        result.push(format!("ComposeCraft source revision: {REVISION}; engine: {} (commit {}); IPC schema: PHC v1", composecraft_runtime::SOURCE_REVISION, CORE_COMMIT));
        result
    }
}

impl Diagnostics {
    pub(crate) fn trace_ofx(&self) -> bool {
        self.trace_ofx
    }

    pub(crate) fn push(&mut self, message: impl AsRef<str>) {
        for line in message.as_ref().lines() {
            self.lines.push_back(format!("[+{:08.3}s] {line}", self.started.elapsed().as_secs_f64()));
        }
        while self.lines.len() > LIMIT { self.lines.pop_front(); }
    }

    pub(crate) fn take_ofx_events(&mut self) {
        for event in composition_node_ofx::take_diagnostics() { self.push(event); }
    }

    pub(crate) fn show(&mut self, ctx: &eframe::egui::Context, open: &mut bool) -> bool {
        let mut refresh_viewer = false;
        eframe::egui::Window::new(format!("ComposeCraft Diagnostics [{REVISION}]"))
            .open(open)
            .default_pos([34.0, 130.0])
            .default_size([790.0, 350.0])
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("Revision: {REVISION}; engine: {} (commit {})", composecraft_runtime::SOURCE_REVISION, CORE_COMMIT));
                    ui.checkbox(&mut self.trace_ofx, "Capture OFX");
                    if ui.button("Refresh Viewer").clicked() { refresh_viewer = true; }
                    if ui.button("Copy all").clicked() { ctx.copy_text(self.transcript()); }
                    if ui.button("Clear").clicked() {
                        self.lines.clear();
                        composition_node_ofx::clear_diagnostics();
                        self.push("Diagnostics cleared");
                    }
                });
                let stats = composition_engine::scheduler_stats();
                ui.monospace(format!("ROI pool: active {}/{} · peak {} · in flight {} · reserved {:.1} MiB", stats.active, stats.capacity, stats.peak, stats.in_flight, stats.reserved_pixel_bytes as f64 / 1048576.0));
                ui.weak("Enable Capture OFX, then Refresh Viewer. Native render errors, input ROIs and output pixel statistics appear below.");
                ui.separator();
                eframe::egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height().max(120.0)).stick_to_bottom(true).show(ui, |ui| {
                    for line in &self.lines {
                        ui.add(eframe::egui::Label::new(eframe::egui::RichText::new(line.as_str()).monospace()).wrap());
                    }
                });
            });
        refresh_viewer
    }

    fn transcript(&self) -> String {
        format!("ComposeCraft revision: {REVISION}\n{}", self.lines.iter().map(String::as_str).collect::<Vec<_>>().join("\n"))
    }
}
