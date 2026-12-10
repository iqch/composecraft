use composecraft_automation::{render_preview_snapshot, ProjectSettings};
use composition_core::{Graph, NodeId};
use composition_engine::{clear_node_diagnostics_for_frame, node_diagnostics_for_frame, NodeExecutionStats};
use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc};
use std::time::Duration;

#[derive(Clone)]
pub struct NodeLegend {
    pub id: NodeId,
    pub name: String,
    pub color: Color32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { None, Calculate, Cancel }

#[derive(Clone, Copy, Debug, Default)]
struct FrameSample {
    milliseconds: f64,
    executions: u64,
    cache_hits: u64,
}

impl From<NodeExecutionStats> for FrameSample {
    fn from(stats: NodeExecutionStats) -> Self {
        Self { milliseconds: stats.inclusive_ns as f64 / 1_000_000.0, executions: stats.executions, cache_hits: stats.cache_hits }
    }
}

/// Sample a line where the pointer intersects it rather than selecting the
/// closest stored frame. This also works if the graph is later downsampled.
fn interpolate_segment(from_frame: i32, from: FrameSample, to_frame: i32, to: FrameSample, t: f32) -> (f32, f64) {
    let t = t.clamp(0.0, 1.0);
    (from_frame as f32 + (to_frame - from_frame) as f32 * t, from.milliseconds + (to.milliseconds - from.milliseconds) * f64::from(t))
}

fn constrained_legend_width(requested: f32, available: f32) -> f32 {
    let upper = (available - 6.0 - 140.0).max(0.0);
    requested.clamp(125.0_f32.min(upper), upper)
}

enum WorkerEvent {
    Frame { run_id: u64, frame: i32, stats: HashMap<NodeId, FrameSample> },
    Finished { run_id: u64 },
    Failed { run_id: u64, message: String },
}

pub struct PerformanceDiagnostics {
    run_id: u64,
    cancel_signal: Option<Arc<AtomicBool>>,
    sender: mpsc::Sender<WorkerEvent>,
    receiver: mpsc::Receiver<WorkerEvent>,
    samples: BTreeMap<i32, HashMap<NodeId, FrameSample>>,
    selected: HashSet<NodeId>,
    selection_initialized: bool,
    active: bool,
    finished: bool,
    last_error: Option<String>,
    target_frames: usize,
    range: Option<(i32, i32)>,
    legend_width: f32,
}

impl PerformanceDiagnostics {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self { run_id: 0, cancel_signal: None, sender, receiver, samples: BTreeMap::new(), selected: HashSet::new(), selection_initialized: false, active: false, finished: false, last_error: None, target_frames: 0, range: None, legend_width: 205.0 }
    }

    pub fn is_running(&self) -> bool { self.active }

    pub fn clear(&mut self) {
        self.cancel();
        self.samples.clear();
        self.selected.clear();
        self.selection_initialized = false;
        self.finished = false;
        self.last_error = None;
        self.range = None;
        self.target_frames = 0;
    }

    pub fn cancel(&mut self) {
        if let Some(flag) = self.cancel_signal.take() { flag.store(true, Ordering::Release); }
        self.active = false;
        self.run_id = self.run_id.wrapping_add(1);
    }

    pub fn set_error(&mut self, message: String) { self.last_error = Some(message); }

