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
}

impl PerformanceDiagnostics {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self { run_id: 0, cancel_signal: None, sender, receiver, samples: BTreeMap::new(), selected: HashSet::new(), selection_initialized: false, active: false, finished: false, last_error: None, target_frames: 0, range: None }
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
        ui.separator();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(205.0_f32.min((ui.available_width() * 0.30).max(125.0)));
                ui.label("Nodes");
                ui.horizontal(|ui| {
                    if ui.small_button("All").clicked() { self.selected.extend(current.iter().copied()); }
                    if ui.small_button("None").clicked() { self.selected.clear(); }
                });
                egui::ScrollArea::vertical().id_salt("profiling-node-selector").max_height(ui.available_height().max(90.0)).show(ui, |ui| {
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
            ui.separator();
            self.plot(ui, nodes, first, last);
        });
        action
    }

    fn plot(&self, ui: &mut egui::Ui, nodes: &[NodeLegend], first: i32, last: i32) {
        ui.vertical(|ui| {
            ui.label("Node execution time by frame · ms (all Viewer branches, summed over ROI bands)");
            let desired = Vec2::new(ui.available_width().max(180.0), ui.available_height().max(170.0));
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
            let mut hover: Option<(f32, String)> = None;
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
                                if distance <= 7.0 && hover.as_ref().is_none_or(|(other, _)| distance < *other) {
                                    let (nearest_frame, nearest) = if t < 0.5 { (previous_frame, previous_sample) } else { (frame, sample) };
                                    hover = Some((distance, format!("{} · frame {} · {:.3} ms · {} executions · {} cache hits", node.name, nearest_frame, nearest.milliseconds, nearest.executions, nearest.cache_hits)));
                                }
                            }
                        }
                    }
                    painter.circle_filled(point, 2.2, node.color);
                    if let Some(pointer) = pointer {
                        let dist = pointer.distance(point);
                        if dist < 9.0 && hover.as_ref().is_none_or(|(other, _)| dist < *other) {
                            hover = Some((dist, format!("{} · frame {} · {:.3} ms · {} executions · {} cache hits", node.name, frame, sample.milliseconds, sample.executions, sample.cache_hits)));
                        }
                    }
                    previous = Some((frame, point, sample));
                }
            }
            if self.samples.is_empty() { painter.text(plot.center(), Align2::CENTER_CENTER, "Click Calculate diagnostics to render the timeline", FontId::proportional(13.0), Color32::LIGHT_GRAY); }
            if let Some((_, text)) = hover { response.on_hover_text(text); }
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
