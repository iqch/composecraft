#![forbid(unsafe_code)]

pub mod remoting;
pub mod objects;
pub mod assets;
mod graph_clipboard;
pub mod presets;
pub mod application_settings;
use composecraft_runtime::io_pipeline;

use image::ImageFormat;
use composition_core::{Frame, Graph, NodeId, NodeOp, PreparedGraph};
#[cfg(test)]
use composition_core::BoundaryMode;
use composition_core::{OutputPort, ReferenceOrigin};

use serde::{Serialize, Deserialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use composition_engine::{ExecutionContext, PacketExecutor};
use composition_engine::pull::DirtySubscription;
use composition_node_api::{ExternalSource, RasterFormat};
use composition_io_files::FileSource;
use std::thread;
use std::time::{Duration, Instant};

const MAX_COMMAND_BYTES: usize = 128 * 1024;
const MAX_RENDER_FRAMES: u32 = 10_000;

pub use composecraft_runtime::ProjectSettings;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderState {
    Queued,
    Running,
    Completed,
    Failed,
    Paused,
}

#[derive(Clone, Debug, Serialize)]
pub struct RenderJob {
    pub id: u64,
    pub write_node: NodeId,
    pub state: RenderState,
    pub completed_frames: u32,
    pub total_frames: u32,
    pub error: Option<String>,
    pub first_frame: i32,
    pub last_frame: i32,
    pub frame_increment: u32,
    pub filename: String,
}

#[derive(Default)]
struct RenderQueue {
    jobs: Vec<RenderJob>,
    running: bool,
    next_id: u64,
}

#[derive(Clone)]
struct DocumentSnapshot {
    graph: Graph,
    settings: ProjectSettings,
    ui_state: Value,
    metadata: Value,
}

struct PreviewTask {
    cancelled: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
}

struct ActiveWritePreview {
    graph_revision: u64,
    dependency_key: String,
    writer: NodeId,
    frame: i32,
    executor: Arc<PacketExecutor>,
    prepared: Arc<PreparedGraph>,
    subscription: DirtySubscription,
    task: Option<PreviewTask>,
}


/// Host-neutral transient value transfer. The graph remains the authoritative
/// durable document. Entries are snapshots, not a second animation store.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TweakRecord {
    pub scope: Vec<NodeId>,
    pub node: NodeId,
    pub node_name: String,
    pub parameter: String,
    pub binding: String,
    pub frame: i32,
    pub time: f64,
    pub value: Value,
}

pub struct Controller {
    graph: Graph,
    settings: ProjectSettings,
    ui_state: Value,
    metadata: Value,
    queue: Arc<Mutex<RenderQueue>>,
    revision: u64,
    render_revision: u64,
    undo_stack: Vec<DocumentSnapshot>,
    redo_stack: Vec<DocumentSnapshot>,
    last_history_action: Option<String>,
    last_history_time: Option<Instant>,
    saved_fingerprint: String,
    saved_content_fingerprint: String,
    clean_new_scene_content: Option<String>,
    composition_nodes: Option<(NodeId, NodeId)>,
    write_preview: Arc<Mutex<Option<ActiveWritePreview>>>,
    preview_revision: Arc<AtomicU64>,
    writer_render_gate: Arc<Mutex<()>>,
    render_workers: usize,
    tweaks: Vec<TweakRecord>,
    tweak_generation: u64,
    tweak_operation: String,
    tweak_last_event: Vec<TweakRecord>,
}

impl Default for Controller {
    fn default() -> Self {
        let graph = Graph::new();
        let settings = ProjectSettings::default();
        let ui_state = json!({});
        let metadata = Value::Null;
        let saved_fingerprint = serde_json::to_string(&json!({ "graph": graph, "settings": settings, "ui": ui_state, "metadata": metadata })).unwrap_or_default();
        let saved_content_fingerprint = serde_json::to_string(&json!({ "graph": graph, "settings": settings, "metadata": metadata })).unwrap_or_default();
        Self { graph, settings, ui_state, metadata, queue: Arc::new(Mutex::new(RenderQueue::default())), revision: 0, render_revision: 0, undo_stack: Vec::new(), redo_stack: Vec::new(), last_history_action: None, last_history_time: None, saved_fingerprint, saved_content_fingerprint, clean_new_scene_content: None, composition_nodes: None, write_preview: Arc::new(Mutex::new(None)), preview_revision: Arc::new(AtomicU64::new(0)), writer_render_gate: Arc::new(Mutex::new(())), render_workers: default_render_workers(), tweaks: Vec::new(), tweak_generation: 0, tweak_operation: "clear".into(), tweak_last_event: Vec::new() }
    }
}

fn dependency_key_for(graph: &Graph, settings: &ProjectSettings, output: NodeId) -> String {
        if graph.has_bindings() { return serde_json::to_string(&(graph, settings, output)).unwrap_or_default(); }
        let mut pending = vec![output];
        let mut visited = HashSet::new();
        let mut nodes = Vec::new();
        while let Some(id) = pending.pop() {
            if !visited.insert(id) { continue; }
            if let Some(node) = graph.node(id) {
                let mut render_op = serde_json::to_value(&node.op).unwrap_or(Value::Null);
                if matches!(&node.op, NodeOp::Ofx { .. }) {
                    if let Some(fields) = render_op.as_object_mut() { fields.remove("controls_description"); }
                }
                nodes.push(json!({ "id": node.id, "op": render_op, "animation": node.animation, "disabled": node.disabled, "inputs": node.inputs, "input_outputs": node.input_outputs, "outputs": node.outputs, "reference": node.reference }));
                pending.extend(node.inputs.iter().flatten().copied());
            } else {
                nodes.push(json!({ "missing": id }));
            }
        }
        nodes.sort_by_key(|node| node.get("id").or_else(|| node.get("missing")).and_then(Value::as_u64).unwrap_or(0));
        serde_json::to_string(&json!({ "output": output, "settings": settings, "nodes": nodes })).unwrap_or_default()
    }

fn insert_described_ofx(graph: &mut Graph, operation: NodeOp, name: &str, after: Option<NodeId>, replace: bool) -> Result<NodeId, String> {
    if replace && after.is_none() { return Err("OFX replacement requires an after node ID".into()); }
    let mut updated = graph.clone();
    let id = if replace {
        let target = after.expect("replacement target was validated");
        updated.replace(target, operation).map_err(|error| error.to_string())?;
        target
    } else {
        let inputs = operation.input_count();
        let id = updated.add(operation, name).map_err(|error| error.to_string())?;
        if let Some(source) = after {
            updated.node(source).ok_or(format!("missing node {source}"))?;
            if inputs > 0 { updated.insert_after(source, id).map_err(|error| error.to_string())?; }
        }
        id
    };
    *graph = updated;
    Ok(id)
}

/// Application-local CPU budget; never serialized into the graph.
pub fn available_render_workers() -> usize {
    thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, 32)
}

fn default_render_workers() -> usize {
    let preference = application_settings::read().map(|values| application_settings::thread_preference(&values)).unwrap_or(0);
    if preference == 0 { available_render_workers() } else { preference.clamp(1, available_render_workers()) }
}

fn configured_executor(graph: &Graph, settings: &ProjectSettings, output: NodeId, frame: i32, context: ExecutionContext, workers: usize) -> Result<(Arc<PacketExecutor>, Arc<PreparedGraph>), String> {
    let (mut prepared, source) = io_pipeline::prepare(graph, settings, output, frame)?;
    Arc::make_mut(&mut prepared).render.workers = workers.clamp(1, available_render_workers());
    let executor = Arc::new(PacketExecutor::with_context(Arc::clone(&prepared), source, context)?);
    Ok((executor, prepared))
}

/// Detached Viewer/thumbnail render. The caller owns an immutable graph snapshot.
/// A temporary Viewer on a Writer calculates preview only, never writes a file.
pub fn render_preview_snapshot(graph: &Graph, settings: &ProjectSettings, output: NodeId, frame: i32, workers: usize, cancelled: &AtomicBool) -> Result<(Arc<Frame>, [u32; 4]), String> {
    if cancelled.load(Ordering::Acquire) { return Err("render cancelled".into()); }
    let (executor, prepared) = configured_executor(graph, settings, output, frame, ExecutionContext::Preview, workers)?;
    if let Some(writer) = io_pipeline::connected_writer(graph, output) {
        executor.preview_write_frame_at(writer, frame, cancelled)?;
    }
    if cancelled.load(Ordering::Acquire) { return Err("render cancelled".into()); }
    io_pipeline::display_with_area(executor.as_ref(), graph, output, frame, prepared.as_ref())
}

/// Read a prepared Viewer, including a live Writer preview. CORE-R18 can
/// invalidate the read when another Writer band is published; retry briefly.
pub fn display_prepared_viewer(executor: &PacketExecutor, graph: &Graph, node: NodeId, frame: i32, prepared: &PreparedGraph) -> Result<(Arc<Frame>, [u32; 4]), String> {
    for attempt in 0..3 {
        match io_pipeline::display_with_area(executor, graph, node, frame, prepared) {
            Err(error) if attempt < 2 && (error.contains("invalidated") || error.contains("render cancelled")) => continue,
            result => return result,
        }
    }
    unreachable!("Viewer retry loop always returns")
}

impl Controller {
    pub fn new() -> Self {
        Self::default()
    }


    /// Export a complete, versioned preview/commit/clear event for a remote host.
    /// Consumers must deduplicate by generation and must not save previews.
    pub fn tweak_batch(&self) -> Value {
        json!({"version":1, "generation":self.tweak_generation, "operation":self.tweak_operation,
            "document_revision":self.revision, "entries":self.tweak_last_event})
    }

    pub fn has_pending_tweaks(&self) -> bool { !self.tweaks.is_empty() }

    pub fn preview_graph(&self, frame: i32) -> Result<Graph, String> {
        let mut graph = self.graph.clone();
        for tweak in &self.tweaks {
            if tweak.frame != frame { continue; }
            if tweak.scope.is_empty() {
                graph = graph.preview_bound_tweak(tweak.node, &tweak.parameter, &tweak.value, frame)?;
            } else {
                let scoped = graph.scoped(&tweak.scope).map_err(|error| error.to_string())?;
                let scoped = scoped.preview_bound_tweak(tweak.node, &tweak.parameter, &tweak.value, frame)?;
                graph.update_container(&tweak.scope, scoped).map_err(|error| error.to_string())?;
            }
        }
        Ok(graph)
    }

    fn bump_tweak_event(&mut self, operation: &str, entries: Vec<TweakRecord>) {
        self.tweak_generation = self.tweak_generation.wrapping_add(1);
        self.tweak_operation = operation.into();
        self.tweak_last_event = entries;
        self.render_revision = self.render_revision.wrapping_add(1);
        self.preview_revision.fetch_add(1, Ordering::AcqRel);
        self.cancel_writer_preview();
    }