    pub fn start(&mut self, graph: Graph, settings: ProjectSettings, outputs: Vec<NodeId>, workers: usize, ctx: egui::Context) {
        self.cancel();
        let first = settings.first_frame;
        let last = settings.last_frame;
        self.range = Some((first, last));
        self.target_frames = (i64::from(last) - i64::from(first) + 1).max(0) as usize;
        self.samples.clear();
        self.last_error = None;
        self.finished = false;
        self.active = true;
        let run_id = self.run_id;
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel_signal = Some(Arc::clone(&cancel));
        let sender = self.sender.clone();
        let spawned = std::thread::Builder::new().name("composecraft-node-diagnostics".into()).spawn(move || {
            for frame in first..=last {
                if cancel.load(Ordering::Acquire) { return; }
                clear_node_diagnostics_for_frame(frame);
                for &output in &outputs {
                    if let Err(error) = render_preview_snapshot(&graph, &settings, output, frame, workers, cancel.as_ref()) {
                        if !cancel.load(Ordering::Acquire) {
                            let _ = sender.send(WorkerEvent::Failed { run_id, message: format!("Frame {frame}, Viewer {output}: {error}") });
                            ctx.request_repaint();
                        }
                        return;
                    }
                }
                if cancel.load(Ordering::Acquire) { return; }
                let stats = node_diagnostics_for_frame(frame).into_iter().filter_map(|(id, value)| (value.executions > 0).then_some((id, FrameSample::from(value)))).collect();
                if sender.send(WorkerEvent::Frame { run_id, frame, stats }).is_err() { return; }
                ctx.request_repaint();
            }
            let _ = sender.send(WorkerEvent::Finished { run_id });
            ctx.request_repaint();
        });
        if let Err(error) = spawned {
            self.active = false;
            self.cancel_signal = None;
            self.last_error = Some(format!("Cannot start diagnostics worker: {error}"));
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) -> bool {
        let was_running = self.active;
        while let Ok(event) = self.receiver.try_recv() {
            match event {
                WorkerEvent::Frame { run_id, frame, stats } if run_id == self.run_id => { self.samples.insert(frame, stats); }
                WorkerEvent::Finished { run_id } if run_id == self.run_id => { self.active = false; self.finished = true; self.cancel_signal = None; }
                WorkerEvent::Failed { run_id, message } if run_id == self.run_id => { self.active = false; self.cancel_signal = None; self.last_error = Some(message); }
                _ => {}
            }
        }
        if self.active { ctx.request_repaint_after(Duration::from_millis(75)); }
        was_running && !self.active
    }

    pub fn show(&mut self, ui: &mut egui::Ui, nodes: &[NodeLegend], first: i32, last: i32) -> Action {
        if !self.selection_initialized {
            self.selected.extend(nodes.iter().map(|node| node.id));
            self.selection_initialized = true;
        }
        let current: HashSet<NodeId> = nodes.iter().map(|node| node.id).collect();
        self.selected.retain(|node| current.contains(node));
        let mut action = Action::None;
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.active, egui::Button::new("Calculate diagnostics")).clicked() { action = Action::Calculate; }
            if self.active && ui.button("Cancel").clicked() { self.cancel(); action = Action::Cancel; }
            ui.separator();
            ui.label(format!("Frames {first}–{last}"));
            if self.active {
                ui.label(format!("Calculated: {} / {}", self.samples.len(), self.target_frames));
            } else if self.finished {
                ui.label(format!("Completed: {} frames", self.samples.len()));
            } else if !self.samples.is_empty() {
                ui.label(format!("Partial: {} frames", self.samples.len()));
            } else { ui.weak("Not calculated"); }
        });
        if let Some(error) = &self.last_error { ui.colored_label(Color32::LIGHT_RED, error); }
        let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let legend_width = constrained_legend_width(self.legend_width, area.width());
        let legend_rect = Rect::from_min_size(area.min, Vec2::new(legend_width, area.height()));
        let divider_rect = Rect::from_min_size(Pos2::new(legend_rect.right(), area.top()), Vec2::new(6.0_f32.min((area.width() - legend_width).max(0.0)), area.height()));
        let plot_rect = Rect::from_min_max(Pos2::new(divider_rect.right(), area.top()), area.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(legend_rect), |ui| {
            ui.set_clip_rect(legend_rect);
            ui.label("Nodes");
            ui.horizontal(|ui| {
                if ui.small_button("All").clicked() { self.selected.extend(current.iter().copied()); }
                if ui.small_button("None").clicked() { self.selected.clear(); }
            });
            egui::ScrollArea::vertical()
                .id_salt("profiling-node-selector")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for node in nodes {
                        ui.horizontal(|ui| {
                            ui.colored_label(node.color, "●");
                            let mut checked = self.selected.contains(&node.id);
                            if ui.checkbox(&mut checked, &node.name).changed() {
                                if checked { self.selected.insert(node.id); } else { self.selected.remove(&node.id); }
                            }
                        });
                    }
                });
        });
        let divider_response = ui.interact(divider_rect, ui.make_persistent_id("profiling-node-legend-divider"), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let divider_color = if divider_response.hovered() || divider_response.dragged() { Color32::from_gray(155) } else { Color32::from_gray(77) };
        ui.painter().line_segment([Pos2::new(divider_rect.center().x, divider_rect.top()), Pos2::new(divider_rect.center().x, divider_rect.bottom())], Stroke::new(1.0, divider_color));
        if divider_response.dragged() {
            self.legend_width = constrained_legend_width(legend_width + divider_response.drag_delta().x, area.width());
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(plot_rect), |ui| {
            ui.set_clip_rect(plot_rect);
            self.plot(ui, nodes, first, last);
        });
        action
    }

    fn plot(&self, ui: &mut egui::Ui, nodes: &[NodeLegend], first: i32, last: i32) {
        ui.vertical(|ui| {
            ui.label("Node execution time by frame · ms (all Viewer branches, summed over ROI bands)");
            // Fit the graph into the remaining dock area; never impose a minimum
            // size that forces the dock to grow beyond the user-selected split.
            let desired = ui.available_size();
            let (outer, response) = ui.allocate_exact_size(desired, Sense::hover());
            let plot = Rect::from_min_max(outer.min + Vec2::new(55.0, 16.0), outer.max - Vec2::new(20.0, 30.0));
            if plot.width() < 10.0 || plot.height() < 10.0 { return; }
            let painter = ui.painter();
            painter.rect_filled(plot, 3.0, Color32::from_gray(25));
            let max_ms = nodes.iter().filter(|node| self.selected.contains(&node.id)).flat_map(|node| self.samples.values().filter_map(|frame| frame.get(&node.id).map(|sample| sample.milliseconds))).fold(0.0_f64, f64::max).max(0.01);
            let upper = (max_ms * 1.10).max(0.1);
            let x_pos = |frame: i32| plot.left() + ((frame - first) as f32 / (last - first).max(1) as f32) * plot.width();
            let y_pos = |milliseconds: f64| plot.bottom() - ((milliseconds / upper).clamp(0.0, 1.0) as f32) * plot.height();
            for tick in 0..=4 {
                let fraction = tick as f32 / 4.0;
                let y = plot.bottom() - fraction * plot.height();
                painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0, Color32::from_gray(49)));
                painter.text(Pos2::new(plot.left() - 8.0, y), Align2::RIGHT_CENTER, format!("{:.2}", upper * fraction as f64), FontId::monospace(10.0), Color32::LIGHT_GRAY);
            }
            for tick in 0..=4 {
                let frame = first + ((i64::from(last) - i64::from(first)) * i64::from(tick) / 4) as i32;
                let x = x_pos(frame);
                painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(1.0, Color32::from_gray(40)));
                painter.text(Pos2::new(x, plot.bottom() + 8.0), Align2::CENTER_TOP, frame.to_string(), FontId::monospace(10.0), Color32::LIGHT_GRAY);
            }
            painter.text(Pos2::new(plot.center().x, outer.bottom() - 2.0), Align2::CENTER_BOTTOM, "Frame", FontId::proportional(10.0), Color32::LIGHT_GRAY);
            let pointer = if response.hovered() { ui.ctx().pointer_hover_pos() } else { None };
            let mut hover: Option<(f32, String, f32, f64, Pos2)> = None;
            for node in nodes.iter().filter(|node| self.selected.contains(&node.id)) {
                let mut previous: Option<(i32, Pos2, FrameSample)> = None;
                let mut ordered: Vec<_> = self.samples.iter().filter_map(|(&frame, values)| values.get(&node.id).map(|sample| (frame, *sample))).collect();
                ordered.sort_unstable_by_key(|(frame, _)| *frame);
                for (frame, sample) in ordered {
                    let point = Pos2::new(x_pos(frame), y_pos(sample.milliseconds));
                    if let Some((previous_frame, previous_point, previous_sample)) = previous {
                        if frame == previous_frame + 1 {
                            painter.line_segment([previous_point, point], Stroke::new(1.8, node.color));
                            if let Some(pointer) = pointer {
                                let direction = point - previous_point;
                                let t = if direction.length_sq() > 0.001 { ((pointer - previous_point).dot(direction) / direction.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
                                let projected = previous_point + direction * t;
                                let distance = pointer.distance(projected);
                                if distance <= 7.0 && hover.as_ref().is_none_or(|(other, ..)| distance < *other) {
                                    let (hover_frame, hover_ms) = interpolate_segment(previous_frame, previous_sample, frame, sample, t);
                                    hover = Some((distance, node.name.clone(), hover_frame, hover_ms, projected));
                                }
                            }
                        }
                    }
                    painter.circle_filled(point, 2.2, node.color);
                    if let Some(pointer) = pointer {
                        let dist = pointer.distance(point);
                        if dist < 9.0 && hover.as_ref().is_none_or(|(other, ..)| dist < *other) {
                            hover = Some((dist, node.name.clone(), frame as f32, sample.milliseconds, point));
                        }
                    }
                    previous = Some((frame, point, sample));
                }
            }
            if self.samples.is_empty() { painter.text(plot.center(), Align2::CENTER_CENTER, "Click Calculate diagnostics to render the timeline", FontId::proportional(13.0), Color32::LIGHT_GRAY); }
            if let Some((_, name, frame, milliseconds, point)) = hover {
                painter.circle_filled(point, 4.0, Color32::WHITE);
                // Attach to the current pointer rather than to the whole plot
                // rectangle. Hovering between samples reports the interpolated
                // value at the actual cursor position on the curve.
                response.on_hover_ui_at_pointer(|ui| {
                    ui.strong(name);
                    ui.label(format!("Frame: {frame:.2}"));
                    ui.label(format!("Execution: {milliseconds:.3} ms"));
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nanoseconds_are_frame_total_milliseconds() {
        let value = FrameSample::from(NodeExecutionStats { executions: 8, cache_hits: 3, inclusive_ns: 5_250_000 });
        assert_eq!(value.milliseconds, 5.25);
        assert_eq!(value.executions, 8);
    }

    #[test]
    fn hover_samples_the_line_at_pointer_not_nearest_frame() {
        let before = FrameSample { milliseconds: 2.0, ..Default::default() };
        let after = FrameSample { milliseconds: 10.0, ..Default::default() };
        let (frame, ms) = interpolate_segment(8, before, 9, after, 0.25);
        assert_eq!(frame, 8.25);
        assert_eq!(ms, 4.0);
    }

    #[test]
    fn legend_respects_graph_room_and_dock_width() {
        assert_eq!(constrained_legend_width(205.0, 900.0), 205.0);
        assert_eq!(constrained_legend_width(400.0, 320.0), 174.0);
        assert_eq!(constrained_legend_width(205.0, 250.0), 104.0);
        assert_eq!(constrained_legend_width(205.0, 0.0), 0.0);
    }

    #[test]
    fn diagnostics_starts_empty_and_only_explicit_start_can_create_samples() {
        let diagnostics = PerformanceDiagnostics::new();
        assert!(diagnostics.samples.is_empty());
        assert!(!diagnostics.active);
        assert!(diagnostics.range.is_none());
    }

    #[test]
    fn cancelled_old_run_cannot_write_its_results() {
        let mut diagnostics = PerformanceDiagnostics::new();
        let previous = diagnostics.run_id;
        diagnostics.cancel();
        diagnostics.sender.send(WorkerEvent::Frame { run_id: previous, frame: 1, stats: HashMap::new() }).unwrap();
        diagnostics.poll(&egui::Context::default());
        assert!(diagnostics.samples.is_empty());
    }
}