    fn preview_tweak(&mut self, params: &Value) -> Result<Value, String> {
        let scope: Vec<NodeId> = match params.get("scope") { Some(path) => serde_json::from_value(path.clone()).map_err(|error| error.to_string())?, None => Vec::new() };
        let node = id_param(params, "id")?;
        let parameter = string_param(params, "name")?.to_owned();
        let value = params.get("value").cloned().ok_or("tweak value is required")?;
        let frame = params.get("frame").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).ok_or("tweak frame must be i32")?;
        let time = params.get("time").and_then(Value::as_f64).filter(|t| t.is_finite()).ok_or("tweak time must be finite")?;
        let source = if scope.is_empty() { self.graph.clone() } else { self.graph.scoped(&scope).map_err(|error| error.to_string())? };
        source.preview_bound_tweak(node, &parameter, &value, frame)?;
        let target = source.node(node).ok_or("tweak node is missing")?;
        let binding = target.bindings.get(&parameter).ok_or("tweak target is not bound")?.clone();
        let record = TweakRecord { scope, node, node_name: target.name.clone(), parameter, binding, frame, time, value };
        self.tweaks.retain(|item| !(item.scope == record.scope && item.node == record.node && item.parameter == record.parameter));
        self.tweaks.push(record);
        self.bump_tweak_event("preview", self.tweaks.clone());
        Ok(self.tweak_batch())
    }

    fn commit_tweaks(&mut self) -> Result<Value, String> {
        if self.tweaks.is_empty() { return Ok(json!({"written":0})); }
        let mut next = self.graph.clone();
        let mut written = 0;
        for tweak in &self.tweaks {
            if tweak.scope.is_empty() {
                written += next.key_bound_parameter(tweak.node, &tweak.parameter, &tweak.value, tweak.time)?;
            } else {
                let mut scoped = next.scoped(&tweak.scope).map_err(|error| error.to_string())?;
                written += scoped.key_bound_parameter(tweak.node, &tweak.parameter, &tweak.value, tweak.time)?;
                next.update_container(&tweak.scope, scoped).map_err(|error| error.to_string())?;
            }
        }
        next.validate().map_err(|error| error.to_string())?;
        self.graph = next;
        let changes = std::mem::take(&mut self.tweaks);
        self.bump_tweak_event("commit", changes);
        Ok(json!({"written":written, "generation":self.tweak_generation}))
    }

    fn clear_tweaks(&mut self) -> Value {
        if !self.tweaks.is_empty() || self.tweak_operation != "clear" {
            self.tweaks.clear();
            self.bump_tweak_event("clear", Vec::new());
        }
        self.tweak_batch()
    }

    pub fn render_workers(&self) -> usize { self.render_workers }

    pub fn set_render_workers(&mut self, workers: usize) {
        let workers = workers.clamp(1, available_render_workers());
        if self.render_workers != workers {
            self.render_workers = workers;
            if !self.queue.lock().is_ok_and(|queue| queue.running) { self.cancel_writer_preview(); }
            self.preview_revision.fetch_add(1, Ordering::AcqRel);
        }
    }

    fn cancel_writer_preview(&self) {
        if let Ok(mut current) = self.write_preview.lock() {
            if let Some(task) = current.as_ref().and_then(|active| active.task.as_ref()) {
                task.cancelled.store(true, Ordering::Release);
            }
            *current = None;
        }
    }

    fn fingerprint(&self) -> String {
        serde_json::to_string(&json!({ "graph": self.graph, "settings": self.settings, "ui": self.ui_state, "metadata": self.metadata })).unwrap_or_default()
    }

    fn content_fingerprint(&self) -> String {
        serde_json::to_string(&json!({ "graph": self.graph, "settings": self.settings, "metadata": self.metadata })).unwrap_or_default()
    }

    pub fn metadata(&self) -> &Value {
        &self.metadata
    }

    pub fn is_dirty(&self) -> bool {
        if self.is_new_scene_without_edits() || self.is_pristine_empty_scene() {
            return false;
        }
        self.fingerprint() != self.saved_fingerprint
    }

    pub fn is_pristine_empty_scene(&self) -> bool {
        if !self.metadata.is_null() { return false; }
        let [node] = self.graph.nodes() else { return false; };
        let default_settings = ProjectSettings::default();
        matches!(&node.op, NodeOp::Viewer)
            && node.name == "Viewer"
            && node.description.is_empty()
            && node.color.is_none()
            && !node.disabled
            && node.inputs.iter().all(Option::is_none)
            && self.settings.width == default_settings.width
            && self.settings.height == default_settings.height
            && self.settings.first_frame == default_settings.first_frame
            && self.settings.last_frame == default_settings.last_frame
            && self.settings.frame_rate == default_settings.frame_rate
    }

    /// A newly created scene remains pristine through automatic GUI relayouts.
    /// Only graph/settings changes invalidate the original scene baseline.
    pub fn is_new_scene_without_edits(&self) -> bool {
        self.clean_new_scene_content.as_ref().is_some_and(|fingerprint| *fingerprint == self.content_fingerprint())
    }

    pub fn accept_loaded_layout_baseline(&mut self) {
        if self.content_fingerprint() == self.saved_content_fingerprint {
            self.saved_fingerprint = self.fingerprint();
        }
    }

    pub fn accept_new_project_baseline(&mut self) {
        if self.graph.nodes().len() == 1 && matches!(self.graph.nodes()[0].op, NodeOp::Viewer) && self.graph.nodes()[0].inputs.first().and_then(|source| *source).is_none() {
            self.saved_fingerprint = self.fingerprint();
        }
    }

    pub fn activate_composition(&mut self, incoming: Value) -> Result<Value, String> {
        let mut graph = if incoming.get("nodes").and_then(Value::as_array).is_some_and(Vec::is_empty) {
            Graph::new()
        } else {
            serde_json::from_value::<Graph>(incoming).map_err(|error| format!("invalid Composition graph: {error}"))?
        };
        graph.validate().map_err(|error| error.to_string())?;
        let reader = match graph.nodes().iter().find(|node| node.name == "PHC_LAYER" && matches!(node.op, NodeOp::Read { .. } | NodeOp::ImageInput | NodeOp::ExternalSource { .. })) {
            Some(node) => node.id,
            None => graph.add(NodeOp::ExternalSource { excluded: Vec::new() }, "PHC_LAYER").map_err(|error| error.to_string())?,
        };
        let writer = match graph.nodes().iter().find(|node| node.name == "PHC_RESULT" && matches!(node.op, NodeOp::Write { .. })) {
            Some(node) => node.id,
            None => graph.add(NodeOp::Write { filename: "".into(), first_frame: 1, last_frame: 1, frame_increment: 1, format: None, force_resolution: true, roi_rows: 16, delay: 0 , border: composition_core::FitBorderMode::Color, interpolation: composition_core::InterpolationMode::Bilinear , renderable: false }, "PHC_RESULT").map_err(|error| error.to_string())?,
        };
        if graph.node(writer).is_some_and(|node| node.inputs[0].is_none()) {
            graph.connect(reader, writer, 0).map_err(|error| error.to_string())?;
        }
        let viewer = match graph.nodes().iter().find(|node| matches!(node.op, NodeOp::Viewer)) {
            Some(node) => node.id,
            None => graph.add(NodeOp::Viewer, "Viewer1").map_err(|error| error.to_string())?,
        };
        graph.connect(writer, viewer, 0).map_err(|error| error.to_string())?;
        graph.validate().map_err(|error| error.to_string())?;
        self.cancel_writer_preview();
        self.graph = graph;
        self.composition_nodes = Some((reader, writer));
        self.ui_state = json!({});
        self.metadata = Value::Null;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.revision = self.revision.wrapping_add(1);
        self.render_revision = self.render_revision.wrapping_add(1);
        self.saved_fingerprint = self.fingerprint();
        self.clean_new_scene_content = None;
        Ok(json!({ "reader": reader, "writer": writer, "viewer": viewer }))
    }

    pub fn composition_nodes(&self) -> Option<(NodeId, NodeId)> {
        self.composition_nodes
    }

    fn import_reference(&mut self, path: &str, namespace: &str) -> Result<Value, String> {
        if namespace.is_empty() || namespace.len() > 80 || !namespace.chars().all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-') {
            return Err("namespace must contain 1..80 alphanumeric, underscore or hyphen characters".into());
        }
        let absolute = fs::canonicalize(path).map_err(|error| format!("cannot locate reference {path}: {error}"))?.to_string_lossy().to_string();
        if self.graph.nodes().iter().any(|node| node.reference.as_ref().is_some_and(|reference| reference.namespace == namespace)) {
            return Err(format!("reference namespace {namespace} already exists"));
        }
        let external = Self::read_reference_graph(&absolute)?;
        let mut candidate = self.graph.clone();
        let mut mappings = HashMap::new();
        for node in external.nodes() {
            let id = candidate.add(node.op.clone(), format!("{}:{namespace}", node.name)).map_err(|error| error.to_string())?;
            candidate.set_style(id, node.description.clone(), node.color).map_err(|error| error.to_string())?;
            candidate.set_outputs(id, node.outputs.clone()).map_err(|error| error.to_string())?;
            candidate.assign_reference(id, ReferenceOrigin { path: absolute.clone(), namespace: namespace.into(), source_node_id: node.id }).map_err(|error| error.to_string())?;
            mappings.insert(node.id, id);
        }
        for node in external.nodes() {
            let target = mappings[&node.id];
            for (input, source) in node.inputs.iter().enumerate() {
                if let Some(mapped) = source.and_then(|old| mappings.get(&old).copied()) {
                    candidate.connect_output(mapped, node.input_outputs.get(input).copied().unwrap_or(0), target, input).map_err(|error| error.to_string())?;
                }
            }
        }
        candidate.validate().map_err(|error| error.to_string())?;
        self.graph = candidate;
        Ok(json!({ "namespace": namespace, "path": absolute, "imported": mappings.len(), "ids": mappings }))
    }

    fn read_reference_graph(path: &str) -> Result<Graph, String> {
        let file = fs::metadata(path).map_err(|error| error.to_string())?;
        if file.len() > 32 * 1024 * 1024 { return Err("reference document is too large".into()); }
        let data: Value = serde_json::from_slice(&fs::read(path).map_err(|error| error.to_string())?).map_err(|error| error.to_string())?;
        let graph: Graph = serde_json::from_value(data.get("graph").cloned().unwrap_or(data)).map_err(|error| error.to_string())?;
        graph.validate().map_err(|error| error.to_string())?;
        Ok(graph)
    }

    fn refresh_references(&mut self) -> Result<usize, String> {
        let snapshot = self.graph.clone();
        let mut cache: HashMap<String, Option<Graph>> = HashMap::new();
        let mut missing = 0;
        for node in snapshot.nodes() {
            let Some(origin) = node.reference.as_ref() else { continue };
            let source_graph = cache.entry(origin.path.clone()).or_insert_with(|| Self::read_reference_graph(&origin.path).ok());
            if let Some(source_node) = source_graph.as_ref().and_then(|graph| graph.node(origin.source_node_id)) {
                self.graph.restore_missing_reference(node.id, source_node.op.clone()).map_err(|error| error.to_string())?;
            } else {
                self.graph.mark_missing_reference(node.id).map_err(|error| error.to_string())?;
                missing += 1;
            }
        }
        self.graph.validate().map_err(|error| error.to_string())?;
        Ok(missing)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn graph_render_revision(&self) -> u64 {
        self.render_revision
    }

    pub fn output_dependency_key(&self, output: NodeId) -> String {
        dependency_key_for(&self.graph, &self.settings, output)
    }

    pub fn transient_output_dependency_key(&self, graph: &Graph, output: NodeId) -> String {
        dependency_key_for(graph, &self.settings, output)
    }

    pub fn viewer_has_writer_preview_data(&self, output: NodeId, frame: i32) -> bool {
        let Some(writer) = io_pipeline::connected_writer(&self.graph, output) else { return true };
        self.write_preview.lock().ok().and_then(|active| active.as_ref().map(|preview| {
            preview.writer == writer && preview.frame == frame && preview.dependency_key == self.output_dependency_key(writer) && preview.executor.has_writer_preview_data(writer, frame)
        })).unwrap_or(false)
    }

    pub fn viewer_writer_preview_completed(&self, output: NodeId, frame: i32) -> bool {
        let Some(writer) = io_pipeline::connected_writer(&self.graph, output) else { return false; };
        self.write_preview.lock().is_ok_and(|active| active.as_ref().is_some_and(|preview| {
            preview.writer == writer && preview.frame == frame && preview.dependency_key == self.output_dependency_key(writer)
                && preview.task.as_ref().is_some_and(|task| !task.running.load(Ordering::Acquire)
                    && task.error.lock().is_ok_and(|error| error.is_none()))
        }))
    }

    pub fn output_preview_revision(&self, output: NodeId) -> u64 {
        self.render_revision();
        let writer = io_pipeline::connected_writer(&self.graph, output);
        self.write_preview.lock().ok().and_then(|active| active.as_ref().and_then(|preview| {
            (writer == Some(preview.writer) && preview.dependency_key == self.output_dependency_key(preview.writer)).then(|| self.preview_revision.load(Ordering::Acquire))
        })).unwrap_or(0)
    }

    pub fn render_revision(&self) -> u64 {
        if let Ok(active) = self.write_preview.lock() {
            if let Some(active) = active.as_ref().filter(|active| active.graph_revision == self.render_revision || active.dependency_key == self.output_dependency_key(active.writer)) {
                while active.subscription.try_recv().is_ok() {
                    self.preview_revision.fetch_add(1, Ordering::AcqRel);
                }
            }
        }
        self.render_revision.wrapping_add(self.preview_revision.load(Ordering::Acquire))
    }

    pub fn ui_state(&self) -> &Value {
        &self.ui_state
    }

    pub fn attach_effect_boundaries(&mut self) -> Result<(), String> {
        let reader = self.graph.nodes().iter().find(|node| node.name == "AC_LAYER" && matches!(node.op, NodeOp::Read { .. } | NodeOp::ImageInput | NodeOp::ExternalSource { .. })).ok_or("AC_LAYER Reader is missing")?.id;
        let writer = self.graph.nodes().iter().find(|node| node.name == "AC_RESULT" && matches!(node.op, NodeOp::Write { .. } | NodeOp::Output)).ok_or("AC_RESULT Writer is missing")?.id;
        self.composition_nodes = Some((reader, writer));
        Ok(())
    }

    pub fn graph(&self) -> &Graph { &self.graph }

    pub fn scoped_graph(&self, path: &[NodeId]) -> Result<Graph, String> {
        self.graph.scoped(path).map_err(|error| error.to_string())
    }

    pub fn settings(&self) -> &ProjectSettings {
        &self.settings
    }

    pub fn prepare_frame_viewer(&self, node: NodeId, frame: i32) -> Result<(Arc<PacketExecutor>, Arc<PreparedGraph>), String> {
        let writer = io_pipeline::connected_writer(&self.graph, node);
            let current = self.write_preview.lock().ok().and_then(|value| value.as_ref().and_then(|active| {
                if active.dependency_key == self.output_dependency_key(active.writer) && active.frame == frame && writer == Some(active.writer) {
                    let error = active.task.as_ref().and_then(|task| task.error.lock().ok().and_then(|message| message.clone()));
                    Some((Arc::clone(&active.executor), Arc::clone(&active.prepared), error))
                } else { None }
            }));
            let (executor, prepared) = if let Some((executor, prepared, error)) = current {
                if let Some(error) = error { return Err(format!("Writer preview: {error}")); }
                (executor, prepared)
            } else {
                let (executor, prepared) = configured_executor(&self.graph, &self.settings, node, frame, ExecutionContext::Preview, self.render_workers)?;
                if let Some(writer) = writer {
                    let subscription = self.graph.nodes().iter().find(|candidate| {
                        matches!(candidate.op, NodeOp::Viewer) && candidate.inputs.first().copied().flatten() == Some(writer)
                    }).map(|viewer| executor.subscribe_viewer(viewer.id)).unwrap_or_else(|| executor.subscribe_output(writer, 0))?;
                    let cancelled = Arc::new(AtomicBool::new(false));
                    let running = Arc::new(AtomicBool::new(true));
                    let error = Arc::new(Mutex::new(None));
                    let task = PreviewTask { cancelled: Arc::clone(&cancelled), running: Arc::clone(&running), error: Arc::clone(&error) };
                    if let Ok(mut active) = self.write_preview.lock() {
                        if let Some(previous) = active.as_ref().and_then(|previous| previous.task.as_ref()) {
                            previous.cancelled.store(true, Ordering::Release);
                        }
                        *active = Some(ActiveWritePreview { graph_revision: self.render_revision, dependency_key: self.output_dependency_key(writer), writer, frame, executor: Arc::clone(&executor), prepared: Arc::clone(&prepared), subscription, task: Some(task) });
                    }
                    let worker = Arc::clone(&executor);
                    let preview_revision = Arc::clone(&self.preview_revision);
                    let writer_render_gate = Arc::clone(&self.writer_render_gate);
                    thread::spawn(move || {
                        let _serial = writer_render_gate.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                        if !cancelled.load(Ordering::Acquire) {
                            if std::env::var("COMPOSECRAFT_NODE_DIAGNOSTICS").is_ok_and(|value| value.eq_ignore_ascii_case("ON")) {
                                composition_engine::clear_node_diagnostics_for_frame(frame);
                            }
                            if let Err(message) = worker.preview_write_frame_at(writer, frame, cancelled.as_ref()) {
                                if !cancelled.load(Ordering::Acquire) {
                                    if let Ok(mut current_error) = error.lock() { *current_error = Some(message); }
                                }
                            }
                        }
                        running.store(false, Ordering::Release);
                        preview_revision.fetch_add(1, Ordering::AcqRel);
                    });
                }
                (executor, prepared)
            };
            Ok((executor, prepared))
    }

    pub fn render_frame_with_area(&self, node: NodeId, frame: i32) -> Result<(Arc<Frame>, [u32; 4]), String> {
        let (executor, prepared) = self.prepare_frame_viewer(node, frame)?;
        display_prepared_viewer(executor.as_ref(), &self.graph, node, frame, prepared.as_ref())
    }

    pub fn render_frame(&self, node: NodeId, frame: i32) -> Result<Arc<Frame>, String> {
        self.render_frame_with_area(node, frame).map(|(frame, _)| frame)
    }

    pub fn render_transient_viewer_with_area(&self, graph: &Graph, viewer: NodeId, frame: i32) -> Result<(Arc<Frame>, [u32; 4]), String> {
        if !graph.node(viewer).is_some_and(|node| matches!(node.op, NodeOp::Viewer)) {
            return Err(format!("temporary viewer {viewer} is missing"));
        }
        render_preview_snapshot(graph, &self.settings, viewer, frame, self.render_workers, &AtomicBool::new(false))
    }

    pub fn render_transient_viewer(&self, graph: &Graph, viewer: NodeId, frame: i32) -> Result<Arc<Frame>, String> {
        self.render_transient_viewer_with_area(graph, viewer, frame).map(|(frame, _)| frame)
    }

    pub fn transient_data(&self, graph: &Graph, node: NodeId, port: usize, frame: i32) -> Result<Arc<composition_node_api::Packet>, String> {
        let direct_geometry = port == 1 && graph.node(node).is_some_and(|n| !n.disabled && matches!(&n.op, NodeOp::PolyCurve { .. } | NodeOp::SdfMeta { .. }));
        let executor = if direct_geometry { io_pipeline::data_executor(graph, &self.settings, node, frame, ExecutionContext::Preview)? } else { configured_executor(graph, &self.settings, node, frame, ExecutionContext::Preview, self.render_workers)?.0 };
        executor.request_data_frame(node, port, frame)
    }

    pub fn transient_crop_bounds(&self, graph: &Graph, node: NodeId, frame: i32) -> Result<Option<[u32; 4]>, String> {
        let (executor, prepared) = configured_executor(graph, &self.settings, node, frame, ExecutionContext::Preview, self.render_workers)?;
        let region = composition_node_api::Region { x: 0, y: 0, width: prepared.render.width, height: prepared.render.height };
        let packet = executor.request_frame(node, 0, frame, region)?;
        Ok(packet.raster_info().and_then(|info| info.crop_bounds))
    }

    pub fn transient_node_frame(&self, graph: &Graph, node: NodeId, frame: i32) -> Result<Arc<Frame>, String> {
        let (executor, prepared) = configured_executor(graph, &self.settings, node, frame, ExecutionContext::Preview, self.render_workers)?;
        io_pipeline::display(executor.as_ref(), graph, node, frame, prepared.as_ref())
    }

    pub fn raster_dimensions(&self, node: NodeId, frame: i32) -> Result<[u32; 2], String> {
        self.transient_raster_dimensions(&self.graph, node, frame)
    }

    pub fn transient_raster_dimensions(&self, graph: &Graph, node: NodeId, frame: i32) -> Result<[u32; 2], String> {
        io_pipeline::raster_dimensions(graph, &self.settings, node, frame)
    }

    pub fn reader_raster_format(&self, node: NodeId) -> Result<Option<RasterFormat>, String> {
        let source = FileSource::new(Arc::new(self.graph.clone()));
        source.describe_raster(node)
    }

    pub fn render_running(&self) -> bool {
        if self.queue.lock().is_ok_and(|queue| queue.running) { return true; }
        self.write_preview.lock().is_ok_and(|active| active.as_ref().is_some_and(|preview| {
            preview.dependency_key == self.output_dependency_key(preview.writer) && preview.task.as_ref().is_some_and(|task| task.running.load(Ordering::Acquire))
        }))
    }

    fn document_snapshot(&self) -> DocumentSnapshot {
        DocumentSnapshot { graph: self.graph.clone(), settings: self.settings.clone(), ui_state: self.ui_state.clone(), metadata: self.metadata.clone() }
    }

    fn restore_snapshot(&mut self, snapshot: DocumentSnapshot) {
        self.graph = snapshot.graph;
        self.settings = snapshot.settings;
        self.ui_state = snapshot.ui_state;
        self.metadata = snapshot.metadata;
        let preview_is_stale = self.write_preview.lock().ok().and_then(|active| active.as_ref().map(|preview| preview.dependency_key != self.output_dependency_key(preview.writer))).unwrap_or(false);
        if preview_is_stale { self.cancel_writer_preview(); }
        self.revision = self.revision.wrapping_add(1);
        self.render_revision = self.render_revision.wrapping_add(1);
    }

    pub fn execute(&mut self, method: &str, params: &Value) -> Result<Value, String> {
        if method == "tweak.export" { return Ok(self.tweak_batch()); }
        if method == "tweak.preview" { return self.preview_tweak(params); }
        if method == "tweak.clear" { return Ok(self.clear_tweaks()); }
        if method.starts_with("object.") { return objects::call(self, method, params); }
        if let Some((reader, writer)) = self.composition_nodes {
            if matches!(method, "project.new" | "project.load" | "graph.reset" | "graph.demo" | "graph.import") {
                return Err("Protected PhotoCraft Composition cannot replace the entire graph".into());
            }
            if matches!(method, "graph.remove" | "graph.set_op" | "graph.replace" | "graph.rename" | "graph.bypass" | "graph.detach" | "graph.outputs.set") && params.get("id").and_then(Value::as_u64).is_some_and(|id| id == reader || id == writer) {
                return Err("PhotoCraft Reader and Writer are protected from this operation".into());
            }
            if method == "graph.disconnect" && params.get("to").and_then(Value::as_u64) == Some(writer) && params.get("input").and_then(Value::as_u64) == Some(0) {
                return Err("PhotoCraft Writer must remain connected; reconnect it instead".into());
            }
            if method == "graph.remove_many" && params.get("ids").and_then(Value::as_array).is_some_and(|ids| ids.iter().any(|id| id.as_u64().is_some_and(|id| id == reader || id == writer))) {
                return Err("PhotoCraft Reader and Writer are protected from removal".into());
            }
        }
        if method == "project.ui.sync" {
            if self.ui_state != *params {
                self.ui_state = params.clone();
                self.revision = self.revision.wrapping_add(1);
            }
            return Ok(json!({ "ok": true }));
        }
        if method == "project.is_dirty" { return Ok(json!({ "dirty": self.is_dirty() })); }
        if method == "project.history" {
            return Ok(json!({ "undo": self.undo_stack.len(), "redo": self.redo_stack.len() }));
        }
        if method == "project.undo" {
            let previous = self.undo_stack.pop().ok_or("nothing to undo")?;
            let current = self.document_snapshot();
            self.redo_stack.push(current);
            self.restore_snapshot(previous);
            self.clear_tweaks();
            self.last_history_action = None;
            return Ok(json!({ "ok": true }));
        }
        if method == "project.redo" {
            let next = self.redo_stack.pop().ok_or("nothing to redo")?;
            let current = self.document_snapshot();
            self.undo_stack.push(current);
            self.restore_snapshot(next);
            self.clear_tweaks();
            self.last_history_action = None;
            return Ok(json!({ "ok": true }));
        }
        let track_ui = method == "project.ui.set" && self.ui_state.as_object().is_some_and(|fields| !fields.is_empty());
        let mutating = matches!(method, "project.metadata.set" | "project.metadata.delete" | "project.metadata.clear" | "project.metadata.replace" | "project.metadata.update" | "graph.scope.execute" | "project.new" | "project.load" | "project.configure" | "project.reference.import" | "project.reference.refresh" | "ofx.add" | "ofx.parameter.set" | "node.parameter.set" | "node.keyframe.set" | "preset.apply" | "tweak.commit") || track_ui || method.starts_with("graph.") && method != "graph.export";
        if method == "project.ui.set" && params == &self.ui_state { return Ok(json!({ "ok": true })); }
        let before = mutating.then(|| self.document_snapshot());
        let render_before_command = self.render_revision;
        let result = self.execute_inner(method, params);
        if result.is_ok() {
            if let Some(previous) = before {
                let changed = serde_json::to_value(&previous.graph).ok() != serde_json::to_value(&self.graph).ok() || serde_json::to_value(&previous.settings).ok() != serde_json::to_value(&self.settings).ok() || previous.ui_state != self.ui_state || previous.metadata != self.metadata;
                if changed {
                    let now = Instant::now();
                    let history_key = if matches!(method, "graph.rename" | "graph.style" | "graph.set_op") { format!("{method}:{}", params.get("id").and_then(Value::as_u64).unwrap_or_default()) } else { method.to_owned() };
                    let coalesce = matches!(method, "graph.rename" | "graph.style" | "graph.set_op" | "project.ui.set") && self.last_history_action.as_deref() == Some(history_key.as_str()) && self.last_history_time.is_some_and(|time| now.duration_since(time).as_millis() < 350);
                    let layout_only = if method == "graph.set_op" {
                        params.get("id").and_then(Value::as_u64).is_some_and(|id| {
                            match (previous.graph.node(id), self.graph.node(id)) {
                                (Some(before), Some(after)) => {
                                    let mut previous = before.op.clone();
                                    let mut current = after.op.clone();
                                    if let (NodeOp::Ofx { controls_description: left, .. }, NodeOp::Ofx { controls_description: right, .. }) = (&mut previous, &mut current) {
                                        let different = left != right;
                                        left.clear();
                                        right.clear();
                                        different && previous == current
                                    } else { false }
                                }
                                _ => false,
                            }
                        })
                    } else { false };
                    if !coalesce {
                        if self.undo_stack.len() >= 128 { self.undo_stack.remove(0); }
                        self.undo_stack.push(previous);
                    }
                    self.redo_stack.clear();
                    self.last_history_action = Some(history_key);
                    self.last_history_time = Some(now);
                    self.revision = self.revision.wrapping_add(1);
                    if !layout_only && (!matches!(method, "project.ui.set" | "project.metadata.set" | "project.metadata.delete" | "project.metadata.clear" | "project.metadata.replace" | "project.metadata.update" | "graph.rename" | "graph.style") || method == "graph.rename" && self.graph.has_bindings()) {
                        self.render_revision = self.render_revision.wrapping_add(1);
                    }
                }
            }
        }
        if result.is_ok() && self.render_revision != render_before_command {
            let preview_is_stale = self.write_preview.lock().ok().and_then(|active| active.as_ref().map(|preview| preview.dependency_key != self.output_dependency_key(preview.writer))).unwrap_or(false);
            if preview_is_stale { self.cancel_writer_preview(); }
        }
        if result.is_ok() && matches!(method, "project.load" | "project.new" | "graph.reset" | "graph.import" | "graph.remove" | "graph.remove_many" | "graph.paste" | "graph.replace" | "graph.binding.set") { self.clear_tweaks(); }
        if result.is_ok() && matches!(method, "project.save" | "project.load" | "project.new") {
            self.saved_fingerprint = self.fingerprint();
            self.saved_content_fingerprint = self.content_fingerprint();
            self.clean_new_scene_content = if method == "project.new" { Some(self.content_fingerprint()) } else { None };
        }
        result
    }

    fn execute_inner(&mut self, method: &str, params: &Value) -> Result<Value, String> {
        match method {
            "graph.scope.snapshot" => {
                let path: Vec<NodeId> = serde_json::from_value(params.get("path").cloned().ok_or("scope path is required")?).map_err(|error| error.to_string())?;
                serde_json::to_value(self.graph.scoped(&path).map_err(|error| error.to_string())?).map_err(|error| error.to_string())
            }
            "graph.scope.execute" => {
                let path: Vec<NodeId> = serde_json::from_value(params.get("path").cloned().ok_or("scope path is required")?).map_err(|error| error.to_string())?;
                if path.is_empty() { return Err("scope must identify a container".into()); }
                let method = params.get("method").and_then(Value::as_str).ok_or("scoped command method is required")?;
                if !(method.starts_with("graph.") && !matches!(method, "graph.reset" | "graph.demo" | "graph.import" | "graph.export" | "graph.scope.execute" | "graph.scope.snapshot") || matches!(method, "ofx.add" | "ofx.parameter.set" | "node.parameter.set" | "node.keyframe.set" | "preset.list" | "preset.suggest" | "preset.apply" | "preset.save")) {
                    return Err(format!("scoped method {method} is not permitted"));
                }
                let parameters = params.get("params").cloned().unwrap_or(Value::Null);
                let nested = self.graph.scoped(&path).map_err(|error| error.to_string())?;
                let parent = std::mem::replace(&mut self.graph, nested);
                let result = self.execute_inner(method, &parameters);
                let updated = std::mem::replace(&mut self.graph, parent);
                if result.is_ok() { self.graph.update_container(&path, updated).map_err(|error| error.to_string())?; }
                result
            }
            "graph.container.resize" => {
                let id = id_param(params, "id")?;
                let inputs = index_param(params, "inputs")?;
                let outputs = index_param(params, "outputs")?;
                if inputs > 64 || outputs == 0 || outputs > 64 { return Err("Container requires 0..64 inputs and 1..64 outputs".into()); }
                let mut inner = self.graph.scoped(&[id]).map_err(|error| error.to_string())?;
                let old_inputs: Vec<_> = inner.nodes().iter().filter_map(|node| match node.op { NodeOp::ContainerInput { index } => Some((index, node.id)), _ => None }).collect();
                let old_outputs: Vec<_> = inner.nodes().iter().filter_map(|node| match node.op { NodeOp::ContainerOutput { index } => Some((index, node.id)), _ => None }).collect();
                for (_, node) in old_inputs.iter().filter(|(index, _)| *index >= inputs) { inner.remove(*node).map_err(|error| error.to_string())?; }
                for (_, node) in old_outputs.iter().filter(|(index, _)| *index >= outputs) { inner.remove(*node).map_err(|error| error.to_string())?; }
                for index in old_inputs.len()..inputs { inner.add(NodeOp::ContainerInput { index }, format!("Input {}", index + 1)).map_err(|error| error.to_string())?; }
                for index in old_outputs.len()..outputs { inner.add(NodeOp::ContainerOutput { index }, format!("Output {}", index + 1)).map_err(|error| error.to_string())?; }
                self.graph.update_container(&[id], inner).map_err(|error| error.to_string())?;
                Ok(json!({ "ok": true, "inputs": inputs, "outputs": outputs }))
            }
            "engine.commands" => Ok(json!({ "commands": [
                "engine.commands", "engine.execute", "object.document", "object.node", "object.node.set", "document.inspect", "project.settings", "project.configure", "project.new", "project.save", "project.load", "project.metadata.get", "project.metadata.set", "project.metadata.delete", "project.metadata.clear", "project.metadata.replace", "project.metadata.update", "project.undo", "project.redo", "project.history", "project.is_dirty", "project.reference.import", "project.reference.refresh",
                "tweak.preview", "tweak.export", "tweak.clear", "tweak.commit", "graph.context.set", "graph.binding.set", "graph.curve.keys.set", "graph.scope.snapshot", "graph.scope.execute", "graph.container.resize", "graph.reset", "graph.demo", "graph.add", "graph.add_after", "graph.add_connected_viewer", "graph.remove", "graph.remove_many", "graph.paste", "graph.set_op", "graph.rename",
                "ofx.scan", "ofx.describe", "ofx.add", "ofx.parameter.set", "node.parameter.set", "node.keyframe.set", "preset.list", "preset.suggest", "preset.save", "preset.apply", "graph.connect", "graph.disconnect", "graph.splice", "graph.insert_after", "graph.detach", "graph.style", "graph.bypass", "graph.duplicate", "graph.replace", "graph.outputs.set", "graph.export", "graph.import", "project.ui.get", "project.ui.set",
                "render.pixel", "render.inspect", "render.enqueue", "render.jobs", "render.start", "render.execute", "render.remove", "render.retry", "render.pause", "render.resume", "render.clear_completed"
            ] })),
            "engine.execute" => {
                let command = string_param(params, "command")?;
                if command == "engine.execute" { return Err("recursive engine.execute is not supported".into()); }
                self.execute(command, params.get("params").unwrap_or(&Value::Null))
            }
            "document.inspect" => Ok(json!({ "graph_version": self.graph.version, "node_count": self.graph.nodes().len(), "nodes": self.graph.nodes(), "settings": self.settings, "metadata": self.metadata })),
            "project.metadata.get" => {
                if let Some(key) = params.get("key").and_then(Value::as_str) {
                    Ok(self.metadata.get(key).cloned().unwrap_or(Value::Null))
                } else if params.is_null() || params.as_object().is_some_and(|value| value.is_empty()) {
                    Ok(if self.metadata.is_null() { json!({}) } else { self.metadata.clone() })
                } else { Err("metadata get requires a string key or no parameters".into()) }
            }
            "project.metadata.set" => {
                let key = string_param(params, "key")?;
                let value = params.get("value").cloned().ok_or("metadata value is required")?;
                let mut metadata = if self.metadata.is_null() { json!({}) } else { self.metadata.clone() };
                let entries = metadata.as_object_mut().ok_or("metadata must be a JSON object for keyed updates")?;
                entries.insert(key.to_owned(), value.clone());
                if metadata.to_string().len() > 8 * 1024 * 1024 { return Err("Metadata too large".into()); }
                self.metadata = metadata;
                Ok(value)
            }
            "project.metadata.delete" => {
                let key = string_param(params, "key")?;
                let entries = self.metadata.as_object_mut();
                Ok(json!({"removed": entries.is_some_and(|entries| entries.remove(key).is_some())}))
            }
            "project.metadata.clear" => {
                let removed = self.metadata.as_object().map_or(0, |entries| entries.len());
                self.metadata = Value::Null;
                Ok(json!({"removed": removed}))
            }
            "project.metadata.replace" => {
                if params.to_string().len() > 8 * 1024 * 1024 { return Err("Metadata too large".into()); }
                self.metadata = params.clone();
                Ok(if self.metadata.is_null() { json!({}) } else { self.metadata.clone() })
            }
            "project.metadata.update" => {
                let values = params.as_object().ok_or("Metadata update requires dictionaries")?;
                let mut metadata = if self.metadata.is_null() { json!({}) } else { self.metadata.clone() };
                let entries = metadata.as_object_mut().ok_or("Metadata update requires dictionaries")?;
                entries.extend(values.iter().map(|(key, value)| (key.clone(), value.clone())));
                if metadata.to_string().len() > 8 * 1024 * 1024 { return Err("Metadata too large".into()); }
                self.metadata = metadata;
                Ok(self.metadata.clone())
            }
            "project.settings" => Ok(json!(self.settings)),
            "project.configure" => {
                let settings: ProjectSettings = serde_json::from_value(params.clone()).map_err(|e| e.to_string())?;
                settings.validate()?;
                self.settings = settings;
                Ok(json!({ "ok": true }))
            }
            "project.new" => {
                self.graph = Graph::new();
                self.settings = ProjectSettings::default();
                self.ui_state = json!({});
                self.metadata = Value::Null;
                let viewer = self.graph.add(NodeOp::Viewer, "Viewer").map_err(|e| e.to_string())?;
                Ok(json!({ "viewer": viewer }))
            }
            "project.save" => {
                let path = string_param(params, "path")?;
                let document = json!({ "version": 1, "settings": self.settings, "graph": self.graph, "ui": self.ui_state, "user_metadata": self.metadata });
                fs::write(path, serde_json::to_vec_pretty(&document).map_err(|e| e.to_string())?).map_err(|e| format!("cannot write {path}: {e}"))?;
                Ok(json!({ "path": path }))
            }
            "project.load" => {
                let path = string_param(params, "path")?;
                let document: Value = serde_json::from_slice(&fs::read(path).map_err(|e| format!("cannot open {path}: {e}"))?).map_err(|e| e.to_string())?;
                let settings: ProjectSettings = serde_json::from_value(document.get("settings").cloned().ok_or("missing settings")?).map_err(|e| e.to_string())?;
                let graph: Graph = serde_json::from_value(document.get("graph").cloned().ok_or("missing graph")?).map_err(|e| e.to_string())?;
                let metadata = document.get("user_metadata").cloned().unwrap_or(Value::Null);
                settings.validate()?;
                graph.validate().map_err(|e| e.to_string())?;
                self.graph = graph;
                self.settings = settings;
                self.ui_state = document.get("ui").cloned().unwrap_or_else(|| json!({}));
                self.metadata = metadata;
                let missing = self.refresh_references()?;
                Ok(json!({ "path": path, "node_count": self.graph.nodes().len(), "missing_references": missing }))
            }
            "project.reference.import" => self.import_reference(string_param(params, "path")?, string_param(params, "namespace")?),
            "project.reference.refresh" => Ok(json!({ "missing": self.refresh_references()? })),
            "project.ui.get" => Ok(self.ui_state.clone()),
            "project.ui.set" => { self.ui_state = params.clone(); Ok(json!({ "ok": true })) }
            "ofx.scan" => serde_json::to_value(composecraft_ofx::scan()).map_err(|error| error.to_string()),
            "ofx.describe" => {
                let path = std::path::Path::new(string_param(params, "path")?);
                let identifier = string_param(params, "identifier")?;
                let definitions = composecraft_ofx::describe(path, identifier)?;
                serde_json::to_value(definitions).map_err(|error| error.to_string())
            }
            "preset.list" => {
                let id = id_param(params, "id")?;
                let node = self.graph.node(id).ok_or("node not found")?;
                Ok(presets::list_for(node))
            }
            "preset.suggest" => {
                let id = id_param(params, "id")?;
                let name = string_param(params, "name")?;
                let node = self.graph.node(id).ok_or("node not found")?;
                Ok(json!({ "name": presets::suggest(node, name)? }))
            }
            "preset.save" => {
                let id = id_param(params, "id")?;
                let name = string_param(params, "name")?;
                let frame = params.get("frame").and_then(Value::as_i64).and_then(|value| i32::try_from(value).ok()).ok_or("preset frame must be an i32")?;
                let selected: Vec<String> = serde_json::from_value(params.get("selected").cloned().ok_or("selected parameters required")?).map_err(|error| error.to_string())?;
                let node = self.graph.node(id).ok_or("node not found")?;
                let actual_name = presets::save(node, name, &selected, frame)?;
                Ok(json!({ "name": actual_name }))
            }
            "preset.apply" => {
                let id = id_param(params, "id")?;
                let source = string_param(params, "source")?;
                let name = string_param(params, "name")?;
                let frame = params.get("frame").and_then(Value::as_i64).and_then(|value| i32::try_from(value).ok()).ok_or("preset frame must be an i32")?;
                let node = self.graph.node(id).ok_or("node not found")?.clone();
                let values = presets::load(&node, source, name)?;
                let updated = node.with_preset_values(&values, frame)?;
                let applied: Vec<String> = values.keys().filter(|name| node.parameter_values_at(frame).contains_key(*name)).cloned().collect();
                self.graph.replace_parameter_state(updated).map_err(|error| error.to_string())?;
                Ok(json!({ "applied": applied, "frame": frame }))
            }
            "graph.context.set" => {
                let fields: composition_core::ContextFields = serde_json::from_value(params.get("fields").cloned().ok_or("context fields required")?).map_err(|e| e.to_string())?;
                self.graph.set_context_fields(fields).map_err(|e| e.to_string())?;
                Ok(json!({"ok":true}))
            }
            "tweak.commit" => self.commit_tweaks(),
            "graph.curve.keys.set" => {
                let id = id_param(params, "id")?;
                let parameter = string_param(params, "name")?;
                let value = params.get("value").ok_or("curve key requires a value")?;
                let time = params.get("time").and_then(Value::as_f64).ok_or("curve key requires a finite time")?;
                let written = self.graph.key_bound_parameter(id, parameter, value, time)?;
                Ok(json!({ "written": written, "time": time }))
            }
            "graph.binding.set" => {
                self.graph.set_binding(id_param(params,"id")?, string_param(params,"name")?, string_param(params,"binding")?).map_err(|e| e.to_string())?;
                Ok(json!({"ok":true}))
            }
            "node.parameter.set" | "ofx.parameter.set" => {
                let id = id_param(params, "id")?;
                let key = string_param(params, "name")?;
                let value = params.get("value").cloned().ok_or("required field: value")?;
                let frame = params.get("frame").and_then(Value::as_i64).and_then(|value| i32::try_from(value).ok()).unwrap_or(self.settings.first_frame);
                let node = self.graph.node(id).ok_or("node not found")?.clone();
                if method == "ofx.parameter.set" && !matches!(node.op, NodeOp::Ofx { .. }) { return Err("selected node is not OpenFX".into()); }
                if !node.parameter_values_at(frame).contains_key(key) { return Err(format!("unknown parameter {key}")); }
                let values = std::collections::BTreeMap::from([(key.to_owned(), value)]);
                let mut updated = node.with_preset_values(&values, frame)?;
                if params.get("clear_binding").and_then(Value::as_bool).unwrap_or(false) { updated.bindings.remove(key); }
                self.graph.replace_parameter_state(updated).map_err(|error| error.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "node.keyframe.set" => {
                let id = id_param(params, "id")?;
                let key = string_param(params, "name")?;
                let frame = params.get("frame").and_then(Value::as_i64).and_then(|value| i32::try_from(value).ok()).ok_or("keyframe requires an i32 frame")?;
                let node = self.graph.node(id).ok_or("node not found")?.clone();
                let value = match params.get("value") { Some(value) => value.clone(), None => node.parameter_values_at(frame).get(key).cloned().ok_or(format!("unknown parameter {key}"))? };
                let updated = node.with_keyframe_value(key, value, frame)?;
                self.graph.replace_parameter_state(updated).map_err(|error| error.to_string())?;
                Ok(json!({ "ok": true, "frame": frame }))
            }
            "ofx.add" => {
                let identifier = string_param(params, "identifier")?.to_owned();
                let plugin_path = string_param(params, "path")?.to_owned();
                let plugins = composecraft_ofx::scan();
                if !plugins.effects.iter().any(|plugin| plugin.identifier == identifier && plugin.binary == plugin_path) {
                    return Err(format!("OFX discovery failed: effect {identifier} was not found at {plugin_path}; check OFX_PLUGIN_PATH and rescan installed plugins"));
                }
                let description = composecraft_ofx::describe(std::path::Path::new(&plugin_path), &identifier).map_err(|error| format!("OFX initialization / description: {error}"))?;
                let input_count = params.get("inputs").and_then(Value::as_u64).map(|count| count as usize).unwrap_or(description.inputs.len());
                if input_count != description.inputs.len() { return Err(format!("OpenFX effect requires {} input clips, got {input_count}", description.inputs.len())); }
                let parameter_layout = description.parameters.iter().map(|entry| composition_core::OfxParameterLayout { name: entry.name.clone(), parameter_type: entry.parameter_type.clone(), choice_options: entry.choice_options.clone(), choice_order: entry.choice_order.clone(), parent: entry.parent.clone(), page_children: entry.page_children.clone() }).collect();
                let mut initial = std::collections::BTreeMap::new();
                let mut controls = serde_json::Map::new();
                for entry in &description.parameters {
                    if matches!(entry.parameter_type.as_str(), "OfxParamTypePage" | "OfxParamTypeGroup") { continue; }
                    if !entry.default_value.is_null() { initial.insert(entry.name.clone(), entry.default_value.clone()); }
                    let hint = match entry.parameter_type.as_str() {
                        "OfxParamTypeDouble2D" if entry.default_value.as_array().is_some_and(|array| array.len() == 2) => "point",
                        "OfxParamTypeRGB" | "OfxParamTypeRGBA" if entry.default_value.is_array() => "color",
                        "OfxParamTypeBoolean" if entry.default_value.is_boolean() => "toggle",
                        _ => "",
                    };
                    controls.insert(entry.name.clone(), json!(hint));
                }
                let operation = NodeOp::Ofx { plugin_identifier: identifier.clone(), plugin_path, inputs: input_count, input_names: description.inputs, parameter_layout, parameters: initial, controls_description: serde_json::to_string(&controls).unwrap_or_default() };
                let after = params.get("after").filter(|value| !value.is_null()).map(|_| id_param(params, "after")).transpose()?;
                let replace = params.get("replace").and_then(Value::as_bool).unwrap_or(false);
                let node = insert_described_ofx(&mut self.graph, operation, &identifier, after, replace)?;
                Ok(json!({ "id": node, "render_available": true, "render_format": "rgba_float_cpu" }))
            }
            "graph.reset" => { self.graph = Graph::new(); self.ui_state = json!({}); Ok(json!({ "ok": true })) }
            "graph.demo" => {
                let (graph, output) = Graph::demo().map_err(|e| e.to_string())?;
                self.graph = graph;
                self.ui_state = json!({});
                Ok(json!({ "output": output, "node_count": self.graph.nodes().len() }))
            }
            "graph.add" => {
                let value = params.get("op").ok_or("required field: op")?;
                let op: NodeOp = serde_json::from_value(value.clone()).map_err(|e| format!("invalid op: {e}"))?;
                let name = params.get("name").and_then(Value::as_str).unwrap_or("Node");
                let id = self.graph.add(op, name).map_err(|e| e.to_string())?;
                Ok(json!({ "id": id }))
            }
            "graph.add_connected_viewer" => {
                let source = id_param(params, "source")?;
                let output = params.get("output").and_then(Value::as_u64).unwrap_or(0) as usize;
                let name = params.get("name").and_then(Value::as_str).unwrap_or("Viewer");
                let port = self.graph.node(source).and_then(|node| node.outputs.get(output)).ok_or("Viewer source has no such output")?;
                if !matches!(&port.kind, composition_core::OutputKind::RgbaImage | composition_core::OutputKind::Image) {
                    return Err("Viewer requires a raster output".into());
                }
                let mut graph = self.graph.clone();
                let id = graph.add(NodeOp::Viewer, name).map_err(|error| error.to_string())?;
                graph.connect_output(source, output, id, 0).map_err(|error| error.to_string())?;
                self.graph = graph;
                Ok(json!({ "id": id, "source": source, "output": output }))
            }
            "graph.add_after" => {
                let source = id_param(params, "source")?;
                let op: NodeOp = serde_json::from_value(params.get("op").cloned().ok_or("required field: op")?).map_err(|error| format!("invalid op: {error}"))?;
                let name = params.get("name").and_then(Value::as_str).unwrap_or("Node");
                let mut graph = self.graph.clone();
                let inserted = graph.add(op, name).map_err(|error| error.to_string())?;
                graph.insert_after(source, inserted).map_err(|error| error.to_string())?;
                self.graph = graph;
                Ok(json!({ "id": inserted }))
            }
            "graph.set_op" => {
                let id = id_param(params, "id")?;
                let op: NodeOp = serde_json::from_value(params.get("op").cloned().ok_or("required field: op")?).map_err(|e| format!("invalid op: {e}"))?;
                self.graph.set_op(id, op).map_err(|e| e.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "graph.replace" => {
                let id = id_param(params, "id")?;
                let op: NodeOp = serde_json::from_value(params.get("op").cloned().ok_or("required field: op")?).map_err(|error| error.to_string())?;
                self.graph.replace(id, op).map_err(|error| error.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "graph.outputs.set" => {
                let id = id_param(params, "id")?;
                let outputs: Vec<OutputPort> = serde_json::from_value(params.get("outputs").cloned().ok_or("required field: outputs")?).map_err(|error| error.to_string())?;
                self.graph.set_outputs(id, outputs).map_err(|error| error.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "graph.rename" => {
                let id = id_param(params, "id")?;
                self.graph.rename(id, string_param(params, "name")?).map_err(|e| e.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "graph.bypass" => {
                let id = id_param(params, "id")?;
                let current = self.graph.node(id).ok_or(format!("missing node {id}"))?.disabled;
                let disabled = match params.get("disabled") {
                    Some(value) => value.as_bool().ok_or("disabled must be a boolean")?,
                    None => !current,
                };
                self.graph.set_disabled(id, disabled).map_err(|error| error.to_string())?;
                Ok(json!({ "id": id, "disabled": disabled }))
            }
            "graph.style" => {
                let id = id_param(params, "id")?;
                let description = string_param(params, "description")?.to_owned();
                let color: Option<[u8; 3]> = serde_json::from_value(params.get("color").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
                self.graph.set_style(id, description, color).map_err(|e| e.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "graph.splice" => {
                self.graph.insert_into_connection(id_param(params, "inserted")?, id_param(params, "to")?, index_param(params, "input")?).map_err(|e| e.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "graph.insert_after" => {
                self.graph.insert_after(id_param(params, "source")?, id_param(params, "inserted")?).map_err(|error| error.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "graph.detach" => {
                let mode = match params.get("mode").and_then(Value::as_str).unwrap_or("all") {
                    "all" => composition_core::DetachMode::All,
                    "outputs" => composition_core::DetachMode::Outputs,
                    "inputs" => composition_core::DetachMode::Inputs,
                    other => return Err(format!("unsupported detach mode: {other}")),
                };
                self.graph.detach(id_param(params, "id")?, mode).map_err(|error| error.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "graph.remove" => { self.graph.remove(id_param(params, "id")?).map_err(|e| e.to_string())?; Ok(json!({ "ok": true })) }
            "graph.remove_many" => {
                let ids: Vec<NodeId> = serde_json::from_value(params.get("ids").cloned().ok_or("required field: ids")?).map_err(|error| error.to_string())?;
                graph_clipboard::remove_nodes(&mut self.graph, &ids)?;
                Ok(json!({ "ok": true, "removed": ids.len() }))
            }
            "graph.paste" => {
                let nodes: Vec<composition_core::Node> = serde_json::from_value(params.get("nodes").cloned().ok_or("required field: nodes")?).map_err(|error| error.to_string())?;
                let mapping = graph_clipboard::paste_nodes(&mut self.graph, &nodes)?;
                Ok(json!({ "ids": mapping.iter().map(|(_, id)| *id).collect::<Vec<_>>(), "mapping": mapping.iter().map(|(old, new)| json!({ "old": old, "new": new })).collect::<Vec<_>>() }))
            }
            "graph.connect" => {
                self.graph.connect_output(id_param(params, "from")?, params.get("output").and_then(Value::as_u64).unwrap_or(0) as usize, id_param(params, "to")?, index_param(params, "input")?).map_err(|e| e.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "graph.disconnect" => { self.graph.disconnect(id_param(params, "to")?, index_param(params, "input")?).map_err(|e| e.to_string())?; Ok(json!({ "ok": true })) }
            "graph.duplicate" => {
                let source = id_param(params, "id")?;
                let original = self.graph.node(source).cloned().ok_or(format!("missing node {source}"))?;
                let original_disabled = original.disabled;
                let name = format!("{} Copy", original.name);
                let id = self.graph.add(original.op.clone(), name).map_err(|e| e.to_string())?;
                let mut parameter_state = original.clone();
                parameter_state.id = id;
                self.graph.replace_parameter_state(parameter_state).map_err(|error| error.to_string())?;
                self.graph.set_style(id, original.description, original.color).map_err(|e| e.to_string())?;
                for (index, upstream) in original.inputs.iter().enumerate() {
                    if let Some(from) = upstream { self.graph.connect_output(*from, original.input_outputs.get(index).copied().unwrap_or(0), id, index).map_err(|e| e.to_string())?; }
                }
                self.graph.set_outputs(id, original.outputs).map_err(|error| error.to_string())?;
                if let Some(origin) = original.reference { self.graph.assign_reference(id, origin).map_err(|error| error.to_string())?; }
                self.graph.set_disabled(id, original_disabled).map_err(|error| error.to_string())?;
                if let Some(ui_state) = self.ui_state.as_object_mut() {
                    for key in ["ports", "positions"] {
                        if let Some(metadata) = ui_state.get_mut(key).and_then(Value::as_object_mut) {
                            if let Some(layout) = metadata.get(&source.to_string()).cloned() { metadata.insert(id.to_string(), layout); }
                        }
                    }
                }
                Ok(json!({ "id": id }))
            }
            "graph.export" => serde_json::to_value(&self.graph).map_err(|e| e.to_string()),
            "graph.import" => {
                let graph: Graph = serde_json::from_value(params.get("graph").cloned().ok_or("required field: graph")?).map_err(|e| format!("invalid graph: {e}"))?;
                graph.validate().map_err(|e| e.to_string())?;
                self.graph = graph;
                self.ui_state = json!({});
                Ok(json!({ "node_count": self.graph.nodes().len() }))
            }
            "render.pixel" => {
                let (output, width, height) = render_params(params)?;
                let x = u32_param(params, "x")?;
                let y = u32_param(params, "y")?;
                let frame = params.get("frame").and_then(Value::as_i64).unwrap_or(1) as i32;
                let settings = ProjectSettings { width, height, ..self.settings.clone() };
                let (executor, prepared) = configured_executor(&self.graph, &settings, output, frame, ExecutionContext::Compute, self.render_workers)?;
                let result = io_pipeline::display(executor.as_ref(), &self.graph, output, frame, prepared.as_ref())?;
                let pixel = result.pixel(x, y).ok_or("pixel coordinates out of frame bounds")?;
                Ok(json!({ "rgba": pixel.straight(), "premultiplied": pixel.rgba, "x": x, "y": y }))
            }
            "render.inspect" => {
                let (output, width, height) = render_params(params)?;
                let frame = params.get("frame").and_then(Value::as_i64).unwrap_or(1) as i32;
                let settings = ProjectSettings { width, height, ..self.settings.clone() };
                let (executor, prepared) = configured_executor(&self.graph, &settings, output, frame, ExecutionContext::Compute, self.render_workers)?;
                let image = io_pipeline::display(executor.as_ref(), &self.graph, output, frame, prepared.as_ref())?;
                let mut sum = [0.0_f64; 4];
                for pixel in &image.pixels {
                    for (index, component) in pixel.straight().iter().enumerate() { sum[index] += *component as f64; }
                }
                let average = sum.map(|v| v / image.pixels.len() as f64);
                Ok(json!({ "width": image.width, "height": image.height, "frame": frame, "average_rgba": average, "format": "linear_straight_rgba_f32" }))
            }
            "render.enqueue" => {
                let write = id_param(params, "write")?;
                let (filename, first_frame, last_frame, frame_increment) = match self.graph.node(write).map(|n| &n.op) {
                    Some(NodeOp::Write { renderable: true, filename, first_frame, last_frame, frame_increment, .. }) => (filename.clone(), *first_frame, *last_frame, *frame_increment),
                    Some(NodeOp::Write { .. }) => return Err("Write is not renderable".into()),
                    _ => return Err("render.enqueue requires a Write node".into()),
                };
                if filename.trim().is_empty() { return Err("Write filename is empty".into()); }
                if output_format(&filename).is_none() { return Err("Write supports JPG, PNG, TIF, BMP, TGA, WEBP and EXR".into()); }
                let total = render_count(first_frame, last_frame, frame_increment)?;
                if total > 1 && !has_frame_pattern(&filename) { return Err("multi-frame output requires #### or %04d pattern".into()); }
                let mut queue = self.queue.lock().map_err(|e| e.to_string())?;
                queue.next_id += 1;
                let id = queue.next_id;
                queue.jobs.push(RenderJob { id, write_node: write, state: RenderState::Queued, completed_frames: 0, total_frames: total, error: None, first_frame, last_frame, frame_increment, filename });
                Ok(json!({ "job": id, "frames": total }))
            }
            "render.jobs" => {
                let queue = self.queue.lock().map_err(|e| e.to_string())?;
                Ok(json!({ "running": queue.running, "jobs": queue.jobs }))
            }
            "render.clear_completed" => {
                let mut queue = self.queue.lock().map_err(|e| e.to_string())?;
                let before = queue.jobs.len();
                queue.jobs.retain(|job| !matches!(job.state, RenderState::Completed));
                Ok(json!({ "removed": before - queue.jobs.len() }))
            }
            "render.remove" => {
                let id = id_param(params, "job")?;
                let mut queue = self.queue.lock().map_err(|e| e.to_string())?;
                let index = queue.jobs.iter().position(|job| job.id == id).ok_or("render job not found")?;
                if matches!(queue.jobs[index].state, RenderState::Running) { return Err("pause the running job before removing it".into()); }
                queue.jobs.remove(index);
                Ok(json!({ "removed": id }))
            }
            "render.retry" => {
                let id = id_param(params, "job")?;
                let mut queue = self.queue.lock().map_err(|e| e.to_string())?;
                let job = queue.jobs.iter_mut().find(|job| job.id == id).ok_or("render job not found")?;
                if matches!(job.state, RenderState::Running | RenderState::Paused) { return Err("cannot retry an active job".into()); }
                job.state = RenderState::Queued;
                job.completed_frames = 0;
                job.error = None;
                Ok(json!({ "queued": id }))
            }
            "render.pause" => {
                let id = id_param(params, "job")?;
                let mut queue = self.queue.lock().map_err(|e| e.to_string())?;
                let job = queue.jobs.iter_mut().find(|job| job.id == id).ok_or("render job not found")?;
                if !matches!(job.state, RenderState::Running) { return Err("job is not running".into()); }
                job.state = RenderState::Paused;
                Ok(json!({ "paused": id }))
            }
            "render.resume" => {
                let id = id_param(params, "job")?;
                let mut queue = self.queue.lock().map_err(|e| e.to_string())?;
                let job = queue.jobs.iter_mut().find(|job| job.id == id).ok_or("render job not found")?;
                if !matches!(job.state, RenderState::Paused) { return Err("job is not paused".into()); }
                job.state = RenderState::Running;
                Ok(json!({ "resumed": id }))
            }
            "render.start" | "render.execute" => {
                let mut queue = self.queue.lock().map_err(|e| e.to_string())?;
                if queue.running { return Err("render queue is already running".into()); }
                if !queue.jobs.iter().any(|job| matches!(job.state, RenderState::Queued)) { return Err("render queue has no pending jobs".into()); }
                queue.running = true;
                drop(queue);
                let graph = self.graph.clone();
                let settings = self.settings.clone();
                let state = Arc::clone(&self.queue);
                let write_preview = Arc::clone(&self.write_preview);
                let preview_revision = Arc::clone(&self.preview_revision);
                let writer_render_gate = Arc::clone(&self.writer_render_gate);
                let graph_revision = self.render_revision;
                let workers = self.render_workers;
                if method == "render.start" {
                    thread::spawn(move || run_queue(graph, settings, state, write_preview, preview_revision, writer_render_gate, graph_revision, workers));
                    Ok(json!({ "running": true }))
                } else {
                    run_queue(graph, settings, state, write_preview, preview_revision, writer_render_gate, graph_revision, workers);
                    self.execute("render.jobs", &Value::Null)
                }
            }
            _ => Err(format!("unknown method: {method}")),
        }
    }

    pub fn handle_line(&mut self, line: &str) -> String {
        if line.len() > MAX_COMMAND_BYTES { return json!({ "id": null, "error": { "message": "request too large" } }).to_string(); }
        let request: Value = match serde_json::from_str(line) {
            Ok(request) => request,
            Err(error) => return json!({ "id": null, "error": { "message": format!("invalid JSON: {error}") } }).to_string(),
        };
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = match request.get("method").and_then(Value::as_str) {
            Some(method) => method,
            None => return json!({ "id": id, "error": { "message": "required string field: method" } }).to_string(),
        };
        match self.execute(method, request.get("params").unwrap_or(&Value::Null)) {
            Ok(result) => json!({ "id": id, "result": result }).to_string(),
            Err(message) => json!({ "id": id, "error": { "message": message } }).to_string(),
        }
    }
}

fn string_param<'a>(params: &'a Value, name: &str) -> Result<&'a str, String> {
    params.get(name).and_then(Value::as_str).ok_or_else(|| format!("required string field: {name}"))
}

fn id_param(params: &Value, name: &str) -> Result<NodeId, String> {
    params.get(name).and_then(Value::as_u64).ok_or_else(|| format!("required integer field: {name}"))
}

fn index_param(params: &Value, name: &str) -> Result<usize, String> {
    usize::try_from(id_param(params, name)?).map_err(|_| format!("{name} is out of range"))
}

fn u32_param(params: &Value, name: &str) -> Result<u32, String> {
    u32::try_from(id_param(params, name)?).map_err(|_| format!("{name} is out of range"))
}

fn render_params(params: &Value) -> Result<(NodeId, u32, u32), String> {
    Ok((id_param(params, "output")?, u32_param(params, "width")?, u32_param(params, "height")?))
}

fn render_count(first: i32, last: i32, increment: u32) -> Result<u32, String> {
    if last < first || increment == 0 { return Err("invalid render frame range".into()); }
    let count = (last as i64 - first as i64) / increment as i64 + 1;
    if count > MAX_RENDER_FRAMES as i64 { return Err("render exceeds 10000 frames per job".into()); }
    Ok(count as u32)
}

fn has_frame_pattern(name: &str) -> bool {
    name.contains('#') || (name.contains('%') && name.contains('d'))
}

pub fn resolve_frame_filename(name: &str, frame: i32) -> Result<PathBuf, String> {
    composition_io_files::source_path(name, frame)
}

pub fn discover_sequence(path: &std::path::Path) -> Option<(String, i32, i32)> {
    let stem = path.file_stem()?.to_str()?;
    let digits = stem.as_bytes().iter().rev().take_while(|byte| byte.is_ascii_digit()).count();
    if digits == 0 || digits > 8 { return None; }
    let prefix = &stem[..stem.len() - digits];
    let ext = path.extension()?.to_str()?;
    let mut frames = Vec::new();
    for entry in fs::read_dir(path.parent()?).ok()?.flatten() {
        let candidate = entry.path();
        if !candidate.is_file() || !candidate.extension().is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case(ext)) { continue; }
        let Some(name) = candidate.file_stem().and_then(|name| name.to_str()) else { continue; };
        if let Some(number) = name.strip_prefix(prefix) {
            if number.len() == digits && number.bytes().all(|byte| byte.is_ascii_digit()) {
                if let Ok(frame) = number.parse::<i32>() { frames.push(frame); }
            }
        }
    }
    if frames.len() < 2 { return None; }
    frames.sort_unstable();
    let name = format!("{}{}.{}", prefix, "#".repeat(digits), ext);
    Some((path.with_file_name(name).to_string_lossy().to_string(), frames[0], *frames.last()?))
}

fn output_format(filename: &str) -> Option<ImageFormat> {
    match PathBuf::from(filename).extension()?.to_string_lossy().to_ascii_lowercase().as_str() {
        "png" => Some(ImageFormat::Png),
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        "tif" | "tiff" => Some(ImageFormat::Tiff),
        "bmp" => Some(ImageFormat::Bmp),
        "tga" => Some(ImageFormat::Tga),
        "webp" => Some(ImageFormat::WebP),
        "exr" => Some(ImageFormat::OpenExr),
        _ => None,
    }
}

fn run_queue(graph: Graph, settings: ProjectSettings, queue: Arc<Mutex<RenderQueue>>, write_preview: Arc<Mutex<Option<ActiveWritePreview>>>, preview_revision: Arc<AtomicU64>, writer_render_gate: Arc<Mutex<()>>, graph_revision: u64, workers: usize) {
    loop {
        let job = {
            let Ok(mut state) = queue.lock() else { return; };
            match state.jobs.iter_mut().find(|job| matches!(job.state, RenderState::Queued)) {
                Some(job) => { job.state = RenderState::Running; Some(job.clone()) }
                None => { state.running = false; None }
            }
        };
        let Some(job) = job else { break; };
        let mut error = None;
        for frame_number in (job.first_frame..=job.last_frame).step_by(job.frame_increment as usize) {
            loop {
                let condition = queue.lock().ok().and_then(|state| state.jobs.iter().find(|item| item.id == job.id).map(|item| match item.state {
                    RenderState::Paused => 0,
                    RenderState::Running => 1,
                    _ => 2,
                })).unwrap_or(2);
                if condition == 1 { break; }
                if condition == 2 { error = Some("render cancelled".into()); break; }
                thread::sleep(Duration::from_millis(80));
            }
            if error.is_some() { break; }
            if let Ok(active) = write_preview.lock() {
                if let Some(task) = active.as_ref().and_then(|preview| preview.task.as_ref()) {
                    task.cancelled.store(true, Ordering::Release);
                }
            }
            let _serial = writer_render_gate.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let result = configured_executor(&graph, &settings, job.write_node, frame_number, ExecutionContext::DiskExport, workers).and_then(|(executor, prepared)| {
                    let subscription = graph.nodes().iter().find(|node| matches!(node.op, NodeOp::Viewer) && node.inputs.first().copied().flatten() == Some(job.write_node)).map(|viewer| executor.subscribe_viewer(viewer.id)).unwrap_or_else(|| executor.subscribe_output(job.write_node, 0))?;
                    if let Ok(mut active) = write_preview.lock() {
                        if let Some(previous) = active.as_ref().and_then(|previous| previous.task.as_ref()) {
                            previous.cancelled.store(true, Ordering::Release);
                        }
                        *active = Some(ActiveWritePreview { graph_revision, dependency_key: dependency_key_for(&graph, &settings, job.write_node), writer: job.write_node, frame: frame_number, executor: Arc::clone(&executor), prepared: Arc::clone(&prepared), subscription, task: None });
                        preview_revision.fetch_add(1, Ordering::AcqRel);
                    }
                    io_pipeline::render_to_disk(executor.as_ref(), prepared.as_ref(), job.write_node, frame_number).map(|_| ())
                });
            if let Err(message) = result { error = Some(message); break; }
            if let Ok(mut state) = queue.lock() {
                if let Some(item) = state.jobs.iter_mut().find(|item| item.id == job.id) { item.completed_frames += 1; }
            }
        }
        if let Ok(mut state) = queue.lock() {
            if let Some(item) = state.jobs.iter_mut().find(|item| item.id == job.id) {
                item.state = if error.is_some() { RenderState::Failed } else { RenderState::Completed };
                item.error = error;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplication_keeps_authored_bindings_and_animation_for_node_families() {
        let mut controller = Controller::new();
        let operations = [
            NodeOp::pattern_default(),
            NodeOp::vector_field_default(),
            NodeOp::AnimCurve { time: 0.0, splines: vec![composition_core::AnimSpline::default()] },
            NodeOp::Exposure { stops: 1.0 },
            NodeOp::merge_default(),
            NodeOp::channel_math_default(),
            NodeOp::grade_default(),
            NodeOp::color_correct_default(),
            NodeOp::displace_default(),
            NodeOp::fit_default(),
            NodeOp::pan_default(),
            NodeOp::crop_default(),
            NodeOp::shape_default(),
            NodeOp::ramp_default(),
            NodeOp::poly_curve_default(),
            NodeOp::curve_region_default(),
            NodeOp::sdf_meta_default(),
        ];
        for (index, operation) in operations.into_iter().enumerate() {
            let id = controller.graph.add(operation, format!("Case {index}")).unwrap();
            if controller.graph.node(id).unwrap().bindings.contains_key("time") {
                controller.execute("graph.binding.set", &json!({ "id": id, "name": "time", "binding": "" })).unwrap();
            }
            if let Some((parameter, value)) = controller.graph.node(id).unwrap().parameter_values_at(1).into_iter().find(|(_, value)| composition_core::bindable(value)) {
                let original = controller.graph.node(id).unwrap().with_keyframe_value(&parameter, value, 7).unwrap();
                controller.graph.replace_parameter_state(original).unwrap();
            }
            let original = controller.graph.node(id).unwrap().clone();
            let copy_id = controller.execute("graph.duplicate", &json!({ "id": id })).unwrap()["id"].as_u64().unwrap();
            let copy = controller.graph.node(copy_id).unwrap();
            assert_eq!(copy.bindings, original.bindings, "bindings changed on duplicate of {index}");
            assert_eq!(copy.animation, original.animation, "animation changed on duplicate of {index}");
            assert_eq!(copy.op, original.op, "operation changed on duplicate of {index}");
            let exported = controller.execute("graph.export", &Value::Null).unwrap();
            controller.execute("graph.import", &json!({ "graph": exported })).unwrap();
            assert_eq!(controller.graph.node(copy_id).unwrap().bindings, original.bindings, "bindings restored on import of {index}");
            assert_eq!(controller.graph.node(copy_id).unwrap().animation, original.animation, "animation changed on import of {index}");
        }
    }

    #[test]
    fn tweak_preview_commit_and_clear_are_host_transport_events() {
        let mut controller = Controller::new();
        let curve = controller.graph.add(NodeOp::AnimCurve { time: 0.0, splines: vec![composition_core::AnimSpline::default()] }, "Curve").unwrap();
        let destination = controller.graph.add(NodeOp::Exposure { stops: 0.0 }, "Exposure").unwrap();
        controller.graph.set_binding(destination, "stops", "Curve.value").unwrap();
        let stored = serde_json::to_string(controller.graph()).unwrap();
        let before = controller.is_dirty();
        let message = controller.execute("tweak.preview", &json!({"id":destination,"name":"stops","value":2.5,"frame":12,"time":12.0})).unwrap();
        assert_eq!(message["operation"], "preview");
        assert_eq!(message["entries"][0]["node_name"], "Exposure");
        assert_eq!(message["entries"][0]["binding"], "Curve.value");
        assert_eq!(serde_json::to_string(controller.graph()).unwrap(), stored);
        assert_eq!(controller.is_dirty(), before);
        let preview = controller.preview_graph(12).unwrap();
        assert!(matches!(preview.node(destination).unwrap().op, NodeOp::Exposure { stops } if stops == 2.5));
        assert!(matches!(controller.graph().node(destination).unwrap().op, NodeOp::Exposure { stops } if stops == 0.0));
        let saved = controller.execute("tweak.commit", &Value::Null).unwrap();
        assert_eq!(saved["written"], 1);
        assert_eq!(controller.tweak_batch()["operation"], "commit");
        assert!(!controller.has_pending_tweaks());
        let NodeOp::AnimCurve { splines, .. } = &controller.graph().node(curve).unwrap().op else { panic!("source curve missing"); };
        assert_eq!(splines[0].evaluate(12.0), 2.5);
        controller.execute("tweak.clear", &Value::Null).unwrap();
        assert_eq!(controller.tweak_batch()["operation"], "clear");
        assert_eq!(controller.tweak_batch()["entries"].as_array().unwrap().len(), 0);
        controller.execute("project.undo", &Value::Null).unwrap();
        assert_eq!(serde_json::to_string(controller.graph()).unwrap(), stored);
    }

    #[test]
    fn tweak_key_failure_does_not_persist_destination_or_source() {
        let mut controller = Controller::new();
        let source = controller.graph.add(NodeOp::Background { rgba: [0.0; 4], width: 4, height: 4 }, "Not a Curve").unwrap();
        let dst = controller.graph.add(NodeOp::Exposure { stops: 0.0 }, "Exposure").unwrap();
        controller.graph.set_binding(dst, "stops", "Not a Curve.rgba").unwrap();
        let before = serde_json::to_string(controller.graph()).unwrap();
        controller.execute("tweak.preview", &json!({"id":dst,"name":"stops","value":1.25,"frame":2,"time":2.0})).unwrap();
        assert!(controller.execute("tweak.commit", &Value::Null).is_err());
        assert!(controller.has_pending_tweaks());
        assert_eq!(serde_json::to_string(controller.graph()).unwrap(), before);
        assert!(controller.graph().node(source).is_some());
    }


    #[test]
    fn ofx_control_layout_changes_do_not_invalidate_raster() {
        let mut controller = Controller::new();
        let ofx = controller.execute("graph.add", &json!({ "name": "OFX", "op": { "kind": "ofx", "plugin_identifier": "test", "plugin_path": "test.ofx", "inputs": 0, "parameters": { "amount": 0.5 } } })).unwrap()["id"].as_u64().unwrap();
        let viewer = controller.execute("graph.add", &json!({ "op": { "kind": "viewer" } })).unwrap()["id"].as_u64().unwrap();
        controller.execute("graph.connect", &json!({ "from": ofx, "to": viewer, "input": 0 })).unwrap();
        let before = controller.output_dependency_key(viewer);
        let render_revision = controller.render_revision();
        controller.execute("graph.set_op", &json!({ "id": ofx, "op": { "kind": "ofx", "plugin_identifier": "test", "plugin_path": "test.ofx", "inputs": 0, "parameters": { "amount": 0.5 }, "controls_description": "{\"amount\":[\"slider\",[0,1]]}" } })).unwrap();
        assert_eq!(before, controller.output_dependency_key(viewer));
        assert_eq!(render_revision, controller.render_revision());
        assert_eq!(controller.graph.node(ofx).unwrap().op.onscreen_controls().len(), 1);
        controller.execute("ofx.parameter.set", &json!({ "id": ofx, "name": "amount", "value": 0.8 })).unwrap();
        assert_ne!(before, controller.output_dependency_key(viewer));
    }

    #[test]
    fn independent_viewer_branches_keep_their_render_identity() {
        let mut controller = Controller::new();
        let a = controller.execute("graph.add", &json!({ "op": { "kind": "background", "rgba": [0.2, 0.1, 0.0, 1.0] } })).unwrap()["id"].as_u64().unwrap();
        let b = controller.execute("graph.add", &json!({ "op": { "kind": "background", "rgba": [0.0, 0.1, 0.2, 1.0] } })).unwrap()["id"].as_u64().unwrap();
        let view_a = controller.execute("graph.add", &json!({ "op": { "kind": "viewer" } })).unwrap()["id"].as_u64().unwrap();
        let view_b = controller.execute("graph.add", &json!({ "op": { "kind": "viewer" } })).unwrap()["id"].as_u64().unwrap();
        controller.execute("graph.connect", &json!({ "from": a, "to": view_a, "input": 0 })).unwrap();
        controller.execute("graph.connect", &json!({ "from": b, "to": view_b, "input": 0 })).unwrap();
        let key_a = controller.output_dependency_key(view_a);
        let key_b = controller.output_dependency_key(view_b);
        controller.execute("graph.set_op", &json!({ "id": b, "op": { "kind": "background", "rgba": [0.6, 0.1, 0.2, 1.0] } })).unwrap();
        assert_eq!(key_a, controller.output_dependency_key(view_a));
        assert_ne!(key_b, controller.output_dependency_key(view_b));
        let key_a = controller.output_dependency_key(view_a);
        controller.execute("graph.rename", &json!({ "id": a, "name": "Renamed background" })).unwrap();
        assert_eq!(key_a, controller.output_dependency_key(view_a));
        controller.execute("graph.set_op", &json!({ "id": a, "op": { "kind": "background", "rgba": [0.7, 0.1, 0.0, 1.0] } })).unwrap();
        assert_ne!(key_a, controller.output_dependency_key(view_a));
    }

    #[test]
    fn ui_edits_preserve_render_revision_but_pixel_edits_invalidate_it() {
        let mut controller = Controller::new();
        let initial = controller.render_revision();
        controller.execute("project.ui.set", &json!({ "positions": { "1": [120.0, 40.0] } })).unwrap();
        assert_eq!(controller.render_revision(), initial);
        let id = controller.execute("graph.add", &json!({ "name": "Background", "op": { "kind": "background", "rgba": [0.4, 0.2, 0.1, 1.0] } })).unwrap()["id"].as_u64().unwrap();
        let with_node = controller.render_revision();
        assert!(with_node > initial);
        controller.execute("graph.rename", &json!({ "id": id, "name": "Background A" })).unwrap();
        controller.execute("graph.style", &json!({ "id": id, "description": "Note", "color": [25, 64, 98] })).unwrap();
        assert_eq!(controller.render_revision(), with_node);
        controller.execute("graph.set_op", &json!({ "id": id, "op": { "kind": "background", "rgba": [0.6, 0.2, 0.1, 1.0] } })).unwrap();
        assert!(controller.render_revision() > with_node);
    }

    #[test]
    fn consecutive_read_requests_preserve_pixel_values() {
        let path = std::env::temp_dir().join(format!("composecraft-read-cache-{}.png", std::process::id()));
        image::RgbaImage::from_pixel(2, 2, image::Rgba([120, 40, 70, 255])).save_with_format(&path, ImageFormat::Png).unwrap();
        let mut graph = Graph::new();
        let read = graph.add(NodeOp::Read { filename: path.to_string_lossy().to_string(), first_frame: 1, last_frame: 1, before: BoundaryMode::Hold, after: BoundaryMode::Hold }, "Read").unwrap();
        let source = FileSource::new(Arc::new(graph));
        let request = composition_node_api::RenderRequest { region: composition_node_api::Region { x: 0, y: 0, width: 2, height: 2 }, frame: 1, canvas: (2, 2) };
        let first = source.read(read, request).unwrap().unwrap();
        let second = source.read(read, request).unwrap().unwrap();
        assert_eq!(first.raster("raster").unwrap().pixels.as_ref(), second.raster("raster").unwrap().pixels.as_ref());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn undo_and_redo_restore_node_operations_and_ui() {
        let mut controller = Controller::new();
        let viewer = controller.execute("project.new", &Value::Null).unwrap()["viewer"].as_u64().unwrap();
        assert!(controller.graph().node(viewer).is_some());
        let source = controller.execute("graph.add", &json!({"op":{"kind":"background","rgba":[0.3,0.2,0.1,1.0]}})).unwrap()["id"].as_u64().unwrap();
        controller.execute("project.ui.set", &json!({"timeline_pinned":true,"positions":{}})).unwrap();
        controller.execute("project.undo", &Value::Null).unwrap();
        assert_eq!(controller.execute("project.ui.get", &Value::Null).unwrap(), json!({}));
        controller.execute("project.undo", &Value::Null).unwrap();
        assert!(controller.graph().node(source).is_none());
        controller.execute("project.redo", &Value::Null).unwrap();
        assert!(controller.graph().node(source).is_some());
        controller.execute("project.redo", &Value::Null).unwrap();
        assert_eq!(controller.execute("project.ui.get", &Value::Null).unwrap()["timeline_pinned"].as_bool(), Some(true));
    }

    #[test]
    fn new_document_contains_one_viewer() {
        let mut controller = Controller::new();
        let viewer = controller.execute("project.new", &Value::Null).unwrap()["viewer"].as_u64().unwrap();
        assert_eq!(controller.graph().nodes().len(), 1);
        assert!(matches!(&controller.graph().node(viewer).unwrap().op, NodeOp::Viewer));
    }

    #[test]
    fn agent_can_splice_and_duplicate_styled_node() {
        let mut agent = Controller::new();
        let source = agent.execute("graph.add", &json!({"op":{"kind":"background","rgba":[0.4,0.3,0.2,1.0]}})).unwrap()["id"].as_u64().unwrap();
        let output = agent.execute("graph.add", &json!({"op":{"kind":"output"}})).unwrap()["id"].as_u64().unwrap();
        let invert = agent.execute("graph.add", &json!({"op":{"kind":"invert"}})).unwrap()["id"].as_u64().unwrap();
        agent.execute("graph.connect", &json!({"from":source,"to":output,"input":0})).unwrap();
        agent.execute("graph.splice", &json!({"inserted":invert,"to":output,"input":0})).unwrap();
        agent.execute("graph.style", &json!({"id":invert,"description":"Custom invert","color":[22,99,180]})).unwrap();
        let copy = agent.execute("graph.duplicate", &json!({"id":invert})).unwrap()["id"].as_u64().unwrap();
        assert_eq!(agent.graph().node(copy).unwrap().description, "Custom invert");
        assert_eq!(agent.graph().node(copy).unwrap().color, Some([22,99,180]));
        assert_eq!(agent.graph().node(output).unwrap().inputs[0], Some(invert));
    }

    #[test]
    fn agent_can_build_graph_and_evaluate_pixel() {
        let mut agent = Controller::new();
        let source = agent.execute("graph.add", &json!({ "op": { "kind": "background", "rgba": [0.3, 0.4, 0.5, 1.0] } })).unwrap()["id"].as_u64().unwrap();
        let output = agent.execute("graph.add", &json!({ "op": { "kind": "output" } })).unwrap()["id"].as_u64().unwrap();
        agent.execute("graph.connect", &json!({ "from": source, "to": output, "input": 0 })).unwrap();
        let pixel = agent.execute("render.pixel", &json!({ "output": output, "width": 2, "height": 2, "x": 0, "y": 0 })).unwrap();
        assert!((pixel["rgba"][0].as_f64().unwrap() - 0.3).abs() < 0.00001);
    }

    #[test]
    fn frame_pattern_expands_png_paths() {
        assert_eq!(resolve_frame_filename("take.####.png", 17).unwrap(), PathBuf::from("take.0017.png"));
        assert_eq!(resolve_frame_filename("take.%04d.png", 17).unwrap(), PathBuf::from("take.0017.png"));
    }

    #[test]
    fn run_write_queue_creates_png_sequence() {
        let folder = std::env::temp_dir().join(format!("composecraft-test-{}-{}", std::process::id(), std::thread::current().name().unwrap_or("render")));
        let mut agent = Controller::new();
        agent.execute("project.configure", &json!({ "width": 2, "height": 2, "first_frame": 1, "last_frame": 2, "frame_rate": 24.0 })).unwrap();
        let bg = agent.execute("graph.add", &json!({ "name": "Constant", "op": { "kind": "background", "rgba": [0.1, 0.5, 0.8, 1.0] } })).unwrap()["id"].as_u64().unwrap();
        let pattern = folder.join("test.####.png").to_string_lossy().to_string();
        let write = agent.execute("graph.add", &json!({ "name": "Write", "op": { "kind": "write", "filename": pattern, "first_frame": 1, "last_frame": 2, "frame_increment": 1, "renderable": true } })).unwrap()["id"].as_u64().unwrap();
        agent.execute("graph.connect", &json!({ "from": bg, "to": write, "input": 0 })).unwrap();
        agent.execute("render.enqueue", &json!({ "write": write })).unwrap();
        let result = agent.execute("render.execute", &Value::Null).unwrap();
        assert_eq!(result["jobs"][0]["completed_frames"], 2);
        assert!(folder.join("test.0001.png").exists());
        assert!(folder.join("test.0002.png").exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn composecraft_patterns_support_view_tokens() {
        assert_eq!(resolve_frame_filename("shot.%V.%04d.exr", 12).unwrap(), PathBuf::from("shot.left.0012.exr"));
        assert_eq!(resolve_frame_filename("shot.%v.####.tif", 5).unwrap(), PathBuf::from("shot.l.0005.tif"));
    }

    #[test]
    fn ui_metadata_and_node_duplicate_survive_project_roundtrip() {
        let file = std::env::temp_dir().join(format!("composecraft-ui-{}.json", std::process::id()));
        let mut agent = Controller::new();
        let source = agent.execute("graph.add", &json!({"name":"BG","op":{"kind":"background","rgba":[0.1,0.2,0.3,0.4]}})).unwrap()["id"].as_u64().unwrap();
        let duplicate = agent.execute("graph.duplicate", &json!({"id":source})).unwrap()["id"].as_u64().unwrap();
        assert_ne!(source, duplicate);
        let mut ports = serde_json::Map::new();
        ports.insert(source.to_string(), json!({"output":{"side":"left","t":0.5}}));
        agent.execute("project.ui.set", &json!({"ports":ports})).unwrap();
        let duplicate_again = agent.execute("graph.duplicate", &json!({"id":source})).unwrap()["id"].as_u64().unwrap();
        assert_eq!(agent.execute("project.ui.get", &Value::Null).unwrap()["ports"][duplicate_again.to_string().as_str()]["output"]["side"], "left");
        agent.execute("project.save", &json!({"path":file})).unwrap();
        let mut loaded = Controller::new();
        loaded.execute("project.load", &json!({"path":file})).unwrap();
        assert_eq!(loaded.execute("project.ui.get", &Value::Null).unwrap()["ports"][source.to_string().as_str()]["output"]["side"], "left");
        assert!(loaded.graph().node(duplicate).is_some());
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn read_png_is_linearized_before_compositing() {
        let path = std::env::temp_dir().join(format!("composecraft-read-{}.png", std::process::id()));
        image::RgbaImage::from_pixel(1, 1, image::Rgba([128, 64, 255, 255])).save_with_format(&path, ImageFormat::Png).unwrap();
        let mut agent = Controller::new();
        agent.execute("project.configure", &json!({ "width": 1, "height": 1, "first_frame": 1, "last_frame": 1, "frame_rate": 24.0 })).unwrap();
        let read = agent.execute("graph.add", &json!({ "name": "Read", "op": { "kind": "read", "filename": path.to_string_lossy(), "first_frame": 1, "last_frame": 1, "before": "hold", "after": "hold" } })).unwrap()["id"].as_u64().unwrap();
        let pixel = agent.render_frame(read, 1).unwrap().pixel(0, 0).unwrap().straight();
        assert!((pixel[0] - 0.216).abs() < 0.002);
        fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod project_reference_tests {
    use super::*;

    #[test]
    fn references_import_and_missing_nodes_reopen_as_placeholders() {
        let folder = std::env::temp_dir().join(format!("composecraft-ref-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let source_path = folder.join("source.json");
        let target_path = folder.join("target.json");
        let mut source = Controller::new();
        let bg = source.execute("graph.add", &json!({ "name": "Blue", "op": { "kind": "background", "rgba": [0.1, 0.2, 0.8, 1.0] }})).unwrap()["id"].as_u64().unwrap();
        let grade = source.execute("graph.add", &json!({ "name": "Grade", "op": { "kind": "exposure", "stops": 0.5 }})).unwrap()["id"].as_u64().unwrap();
        source.execute("graph.connect", &json!({ "from": bg, "to": grade, "input": 0 })).unwrap();
        source.execute("project.save", &json!({ "path": source_path })).unwrap();
        let mut target = Controller::new();
        let imported = target.execute("project.reference.import", &json!({ "path": source_path, "namespace": "shot" })).unwrap();
        assert_eq!(imported["imported"], 2);
        let original_ref = target.graph().nodes().iter().find(|node| node.reference.as_ref().is_some_and(|source| source.source_node_id == grade)).unwrap().id;
        assert_eq!(target.graph().node(original_ref).unwrap().name, "Grade:shot");
        assert!(target.execute("graph.remove", &json!({ "id": original_ref })).is_err());
        target.execute("project.save", &json!({ "path": target_path })).unwrap();
        source.execute("graph.remove", &json!({ "id": grade })).unwrap();
        source.execute("project.save", &json!({ "path": source_path })).unwrap();
        let mut restored = Controller::new();
        let opened = restored.execute("project.load", &json!({ "path": target_path })).unwrap();
        assert_eq!(opened["missing_references"], 1);
        assert!(matches!(restored.graph().node(original_ref).unwrap().op, NodeOp::Placeholder { inputs: 1, .. }));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn new_scene_layout_can_be_accepted_without_becoming_unsaved() {
        let mut controller = Controller::new();
        controller.execute("project.new", &Value::Null).unwrap();
        controller.execute("project.ui.set", &json!({ "viewer_height": 340.0, "positions": { "1": [45.0, 255.0] } })).unwrap();
        assert!(controller.is_dirty());
        controller.accept_new_project_baseline();
        assert!(!controller.is_dirty());
        controller.execute("graph.add", &json!({ "name": "Bg", "op": { "kind": "background", "rgba": [0.0, 0.0, 0.0, 1.0] }})).unwrap();
        assert!(controller.is_dirty());
        controller.accept_new_project_baseline();
        assert!(controller.is_dirty());
    }

    #[test]
    fn untouched_new_scene_ignores_later_ui_relayout_until_content_is_edited() {
        let mut controller = Controller::new();
        controller.execute("project.new", &Value::Null).unwrap();
        controller.execute("project.ui.set", &json!({ "viewer_height": 340.0, "positions": { "1": [45.0, 255.0] } })).unwrap();
        assert!(!controller.is_dirty());
        controller.execute("project.ui.set", &json!({ "viewer_height": 342.0, "positions": { "1": [45.0, 255.0] } })).unwrap();
        assert!(!controller.is_dirty());
        controller.execute("project.ui.set", &json!({ "viewer_height": 341.0, "positions": { "1": [45.0, 255.0] } })).unwrap();
        assert!(!controller.is_dirty());
        controller.execute("graph.add", &json!({ "name": "Bg", "op": { "kind": "background", "rgba": [0.0, 0.0, 0.0, 1.0] } })).unwrap();
        assert!(controller.is_dirty());
    }

    #[test]
    fn untouched_viewer_scene_stays_clean_after_layout_revisions_and_close_guard() {
        let mut controller = Controller::new();
        controller.execute("project.new", &Value::Null).unwrap();
        controller.execute("project.ui.set", &json!({ "inspector_width": 0.0, "inspector_collapsed": true })).unwrap();
        controller.execute("project.ui.set", &json!({ "inspector_width": 400.0, "inspector_collapsed": false })).unwrap();
        assert!(controller.is_pristine_empty_scene());
        assert!(!controller.is_dirty());
        controller.execute("graph.rename", &json!({ "id": 1, "name": "Edited Viewer" })).unwrap();
        assert!(!controller.is_pristine_empty_scene());
        assert!(controller.is_dirty());
    }

    #[test]
    fn loaded_ui_initialization_does_not_prompt_but_real_edits_do() {
        let path = std::env::temp_dir().join(format!("composecraft-loaded-layout-{}.json", std::process::id()));
        let mut original = Controller::new();
        original.execute("project.new", &Value::Null).unwrap();
        original.execute("graph.add", &json!({ "name": "Bg", "op": { "kind": "background", "rgba": [0.0, 0.0, 0.0, 1.0] } })).unwrap();
        original.execute("project.save", &json!({ "path": path })).unwrap();
        let mut opened = Controller::new();
        opened.execute("project.load", &json!({ "path": path })).unwrap();
        assert!(!opened.is_dirty());
        opened.execute("project.ui.set", &json!({ "positions": { "1": [75.0, 115.0] }, "inspector_width": 420.0 })).unwrap();
        assert!(opened.is_dirty());
        opened.accept_loaded_layout_baseline();
        assert!(!opened.is_dirty());
        opened.execute("project.ui.set", &json!({ "positions": { "1": [85.0, 115.0] }, "inspector_width": 420.0 })).unwrap();
        assert!(opened.is_dirty());
        opened.execute("graph.add", &json!({ "name": "More", "op": { "kind": "background", "rgba": [0.0, 0.0, 0.0, 1.0] } })).unwrap();
        opened.accept_loaded_layout_baseline();
        assert!(opened.is_dirty());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn dirty_flag_tracks_save_and_undoable_mutations() {
        let path = std::env::temp_dir().join(format!("composecraft-dirty-{}.json", std::process::id()));
        let mut controller = Controller::new();
        controller.execute("project.new", &Value::Null).unwrap();
        assert!(!controller.is_dirty());
        controller.execute("graph.add", &json!({ "name": "BG", "op": { "kind": "background", "rgba": [0.0, 0.0, 0.0, 1.0] }})).unwrap();
        assert!(controller.is_dirty());
        controller.execute("project.save", &json!({ "path": path })).unwrap();
        assert!(!controller.is_dirty());
        fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod topology_command_tests {
    use super::*;

    #[test]
    fn create_after_and_undo_are_one_operation() {
        let mut app = Controller::new();
        let source = app.execute("graph.add", &json!({"op":{"kind":"background","rgba":[0.4,0.5,0.6,1.0]}})).unwrap()["id"].as_u64().unwrap();
        let viewer = app.execute("graph.add", &json!({"op":{"kind":"viewer"}})).unwrap()["id"].as_u64().unwrap();
        app.execute("graph.connect", &json!({"from":source,"to":viewer,"input":0})).unwrap();
        let inserted = app.execute("graph.add_after", &json!({"source":source,"name":"Invert","op":{"kind":"invert"}})).unwrap()["id"].as_u64().unwrap();
        assert_eq!(app.graph().node(viewer).unwrap().inputs[0], Some(inserted));
        app.execute("project.undo", &Value::Null).unwrap();
        assert!(app.graph().node(inserted).is_none());
        assert_eq!(app.graph().node(viewer).unwrap().inputs[0], Some(source));
    }

    #[test]
    fn automatic_layout_cleanup_does_not_hide_delete_from_undo() {
        let mut app = Controller::new();
        let source = app.execute("graph.add", &json!({"op":{"kind":"background","rgba":[0.4,0.5,0.6,1.0]}})).unwrap()["id"].as_u64().unwrap();
        let effect = app.execute("graph.add", &json!({"op":{"kind":"invert"}})).unwrap()["id"].as_u64().unwrap();
        let viewer = app.execute("graph.add", &json!({"op":{"kind":"viewer"}})).unwrap()["id"].as_u64().unwrap();
        app.execute("graph.connect", &json!({"from":source,"to":effect,"input":0})).unwrap();
        app.execute("graph.connect", &json!({"from":effect,"to":viewer,"input":0})).unwrap();
        let old_ui = json!({"positions":{"2":[100,100]},"pinned_inspectors":[effect]});
        let new_ui = json!({"positions":{},"pinned_inspectors":[]});
        app.execute("project.ui.set", &old_ui).unwrap();
        app.execute("graph.remove", &json!({"id":effect})).unwrap();
        app.execute("project.ui.sync", &new_ui).unwrap();
        app.execute("project.undo", &Value::Null).unwrap();
        assert!(app.graph().node(effect).is_some());
        assert_eq!(app.graph().node(viewer).unwrap().inputs[0], Some(effect));
        assert_eq!(app.execute("project.ui.get", &Value::Null).unwrap(), old_ui);
        app.execute("project.ui.sync", &json!({"positions":{"2":[100,100]}})).unwrap();
        app.execute("project.redo", &Value::Null).unwrap();
        assert!(app.graph().node(effect).is_none());
        assert_eq!(app.graph().node(viewer).unwrap().inputs[0], Some(source));
        assert_eq!(app.execute("project.ui.get", &Value::Null).unwrap(), new_ui);
    }

    #[test]
    fn delete_and_shake_commands_record_history() {
        let mut app = Controller::new();
        let source = app.execute("graph.add", &json!({"op":{"kind":"background","rgba":[0.4,0.5,0.6,1.0]}})).unwrap()["id"].as_u64().unwrap();
        let effect = app.execute("graph.add", &json!({"op":{"kind":"invert"}})).unwrap()["id"].as_u64().unwrap();
        let viewer = app.execute("graph.add", &json!({"op":{"kind":"viewer"}})).unwrap()["id"].as_u64().unwrap();
        app.execute("graph.connect", &json!({"from":source,"to":effect,"input":0})).unwrap();
        app.execute("graph.connect", &json!({"from":effect,"to":viewer,"input":0})).unwrap();
        app.execute("graph.detach", &json!({"id":effect,"mode":"outputs"})).unwrap();
        assert_eq!(app.graph().node(viewer).unwrap().inputs[0], Some(source));
        app.execute("project.undo", &Value::Null).unwrap();
        assert_eq!(app.graph().node(viewer).unwrap().inputs[0], Some(effect));
        app.execute("graph.remove", &json!({"id":effect})).unwrap();
        assert_eq!(app.graph().node(viewer).unwrap().inputs[0], Some(source));
        app.execute("project.undo", &Value::Null).unwrap();
        assert!(app.graph().node(effect).is_some());
        assert_eq!(app.graph().node(viewer).unwrap().inputs[0], Some(effect));
    }
}

#[cfg(test)]
mod node_bypass_api_tests {
    use super::*;

    #[test]
    fn bypass_command_supports_toggle_undo_redo_and_duplication() {
        let mut controller = Controller::new();
        let id = controller.execute("graph.add", &json!({ "op": { "kind": "exposure", "stops": 1.0 }, "name": "Exposure" })).unwrap()["id"].as_u64().unwrap();
        assert!(!controller.graph().node(id).unwrap().disabled);
        let revision = controller.render_revision();
        assert_eq!(controller.execute("graph.bypass", &json!({ "id": id })).unwrap()["disabled"], true);
        assert!(controller.render_revision() > revision);
        let duplicate = controller.execute("graph.duplicate", &json!({ "id": id })).unwrap()["id"].as_u64().unwrap();
        assert!(controller.graph().node(duplicate).unwrap().disabled);
        controller.execute("project.undo", &Value::Null).unwrap();
        assert!(controller.graph().node(duplicate).is_none());
        controller.execute("project.undo", &Value::Null).unwrap();
        assert!(!controller.graph().node(id).unwrap().disabled);
        controller.execute("project.redo", &Value::Null).unwrap();
        assert!(controller.graph().node(id).unwrap().disabled);
        assert_eq!(controller.execute("graph.bypass", &json!({ "id": id, "disabled": false })).unwrap()["disabled"], false);
        assert!(controller.execute("graph.bypass", &json!({ "id": id, "disabled": "invalid" })).is_err());
    }
}

#[cfg(test)]
mod disabled_input_loading_tests {
    use super::*;

    #[test]
    fn bypassed_merge_does_not_load_disconnected_secondary_read() {
        let mut controller = Controller::new();
        let first = controller.execute("graph.add", &json!({ "op": { "kind": "background", "rgba": [0.1, 0.2, 0.3, 1.0] } })).unwrap()["id"].as_u64().unwrap();
        let unreadable = controller.execute("graph.add", &json!({ "op": { "kind": "read", "filename": "missing-image.png", "first_frame": 1, "last_frame": 1, "before": "hold", "after": "hold" } })).unwrap()["id"].as_u64().unwrap();
        let merge = controller.execute("graph.add", &json!({ "op": { "kind": "merge", "operation": "over", "mix": 1.0 } })).unwrap()["id"].as_u64().unwrap();
        controller.execute("graph.connect", &json!({ "from": first, "to": merge, "input": 0 })).unwrap();
        controller.execute("graph.connect", &json!({ "from": unreadable, "to": merge, "input": 1 })).unwrap();
        controller.execute("graph.bypass", &json!({ "id": merge, "disabled": true })).unwrap();
        let frame = controller.render_frame(merge, 1).unwrap();
        assert!((frame.pixel(0, 0).unwrap().rgba[0] - 0.1).abs() < 1e-6);
    }
}

#[cfg(test)]
mod composition_session_tests {
    use super::*;

    #[test]
    fn composition_creates_mandatory_nodes_and_protects_them() {
        let mut controller = Controller::new();
        let info = controller.activate_composition(json!({"nodes": []})).unwrap();
        let reader = info["reader"].as_u64().unwrap();
        let writer = info["writer"].as_u64().unwrap();
        let viewer = info["viewer"].as_u64().unwrap();
        assert!(matches!(controller.graph().node(reader).unwrap().op, NodeOp::ExternalSource { .. }));
        assert_eq!(controller.graph().node(reader).unwrap().outputs.len(), 3);
        assert_eq!(controller.graph().node(reader).unwrap().outputs[0].name, "Raster + Curves");
        assert_eq!(controller.graph().node(reader).unwrap().outputs[1].name, "Raster");
        assert_eq!(controller.graph().node(reader).unwrap().outputs[2].name, "Curves");
        assert_eq!(controller.graph().node(writer).unwrap().inputs[0], Some(reader));
        assert_eq!(controller.graph().node(viewer).unwrap().inputs[0], Some(writer));
        assert!(controller.execute("graph.remove", &json!({"id":reader})).is_err());
        assert!(controller.execute("graph.remove", &json!({"id":writer})).is_err());
        assert!(controller.execute("graph.add", &json!({"op":{"kind":"invert"}})).is_ok());
    }
}

#[cfg(test)]
mod writer_concurrency_regression_tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn writer_preview_is_cancelled_when_graph_pixels_change() {
        let mut controller = Controller::new();
        let background = controller.graph.add(NodeOp::Background { rgba: [0.2, 0.3, 0.4, 1.0], width: 8, height: 8 }, "Source").unwrap();
        let writer = controller.graph.add(NodeOp::Write { filename: String::new(), first_frame: 1, last_frame: 1, frame_increment: 1, format: Some(RasterFormat::rgba32f(Some([8, 8]))), force_resolution: true, roi_rows: 1, delay: 20, border: composition_core::FitBorderMode::Color, interpolation: composition_core::InterpolationMode::Bilinear , renderable: true }, "Write").unwrap();
        let viewer = controller.graph.add(NodeOp::Viewer, "Viewer").unwrap();
        controller.graph.connect(background, writer, 0).unwrap();
        controller.graph.connect(writer, viewer, 0).unwrap();
        let _ = controller.render_frame(viewer, 1);
        let cancellation = controller.write_preview.lock().unwrap().as_ref().and_then(|active| active.task.as_ref()).map(|task| Arc::clone(&task.cancelled)).expect("Writer preview worker was not started");
        controller.execute("graph.set_op", &json!({ "id": background, "op": { "kind": "background", "rgba": [0.8, 0.3, 0.4, 1.0], "width": 8, "height": 8 } })).unwrap();
        assert!(cancellation.load(Ordering::Acquire));
        assert!(controller.write_preview.lock().unwrap().is_none());
    }

    #[test]
    fn writer_background_tasks_share_an_exclusive_gate() {
        let controller = Controller::new();
        let active = Arc::new(AtomicUsize::new(0));
        let overlap = Arc::new(AtomicUsize::new(0));
        let workers = (0..4).map(|_| {
            let gate = Arc::clone(&controller.writer_render_gate);
            let active = Arc::clone(&active);
            let overlap = Arc::clone(&overlap);
            thread::spawn(move || {
                for _ in 0..25 {
                    let _guard = gate.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                    if active.fetch_add(1, Ordering::SeqCst) != 0 { overlap.fetch_add(1, Ordering::SeqCst); }
                    thread::yield_now();
                    active.fetch_sub(1, Ordering::SeqCst);
                }
            })
        }).collect::<Vec<_>>();
        for worker in workers { worker.join().unwrap(); }
        assert_eq!(overlap.load(Ordering::SeqCst), 0);
    }
}

#[cfg(test)]
mod preview_write_pipeline_tests {
    use super::*;

    #[test]
    fn viewer_drives_writer_preview_without_creating_a_file() {
        let token = format!("cc-preview-{}-{}", std::process::id(), composition_node_api::DirtyStamp::now(0).timestamp_unix_ns);
        let input = std::env::temp_dir().join(format!("{token}-source.png"));
        let output = std::env::temp_dir().join(format!("{token}-output.png"));
        image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255])).save(&input).unwrap();
        let mut controller = Controller::new();
        let reader = controller.graph.add(NodeOp::Read { filename: input.to_string_lossy().into_owned(), first_frame: 1, last_frame: 1, before: BoundaryMode::Hold, after: BoundaryMode::Hold }, "Read").unwrap();
        let writer = controller.graph.add(NodeOp::Write { filename: output.to_string_lossy().into_owned(), first_frame: 1, last_frame: 1, frame_increment: 1, format: Some(RasterFormat::rgba32f(Some([4, 4]))), force_resolution: true, roi_rows: 1, delay: 0 , border: composition_core::FitBorderMode::Color, interpolation: composition_core::InterpolationMode::Bilinear , renderable: true }, "Write").unwrap();
        let viewer = controller.graph.add(NodeOp::Viewer, "Viewer").unwrap();
        controller.graph.connect(reader, writer, 0).unwrap();
        controller.graph.connect(writer, viewer, 0).unwrap();
        assert!(controller.viewer_has_writer_preview_data(reader, 1));
        assert!(!controller.viewer_has_writer_preview_data(viewer, 1));
        if let Err(error) = controller.render_frame(viewer, 1) {
            assert!(error.contains("invalidated"), "unexpected Viewer error: {error}");
        }
        let mut completed = false;
        for _ in 0..200 {
            let _ = controller.render_revision();
            match controller.render_frame(viewer, 1) {
                Ok(frame) if frame.pixel(0, 0).is_some_and(|pixel| pixel.rgba[0] > 0.99) => { completed = true; break; }
                Ok(_) => {}
                Err(error) if error.contains("invalidated") => {}
                Err(error) => panic!("unexpected Viewer error: {error}"),
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(completed, "Writer did not deliver preview stripes to Viewer");
        assert!(controller.viewer_has_writer_preview_data(viewer, 1));
        assert!(!controller.viewer_has_writer_preview_data(viewer, 2));
        for _ in 0..200 {
            if controller.viewer_writer_preview_completed(viewer, 1) { break; }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(controller.viewer_writer_preview_completed(viewer, 1));
        assert!(!controller.viewer_writer_preview_completed(reader, 1));
        assert!(!controller.viewer_writer_preview_completed(viewer, 2));
        assert!(!output.exists(), "Preview must not create Writer output on disk");
        std::fs::remove_file(input).unwrap();
    }
}

#[cfg(test)]
mod temporary_viewer_and_raster_size_tests {
    use super::*;
    use composition_core::{MergeFormatSource, MergeOperation};

    #[test]
    fn bmp_grade_color_correct_merge_inherit_declared_dimensions_in_packet_executor() {
        let marker = format!("cc-vhold-{}-{}", std::process::id(), composition_node_api::DirtyStamp::now(0).timestamp_unix_ns);
        let a_path = std::env::temp_dir().join(format!("{marker}-a.bmp"));
        let b_path = std::env::temp_dir().join(format!("{marker}-b.bmp"));
        image::RgbImage::from_pixel(7, 3, image::Rgb([255, 0, 0])).save(&a_path).unwrap();
        image::RgbImage::from_pixel(4, 2, image::Rgb([0, 0, 255])).save(&b_path).unwrap();
        let mut controller = Controller::new();
        let a = controller.graph.add(NodeOp::Read { filename: a_path.to_string_lossy().into_owned(), first_frame: 1, last_frame: 1, before: BoundaryMode::Hold, after: BoundaryMode::Hold }, "A").unwrap();
        let grade = controller.graph.add(NodeOp::grade_default(), "Grade").unwrap();
        let correct = controller.graph.add(NodeOp::color_correct_default(), "ColorCorrect").unwrap();
        let b = controller.graph.add(NodeOp::Read { filename: b_path.to_string_lossy().into_owned(), first_frame: 1, last_frame: 1, before: BoundaryMode::Hold, after: BoundaryMode::Hold }, "B").unwrap();
        let merge = controller.graph.add(NodeOp::merge_default(), "Merge").unwrap();
        let viewer = controller.graph.add(NodeOp::Viewer, "Viewer").unwrap();
        controller.graph.connect(a, grade, 0).unwrap();
        controller.graph.connect(grade, correct, 0).unwrap();
        controller.graph.connect(correct, merge, 0).unwrap();
        controller.graph.connect(b, merge, 1).unwrap();
        controller.graph.connect(merge, viewer, 0).unwrap();
        assert!(io_pipeline::prepare(&controller.graph, controller.settings(), viewer, 1).is_ok());
        let grade_frame = controller.render_frame(grade, 1).unwrap();
        assert_eq!([grade_frame.width, grade_frame.height], [7, 3]);
        let correct_frame = controller.render_frame(correct, 1).unwrap();
        assert_eq!([correct_frame.width, correct_frame.height], [7, 3]);
        let result_b = controller.render_frame(viewer, 1).unwrap();
        assert_eq!([result_b.width, result_b.height], [4, 2]);
        controller.graph.set_op(merge, NodeOp::Merge { operation: MergeOperation::Over, mix: 1.0, format_source: MergeFormatSource::A, swap: false }).unwrap();
        let result_a = controller.render_frame(viewer, 1).unwrap();
        assert_eq!([result_a.width, result_a.height], [7, 3]);
        let mut detached = controller.graph.clone();
        let phantom = detached.add(NodeOp::Viewer, "Hidden Viewer").unwrap();
        detached.connect(correct, phantom, 0).unwrap();
        let count = controller.graph.nodes().len();
        let revision = controller.revision();
        let dirty = controller.is_dirty();
        let transient_frame = controller.render_transient_viewer(&detached, phantom, 1).unwrap();
        assert_eq!([transient_frame.width, transient_frame.height], [7, 3]);
        assert_eq!(controller.graph.nodes().len(), count);
        assert_eq!(controller.revision(), revision);
        assert_eq!(controller.is_dirty(), dirty);
        std::fs::remove_file(a_path).unwrap();
        std::fs::remove_file(b_path).unwrap();
    }

    #[test]
    fn temporary_viewer_uses_raster_source_size_in_pull_path() {
        let controller = Controller::new();
        let mut graph = Graph::new();
        let background = graph.add(NodeOp::Background { rgba: [0.5, 0.2, 0.1, 1.0], width: 13, height: 9 }, "Background").unwrap();
        let grade = graph.add(NodeOp::grade_default(), "Grade").unwrap();
        let phantom = graph.add(NodeOp::Viewer, "Hidden Viewer").unwrap();
        graph.connect(background, grade, 0).unwrap();
        graph.connect(grade, phantom, 0).unwrap();
        let frame = controller.render_transient_viewer(&graph, phantom, 1).unwrap();
        assert_eq!([frame.width, frame.height], [13, 9]);
        assert_eq!(controller.graph.nodes().len(), 0);
    }
}

#[cfg(test)]
mod ofx_placement_command_tests {
    use super::*;

    fn described_effect() -> NodeOp {
        NodeOp::Ofx { plugin_identifier: "test.effect".into(), plugin_path: "fixture.ofx".into(), inputs: 1, input_names: vec!["Source".into()], parameter_layout: vec![], parameters: Default::default(), controls_description: String::new() }
    }

    #[test]
    fn attaches_one_described_effect_after_source_and_preserves_downstream_branches() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::Solid { rgba: [1.0; 4] }, "Source").unwrap();
        let left = graph.add(NodeOp::Invert, "Left").unwrap();
        let right = graph.add(NodeOp::Invert, "Right").unwrap();
        graph.connect(source, left, 0).unwrap();
        graph.connect(source, right, 0).unwrap();
        let inserted = insert_described_ofx(&mut graph, described_effect(), "Effect", Some(source), false).unwrap();
        assert_eq!(graph.node(inserted).unwrap().inputs[0], Some(source));
        assert_eq!(graph.node(left).unwrap().inputs[0], Some(inserted));
        assert_eq!(graph.node(right).unwrap().inputs[0], Some(inserted));
    }

    #[test]
    fn replacement_retains_node_id_and_bad_source_does_not_mutate_graph() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::Solid { rgba: [1.0; 4] }, "Source").unwrap();
        let effect = graph.add(NodeOp::Invert, "Invert").unwrap();
        graph.connect(source, effect, 0).unwrap();
        let old_graph = graph.clone();
        assert!(insert_described_ofx(&mut graph, described_effect(), "Bad", Some(9999), false).is_err());
        assert_eq!(serde_json::to_value(&graph).unwrap(), serde_json::to_value(&old_graph).unwrap());
        assert_eq!(insert_described_ofx(&mut graph, described_effect(), "Effect", Some(effect), true).unwrap(), effect);
        assert_eq!(graph.node(effect).unwrap().inputs[0], Some(source));
        assert_eq!(graph.nodes().len(), 2);
    }
}

#[cfg(test)]
mod container_automation_tests {
    use super::*;

    #[test]
    fn scoped_changes_are_undoable_without_replacing_parent_graph() {
        let mut controller = Controller::new();
        let added = controller.execute("graph.add", &json!({"name":"Group","op":composition_core::new_container_operation()})).unwrap();
        let id = added["id"].as_u64().unwrap();
        controller.execute("graph.scope.execute", &json!({"path":[id],"method":"graph.add","params":{"name":"Brightness","op":{"kind":"exposure","stops":1.0}}})).unwrap();
        let inner = controller.scoped_graph(&[id]).unwrap();
        assert_eq!(inner.nodes().len(), 3);
        controller.execute("project.undo", &Value::Null).unwrap();
        assert_eq!(controller.scoped_graph(&[id]).unwrap().nodes().len(), 2);
        controller.execute("project.redo", &Value::Null).unwrap();
        assert_eq!(controller.scoped_graph(&[id]).unwrap().nodes().len(), 3);
        controller.graph().validate().unwrap();
    }

    #[test]
    fn resizing_container_keeps_last_output_and_update_is_atomic() {
        let mut controller = Controller::new();
        let id = controller.execute("graph.add", &json!({"name":"Group","op":composition_core::new_container_operation()})).unwrap()["id"].as_u64().unwrap();
        controller.execute("graph.container.resize", &json!({"id":id,"inputs":2,"outputs":2})).unwrap();
        assert!(matches!(controller.graph().node(id).unwrap().op, NodeOp::Container { inputs:2, outputs:2, .. }));
        assert!(controller.execute("graph.container.resize", &json!({"id":id,"inputs":2,"outputs":0})).is_err());
        let graph = controller.scoped_graph(&[id]).unwrap();
        assert_eq!(graph.nodes().iter().filter(|node| matches!(node.op, NodeOp::ContainerOutput { .. })).count(),2);
        controller.graph().validate().unwrap();
    }
}

#[cfg(test)]
mod document_metadata_parity_tests {
    use super::*;

    #[test]
    fn metadata_uses_anicraft_document_contract_and_undo() {
        let mut project = Controller::new();
        project.execute("project.new", &Value::Null).unwrap();
        assert_eq!(project.execute("project.metadata.get", &Value::Null).unwrap(), json!({}));
        assert_eq!(project.execute("project.metadata.get", &json!({})).unwrap(), json!({}));
        assert!(project.execute("project.metadata.get", &json!([])).is_err());
        assert!(!project.is_dirty());
        let before_render = project.render_revision;
        let before_revision = project.revision();
        let data = json!({"_scriptCheckpoints": {"vision": {"completed": 2}}, "session": "abc"});
        assert_eq!(project.execute("project.metadata.replace", &data).unwrap(), data);
        assert!(project.revision() > before_revision);
        assert_eq!(project.render_revision, before_render);
        assert!(project.is_dirty());
        assert_eq!(project.execute("project.metadata.get", &Value::Null).unwrap(), data);
        assert_eq!(project.execute("object.document", &json!({})).unwrap()["metadata"], data);
        project.execute("project.undo", &Value::Null).unwrap();
        assert_eq!(project.execute("project.metadata.get", &Value::Null).unwrap(), json!({}));
        project.execute("project.redo", &Value::Null).unwrap();
        assert_eq!(project.execute("project.metadata.get", &Value::Null).unwrap(), data);
    }

    #[test]
    fn metadata_is_persisted_in_document_and_not_shared_with_other_documents() {
        let path = std::env::temp_dir().join(format!("composecraft-metadata-{}.json", std::process::id()));
        let mut original = Controller::new();
        original.execute("project.new", &Value::Null).unwrap();
        original.execute("project.metadata.replace", &json!({"vision": {"tasks": [1, "ok"]}})).unwrap();
        original.execute("project.save", &json!({"path": path})).unwrap();
        assert!(!original.is_dirty());
        let file: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(file["user_metadata"], json!({"vision": {"tasks": [1, "ok"]}}));
        let mut second = Controller::new();
        assert_eq!(second.execute("project.metadata.get", &Value::Null).unwrap(), json!({}));
        second.execute("project.load", &json!({"path": path})).unwrap();
        assert_eq!(second.execute("project.metadata.get", &Value::Null).unwrap(), file["user_metadata"]);
        assert!(!second.is_dirty());
        second.execute("project.metadata.set", &json!({"key":"author","value":"editor"})).unwrap();
        assert!(second.is_dirty());
        assert_eq!(original.execute("project.metadata.get", &json!({"key":"author"})).unwrap(), Value::Null);
        second.execute("project.new", &Value::Null).unwrap();
        assert_eq!(second.execute("project.metadata.get", &Value::Null).unwrap(), json!({}));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn metadata_allows_json_values_but_requires_objects_for_keyed_edits() {
        let mut project = Controller::new();
        assert_eq!(project.execute("project.metadata.replace", &json!([1, 2])).unwrap(), json!([1, 2]));
        assert!(project.execute("project.metadata.update", &json!({"x":1})).is_err());
        assert!(project.execute("project.metadata.set", &json!({"key":"x","value":1})).is_err());
        assert_eq!(project.execute("project.metadata.get", &Value::Null).unwrap(), json!([1, 2]));
        assert_eq!(project.execute("project.metadata.replace", &Value::Null).unwrap(), json!({}));
        assert_eq!(project.execute("project.metadata.update", &json!({"x":1})).unwrap(), json!({"x":1}));
        assert_eq!(project.execute("project.metadata.delete", &json!({"key":"x"})).unwrap()["removed"], true);
        assert_eq!(project.execute("project.metadata.get", &Value::Null).unwrap(), json!({}));
    }

    #[test]
    fn older_document_without_user_metadata_opens_with_empty_metadata() {
        let path = std::env::temp_dir().join(format!("composecraft-metadata-legacy-{}.json", std::process::id()));
        let mut project = Controller::new();
        project.execute("project.save", &json!({"path": path})).unwrap();
        let mut doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        doc.as_object_mut().unwrap().remove("user_metadata");
        fs::write(&path, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
        let mut opened = Controller::new();
        opened.execute("project.load", &json!({"path": path})).unwrap();
        assert_eq!(opened.execute("project.metadata.get", &Value::Null).unwrap(), json!({}));
        fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod connected_viewer_command_tests {
    use super::*;

    #[test]
    fn viewer_is_added_and_connected_atomically_without_rewiring_existing_viewers() {
        let mut controller = Controller::new();
        controller.execute("project.new", &Value::Null).unwrap();
        let source = controller.execute("graph.add", &json!({"name":"Background", "op":{"kind":"background", "rgba":[0.1,0.2,0.3,1.0], "width":32,"height":24}})).unwrap()["id"].as_u64().unwrap();
        let original = controller.graph().nodes().iter().find(|node| matches!(&node.op, NodeOp::Viewer)).unwrap().id;
        controller.execute("graph.connect", &json!({"from":source,"to":original,"input":0})).unwrap();
        let before = controller.graph().nodes().len();
        let id = controller.execute("graph.add_connected_viewer", &json!({"source":source,"name":"Viewer1"})).unwrap()["id"].as_u64().unwrap();
        assert_eq!(controller.graph().nodes().len(), before + 1);
        assert_eq!(controller.graph().node(original).unwrap().inputs[0], Some(source));
        assert_eq!(controller.graph().node(id).unwrap().inputs[0], Some(source));
        assert_eq!(controller.graph().node(id).unwrap().name, "Viewer1");
        controller.execute("project.undo", &Value::Null).unwrap();
        assert!(controller.graph().node(id).is_none());
        assert_eq!(controller.graph().nodes().len(), before);
        assert_eq!(controller.graph().node(original).unwrap().inputs[0], Some(source));
    }

    #[test]
    fn invalid_source_does_not_add_a_dangling_viewer() {
        let mut controller = Controller::new();
        controller.execute("project.new", &Value::Null).unwrap();
        let original = controller.graph().nodes().iter().find(|node| matches!(&node.op, NodeOp::Viewer)).unwrap().id;
        let before = controller.graph().nodes().len();
        assert!(controller.execute("graph.add_connected_viewer", &json!({"source":original})).is_err());
        assert!(controller.execute("graph.add_connected_viewer", &json!({"source":999999})).is_err());
        assert_eq!(controller.graph().nodes().len(), before);
    }
}
