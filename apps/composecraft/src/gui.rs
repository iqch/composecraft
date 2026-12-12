use composition_core::{ParticleDensity, ParticleEmitterSource, ParticleRenderMode, ParticleAttribute, ParticleSampleChannel, ParticleModifyOperation, FieldVectorMode, PatternSettings, CurveMode, CurveSource, PolyData, ColorMode, Domain, Profile, parse_ofx_controls, BoundaryMode, FitAlign, FitBorderMode, FitMode, Graph, InterpolationMode, MergeFormatSource, MergeOperation, ChannelMathMode, MaskChannel, Node, NodeId, NodeOp, OnscreenControlKind, OnscreenGizmo, OnscreenGizmoLayer, OnscreenGizmoShape};
use eframe::egui;
use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use composecraft_automation::{remoting::RemoteServer, Controller, available_render_workers, display_prepared_viewer, render_preview_snapshot};
#[path = "render_server.rs"]
mod render_server;
use render_server::RenderServer;
use crate::GuiOptions;
use crate::composition::CompositionRuntime;
use crate::fx_session::EffectFileSession;
use crate::diagnostics::{Diagnostics, title_revision_suffix};
#[path = "transient_diagnostics.rs"]
mod transient_diagnostics;
use transient_diagnostics::DiagnosticTap;
use crate::icon_assets::IconAssets;
use composecraft_automation::application_settings;
#[path = "ofx_browser.rs"]
mod ofx_browser;
use ofx_browser::{BrowserAction, OfxBrowser};
#[path = "ofx_layout.rs"]
mod ofx_layout;
#[path = "curve_editor.rs"]
mod curve_editor;
#[path = "graph_layout.rs"]
mod graph_layout;
use ofx_layout::{FieldGroup, ParameterPage};
#[path = "console_ansi.rs"]
mod console_ansi;
#[path = "python_editor.rs"]
mod python_editor;
use python_editor::PythonEditor;
#[path = "timeline_channel.rs"]
mod timeline_channel;
#[path = "performance_diagnostics.rs"]
mod performance_diagnostics;
use timeline_channel::{FrameChanged, FrameSubscription, TimelineChannel};
use composition_engine::{EvaluationContext, NodeExecutionStats};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[path = "gui_document.rs"]
mod gui_document;
use gui_document::{GuiDocument, NodePorts, Port, PortSlot, Side};
use std::sync::{Arc, Mutex};

#[cfg(feature = "python")]
use crate::python::{self, PythonHost};
#[cfg(feature = "python")]
#[path = "python_menu.rs"]
mod python_menu;

// This is the only menu/palette catalog of built-in nodes that can be created.
// Plugin discovery is independent, because unavailable OFX plugins are not creatable.
const CREATE_NODE_TYPES: &[(&str, &str, &str)] = &[
    ("Read", "read", "Img"), ("Write", "write", "Img"), ("Fit", "fit", "Img"), ("Blur", "blur", "Img"), ("Crop", "crop", "Img"), ("Displace", "displace", "Img"), ("Pan", "pan", "Img"), ("Transform", "transform", "Img"), ("Merge", "merge", "Img"), ("RasterMix", "raster_mix", "Img"), ("ChannelMath", "channel_math", "Img"), ("ChannelShuffle", "channel_shuffle", "Img"), ("AlphaMult", "alpha_mult", "Img"), ("Flip", "flip", "Img"), ("4Points", "four_points", "Img"), ("Symmetry", "symmetry", "Img"), ("Line", "line", "Img"),
    ("Solid", "solid", "Draw"), ("Background", "background", "Draw"), ("Checkerboard", "checkerboard", "Draw"), ("Pattern", "pattern", "Draw"), ("Vector Field", "vector_field", "Draw"), ("Shape", "shape", "Draw"),
    ("Gradient (Ramp)", "ramp", "Draw"), ("PolyCurve", "poly_curve", "Draw"), ("Region", "curve_region", "Draw"),
    ("SDF Meta", "sdf_meta", "Draw"),
    ("Grade", "grade", "Clr"), ("ColorCorrect", "color_correct", "Clr"), ("Exposure", "exposure", "Clr"),
    ("Invert", "invert", "Clr"),
    ("Point", "point", "Oth"), ("DataFilter", "data_filter", "Oth"), ("DataMerge", "data_merge", "Oth"),
    ("Particle Emit", "particle_emit", "Oth"), ("Particle Simulate", "particle_simulate", "Oth"), ("Particle Modify", "particle_modify", "Oth"), ("Particle Render", "particle_render", "Oth"),
    ("Diagnostics", "diagnostics", "Oth"), ("Push", "push", "Oth"), ("Pull", "pull", "Oth"), ("ExternalSource", "external_source", "Oth"), ("CurveSelect", "curve_select", "Oth"), ("AnimCurve", "anim_curve", "Oth"), ("Container", "container", "Oth"), ("Viewer", "viewer", "Oth"), ("Output", "output", "Oth"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum PendingAction {
    New,
    Open,
    OpenRecent,
    Revert,
    Import,
    Exit,
}

struct NodeShake {
    node: NodeId,
    started: Instant,
    previous_direction: Option<Vec2>,
    reversals: u8,
    distance: f32,
}

impl NodeShake {
    fn new(node: NodeId) -> Self {
        Self { node, started: Instant::now(), previous_direction: None, reversals: 0, distance: 0.0 }
    }

    fn update(&mut self, displacement: Vec2) -> bool {
        if self.started.elapsed() > Duration::from_millis(500) {
            *self = Self::new(self.node);
        }
        let distance = displacement.length();
        if distance < 4.0 {
            return false;
        }
        let direction = displacement / distance;
        if self.previous_direction.is_some_and(|previous| previous.dot(direction) < -0.45) {
            self.reversals = self.reversals.saturating_add(1);
        }
        self.previous_direction = Some(direction);
        self.distance += distance;
        self.reversals >= 2 && self.distance >= 36.0
    }
}

#[derive(Default)]
struct ViewerFailureGate {
    failed: Option<(NodeId, i32, String)>,
    waiting: Option<(NodeId, i32, String, Instant)>,
}

#[derive(Debug, PartialEq, Eq)]
enum ViewerRenderPermission {
    Run,
    Wait,
    Suppress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewerSpaceAction {
    Start,
    Stop,
    None,
}

impl ViewerFailureGate {
    fn check(&mut self, output: NodeId, frame: i32, key: &str, now: Instant) -> ViewerRenderPermission {
        if let Some((failed_output, failed_frame, failed_key)) = &self.failed {
            if *failed_output == output && *failed_frame == frame {
                if failed_key == key { return ViewerRenderPermission::Suppress; }
                if let Some((pending_output, pending_frame, pending_key, started)) = &self.waiting {
                    if *pending_output == output && *pending_frame == frame && pending_key == key {
                        if now.saturating_duration_since(*started) >= Duration::from_millis(220) {
                            self.waiting = None;
                            return ViewerRenderPermission::Run;
                        }
                        return ViewerRenderPermission::Wait;
                    }
                }
                self.waiting = Some((output, frame, key.to_owned(), now));
                return ViewerRenderPermission::Wait;
            }
        }
        self.waiting = None;
        ViewerRenderPermission::Run
    }

    fn failed(&mut self, output: NodeId, frame: i32, key: String) {
        self.failed = Some((output, frame, key));
        self.waiting = None;
    }

    fn clear(&mut self) {
        self.failed = None;
        self.waiting = None;
    }
}

struct ViewerJob {
    output: NodeId,
    frame: i32,
    key: String,
    trace: bool,
    remote: bool,
    live_writer: bool,
}

struct ViewerImage {
    dimensions: [u32; 2],
    area: [u32; 4],
    image: Option<egui::ColorImage>,
}

struct CropCornerDrag {
    node: NodeId,
    parameter: String,
}

#[derive(Clone, Copy)]
struct CropCornerState {
    bounds: [u32; 4],
    corners: [[f32; 2]; 2],
}

impl CropCornerState {
    fn from_bounds(bounds: [u32; 4]) -> Self {
        Self { bounds, corners: [[bounds[0] as f32, bounds[1] as f32], [bounds[2] as f32, bounds[3] as f32]] }
    }

    fn moved(&mut self, corner: usize, coordinates: [u32; 2], dimensions: [u32; 2]) -> NodeOp {
        self.corners[corner] = [coordinates[0] as f32, coordinates[1] as f32];
        let opposite = self.corners[1 - corner];
        let op = ComposeCraftApp::crop_from_corners(coordinates, [opposite[0] as u32, opposite[1] as u32]);
        self.bounds = ComposeCraftApp::crop_bounds(&op, dimensions).unwrap_or(self.bounds);
        op
    }
}

struct OnscreenDrag {
    node: NodeId,
    parameter: String,
    expected: Value,
    rejected: bool,
}

struct TemporaryViewer {
    graph: Graph,
    viewer: NodeId,
    source: NodeId,
    source_name: String,
    previous_viewer: Option<NodeId>,
    previous_preview: Option<egui::TextureHandle>,
    previous_dimensions: [u32; 2],
    previous_source_area: Option<[u32; 4]>,
    previous_dependency_key: String,
    previous_frame: i32,
    previous_dirty: bool,
}

impl TemporaryViewer {
    fn new(graph: &Graph, source: NodeId, previous_viewer: Option<NodeId>, previous_preview: Option<egui::TextureHandle>, previous_dimensions: [u32; 2], previous_source_area: Option<[u32; 4]>, previous_dependency_key: String, previous_frame: i32, previous_dirty: bool) -> Result<Self, String> {
        let node = graph.node(source).ok_or_else(|| format!("node {source} is missing"))?;
        if node.outputs.is_empty() { return Err(format!("{} has no raster output for temporary Viewer", node.name)); }
        let source_name = node.name.clone();
        let mut preview_graph = graph.clone();
        let viewer = preview_graph.add(NodeOp::Viewer, "Temporary Viewer").map_err(|error| error.to_string())?;
        preview_graph.connect(source, viewer, 0).map_err(|error| error.to_string())?;
        Ok(Self { graph: preview_graph, viewer, source, source_name, previous_viewer, previous_preview, previous_dimensions, previous_source_area, previous_dependency_key, previous_frame, previous_dirty })
    }
}

struct SplitDrag {
    start_size: f32,
    start_axis: f32,
}

impl SplitDrag {
    fn size_at(&self, pointer_axis: f32, direction: f32, max_size: f32) -> f32 {
        (self.start_size + (pointer_axis - self.start_axis) * direction).clamp(0.0, max_size)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum InspectorSplitState {
    InspectorCollapsed,
    WorkspaceCollapsed,
    Expanded(f32),
}

impl InspectorSplitState {
    fn from_drag(width: f32, minimum: f32, maximum: f32) -> Self {
        if width < minimum {
            Self::InspectorCollapsed
        } else if width > maximum {
            Self::WorkspaceCollapsed
        } else {
            Self::Expanded(width)
        }
    }
}

struct SpliceHover {
    inserted: NodeId,
    target: NodeId,
    input: usize,
    started: Instant,
}

struct OfxDiagnostic {
    action: String,
    identifier: String,
    binary: String,
    success: bool,
    detail: String,
}

impl OfxDiagnostic {
    fn transcript(&self) -> String {
        format!("Action: {}\nResult: {}\nPlugin: {}\nBinary: {}\nDetails:\n{}", self.action, if self.success { "Success" } else { "Failure" }, self.identifier, self.binary, self.detail)
    }
}

pub fn start(options: GuiOptions) -> Result<(), Box<dyn std::error::Error>> {
    let controller = Arc::new(Mutex::new(Controller::new()));
    #[cfg(feature = "python")]
    python::install_controller(Arc::clone(&controller));

    let image = image::load_from_memory(include_bytes!("../../../assets/icons/cc-icon.png"))?.into_rgba8();
    let (width, height) = image.dimensions();
    let icon = egui::IconData { rgba: image.into_raw(), width, height };
    let viewport = egui::ViewportBuilder::default().with_inner_size([1320.0, 840.0]).with_min_inner_size([900.0, 600.0]).with_icon(icon);
    // API control and PhotoCraft composition sessions do not imply window stacking.
    // AniCraft effect-file sessions keep their editor above the host; all other
    // launches require --topmost / --always-on-top explicitly.
    let viewport = if options.wants_topmost() { viewport.with_always_on_top() } else { viewport };
    let native_options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        &format!("ComposeCraft GUI{}", title_revision_suffix()),
        native_options,
        Box::new(move |cc| Ok(Box::new(ComposeCraftApp::new(cc, Arc::clone(&controller), options.clone())))),
    )?;
    Ok(())
}

struct ComposeCraftApp {
    controller: Arc<Mutex<Controller>>,
    composition: Option<CompositionRuntime>,
    effect_session: Option<EffectFileSession>,
    composition_mode: bool,
    diagnostics: Diagnostics,
    show_diagnostics: bool,
    diagnostic_taps: Vec<DiagnosticTap>,
    diagnostic_next_id: u64,
    selected_diagnostic: Option<u64>,
    diagnostic_viewer: Option<u64>,
    diagnostic_viewer_revision: Option<u64>,
    diagnostic_sender: std::sync::mpsc::Sender<(u64, u64, String)>,
    diagnostic_receiver: std::sync::mpsc::Receiver<(u64, u64, String)>,
    icon_assets: IconAssets,
    node_positions: HashMap<NodeId, Pos2>,
    root_positions: HashMap<NodeId, Pos2>,
    root_ports: HashMap<NodeId, NodePorts>,
    container_layouts: HashMap<String, gui_document::ContainerGraphLayout>,
    container_path: Vec<NodeId>,
    node_ports: HashMap<NodeId, NodePorts>,
    onscreen_slider_positions: HashMap<NodeId, [f32; 2]>,
    onscreen_ofx_slider_positions: HashMap<(NodeId, String), [f32; 2]>,
    pan_extent_cache: Option<(NodeId, i32, String, [u32; 2])>,
    onscreen_drag: Option<OnscreenDrag>,
    transform_drag_start: Option<(NodeId, String, NodeOp, [f32; 2])>,
    crop_corner_drag: Option<CropCornerDrag>,
    crop_corner_positions: HashMap<NodeId, CropCornerState>,
    drawing_crop_cache: Option<(NodeId, i32, String, Option<[u32; 4]>)>,
    drawing_add_positions: HashMap<NodeId, [f32; 2]>,
    history_ui_sync_pending: bool,
    drawing_color_target: Option<(NodeId, usize, usize)>,
    active_polycurve: HashMap<NodeId, usize>,
    viewer_curve_picker_positions: HashMap<NodeId, Pos2>,
    drawing_color_anchor: Option<Pos2>,
    drawing_weight_drag: Option<(NodeId, usize)>,
    remote_source_preview: Option<egui::TextureHandle>,
    remote_source_size: [u32; 2],
    remote_selected_viewer: Option<NodeId>,
    viewer_background_rgb: [f32; 3],
    show_viewer_background_picker: bool,
    viewer_background_picker_position: Pos2,
    moving_port: Option<(NodeId, PortSlot)>,
    rewire_original: Option<(NodeId, usize)>,
    dragged_node: Option<NodeId>,
    group_drag_node: Option<NodeId>,
    node_shake: Option<NodeShake>,
    shaken_drag: Option<NodeId>,
    spliced_drag: Option<NodeId>,
    splice_hover: Option<SpliceHover>,
    thumbnail_textures: HashMap<NodeId, egui::TextureHandle>,
    thumbnail_failures: HashSet<NodeId>,
    inspector_on_left: bool,
    graph_above_viewer: bool,
    timeline_pinned: bool,
    timeline_at_top: bool,
    viewer_collapsed: bool,
    graph_collapsed: bool,
    inspector_collapsed: bool,
    workspace_collapsed: bool,
    timeline_visible: bool,
    last_playback_step: Instant,
    selected: Option<NodeId>,
    selected_nodes: HashSet<NodeId>,
    marquee_start: Option<Pos2>,
    marquee_base: HashSet<NodeId>,
    marquee_modifiers: egui::Modifiers,
    node_clipboard: Option<Value>,
    paste_generation: u32,
    pending_source: Option<NodeId>,
    pending_source_output: usize,
    pending_input: Option<(NodeId, usize)>,
    timeline_channel: TimelineChannel,
    node_timeline_subscriptions: HashMap<NodeId, FrameSubscription>,
    node_timeline_events: HashMap<NodeId, FrameChanged>,
    playing: bool,
    viewer_space_held: bool,
    play_direction: i32,
    status: String,
    show_console: bool,
    console_active: bool,
    console_floating: bool,
    render_queue_floating: bool,
    python_editor: PythonEditor,
    tool_dock_height: f32,
    tool_dock_drag: Option<SplitDrag>,
    console_log: String,
    preview: Option<egui::TextureHandle>,
    viewer_failure_gate: ViewerFailureGate,
    viewer_server: RenderServer<ViewerImage>,
    viewer_job: Option<ViewerJob>,
    writer_refresh_pending: bool,
    node_diagnostics_display: HashMap<i32, HashMap<NodeId, NodeExecutionStats>>,
    node_diagnostics_visible_frame: Option<i32>,
    performance_diagnostics: performance_diagnostics::PerformanceDiagnostics,
    performance_diagnostics_tab: bool,
    viewer_aborted: Option<(i32, String)>,
    thumbnail_server: RenderServer<egui::ColorImage>,
    thumbnail_job: Option<(NodeId, i32, String, String)>,
    dirty: bool,
    ui_frames: u32,
    last_revision: u64,
    last_graph_revision: u64,
    last_output_key: String,
    thumbnail_keys: HashMap<NodeId, String>,
    remote_server: Option<RemoteServer>,
    remote_error: Option<String>,
    remote_port: u16,
    remote_token: Option<String>,
    show_render_queue: bool,
    project_path: String,
    recent_projects: Vec<String>,
    render_thread_preference: usize,
    recent_target: Option<String>,
    window_title: String,
    last_window_title_check: Instant,
    show_node_search: bool,
    search_anchor: Pos2,
    search_context_target: Option<NodeId>,
    pending_action: Option<PendingAction>,
    loaded_layout_pending: bool,
    exit_authorized: bool,
    show_reference: bool,
    project_settings_draft: Option<composecraft_runtime::ProjectSettings>,
    reference_path: String,
    reference_namespace: String,
    show_ofx: bool,
    ofx_scan: Option<Value>,
    ofx_browser: OfxBrowser,
    ofx_diagnostic: Option<OfxDiagnostic>,
    node_search: String,
    show_find_node: bool,
    find_text: String,
    viewer_node: Option<NodeId>,
    temporary_viewer: Option<TemporaryViewer>,
    last_spatial_preview: Option<NodeId>,
    viewer_channels: &'static str,
    viewer_divisor: u32,
    viewer_fit: bool,
    viewer_zoom: f32,
    viewer_pan: Vec2,
    viewer_middle_pan: bool,
    graph_middle_pan: bool,
    viewer_dimensions: [u32; 2],
    viewer_source_area: Option<[u32; 4]>,
    inspector_tabs: HashMap<NodeId, u8>,
    inspector_blocks: Vec<NodeId>,
    pinned_inspectors: HashSet<NodeId>,
    inspector_activation: HashMap<NodeId, Instant>,
    previous_inspector_selection: Option<NodeId>,
    inspector_scroll_target: Option<NodeId>,
    wire_dragging: bool,
    graph_pan: Vec2,
    graph_zoom: f32,
    curve_editor: curve_editor::CurveEditor,
    curve_tab: bool,
    auto_key: bool,
    context_editor_open: bool,
    graph_size: Vec2,
    graph_canvas: Option<Rect>,
    graph_context_anchor: Option<Pos2>,
    binding_overlay_nodes: HashSet<Option<NodeId>>,
    inspector_drag: Option<SplitDrag>,
    workspace_drag: Option<SplitDrag>,
    inspector_width: f32,
    viewer_height: f32,
    show_rename: bool,
    rename_text: String,
    preset_catalog: HashMap<NodeId, (String, Value)>,
    preset_dialog_node: Option<NodeId>,
    preset_dialog_name: String,
    preset_dialog_suggestion: String,
    preset_dialog_selected: HashSet<String>,
    #[cfg(feature = "python")]
    python: Option<PythonHost>,
    #[cfg(feature = "python")]
    python_initialized: bool,
}

impl ComposeCraftApp {
    fn new(cc: &eframe::CreationContext<'_>, controller: Arc<Mutex<Controller>>, options: GuiOptions) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let (preferences, preferences_error) = match application_settings::initialize() {
            Ok(values) => (values, None),
            Err(error) => (serde_json::Map::new(), Some(error)),
        };
        let render_thread_preference = application_settings::thread_preference(&preferences);
        let effective_workers = if render_thread_preference == 0 { available_render_workers() } else { render_thread_preference };
        controller.lock().expect("controller lock").set_render_workers(effective_workers);
        let recent_projects = preferences.get("recent_projects").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).take(4).map(str::to_owned).collect();
        let viewer_channels = match preferences.get("viewer_channels").and_then(Value::as_str) {
            Some("R") => "R", Some("G") => "G", Some("B") => "B", Some("A") => "A", Some("Y") => "Y", _ => "RGB",
        };
        let viewer_background_rgb = preferences.get("viewer_background_rgb").cloned().and_then(|v| serde_json::from_value::<[f32; 3]>(v).ok()).unwrap_or([0.0; 3]).map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 });
        let (diagnostic_sender, diagnostic_receiver) = std::sync::mpsc::channel();
        let mut app = Self {
            controller,
            composition: None,
            effect_session: None,
            composition_mode: options.composition,
            diagnostics: Diagnostics::default(),
            show_diagnostics: std::env::var_os("CC_DIAG_WINDOW").is_some(),
            diagnostic_taps: Vec::new(),
            diagnostic_next_id: 1,
            selected_diagnostic: None,
            diagnostic_viewer: None,
            diagnostic_viewer_revision: None,
            diagnostic_sender,
            diagnostic_receiver,
            icon_assets: IconAssets::from_environment(),
            node_positions: HashMap::new(),
            root_positions: HashMap::new(),
            root_ports: HashMap::new(),
            container_layouts: HashMap::new(),
            container_path: Vec::new(),
            node_ports: HashMap::new(),
            onscreen_slider_positions: HashMap::new(),
            onscreen_ofx_slider_positions: HashMap::new(),
            pan_extent_cache: None,
            onscreen_drag: None,
            transform_drag_start: None,
            crop_corner_drag: None,
            crop_corner_positions: HashMap::new(),
            drawing_crop_cache: None,
            drawing_add_positions: HashMap::new(),
            history_ui_sync_pending: false,
            drawing_color_target: None,
            active_polycurve: HashMap::new(),
            viewer_curve_picker_positions: HashMap::new(),
            drawing_color_anchor: None,
            drawing_weight_drag: None,
            remote_source_preview: None,
            remote_source_size: [0, 0],
            remote_selected_viewer: None,
            viewer_background_rgb,
            show_viewer_background_picker: false,
            viewer_background_picker_position: Pos2::new(240.0, 140.0),
            moving_port: None,
            rewire_original: None,
            dragged_node: None,
            group_drag_node: None,
            node_shake: None,
            shaken_drag: None,
            spliced_drag: None,
            splice_hover: None,
            thumbnail_textures: HashMap::new(),
            thumbnail_failures: HashSet::new(),
            inspector_on_left: false,
            graph_above_viewer: false,
            timeline_pinned: false,
            timeline_at_top: false,
            viewer_collapsed: false,
            graph_collapsed: false,
            inspector_collapsed: false,
            workspace_collapsed: false,
            timeline_visible: false,
            last_playback_step: Instant::now(),
            selected: None,
            selected_nodes: HashSet::new(),
            marquee_start: None,
            marquee_base: HashSet::new(),
            marquee_modifiers: egui::Modifiers::default(),
            node_clipboard: None,
            paste_generation: 0,
            pending_source: None,
            pending_source_output: 0,
            pending_input: None,
            timeline_channel: TimelineChannel::new(1),
            node_timeline_subscriptions: HashMap::new(),
            node_timeline_events: HashMap::new(),
            playing: false,
            viewer_space_held: false,
            play_direction: 1,
            status: String::new(),
            show_console: false,
            console_active: false,
            console_floating: false,
            render_queue_floating: false,
            python_editor: PythonEditor::new(),
            tool_dock_height: 245.0,
            tool_dock_drag: None,
            console_log: "ComposeCraft Python 3.14 · Script Console\nReady. Ctrl+Enter executes selection or entire script.\n".into(),
            preview: None,
            viewer_failure_gate: ViewerFailureGate::default(),
            viewer_server: RenderServer::new("composecraft-viewer"),
            viewer_job: None,
            writer_refresh_pending: false,
            node_diagnostics_display: HashMap::new(),
            node_diagnostics_visible_frame: None,
            performance_diagnostics: performance_diagnostics::PerformanceDiagnostics::new(),
            performance_diagnostics_tab: false,
            viewer_aborted: None,
            thumbnail_server: RenderServer::new("composecraft-thumbnail"),
            thumbnail_job: None,
            dirty: true,
            ui_frames: 0,
            last_revision: 0,
            last_graph_revision: 0,
            last_output_key: String::new(),
            thumbnail_keys: HashMap::new(),
            remote_server: None,
            remote_error: None,
            remote_port: options.control_port,
            remote_token: options.control_token,
            show_render_queue: false,
            project_path: String::new(),
            recent_projects,
            render_thread_preference,
            recent_target: None,
            window_title: String::new(),
            last_window_title_check: Instant::now(),
            show_node_search: false,
            search_anchor: Pos2::new(160.0, 220.0),
            search_context_target: None,
            pending_action: None,
            loaded_layout_pending: false,
            exit_authorized: false,
            show_reference: false,
            project_settings_draft: None,
            reference_path: String::new(),
            reference_namespace: String::new(),
            show_ofx: false,
            ofx_scan: None,
            ofx_browser: OfxBrowser::default(),
            ofx_diagnostic: None,
            node_search: String::new(),
            show_find_node: false,
            find_text: String::new(),
            viewer_node: None,
            temporary_viewer: None,
            last_spatial_preview: None,
            viewer_channels,
            viewer_divisor: match preferences.get("viewer_divisor").and_then(Value::as_u64) { Some(2) => 2, Some(4) => 4, _ => 1 },
            viewer_fit: true,
            viewer_zoom: 1.0,
            viewer_pan: Vec2::ZERO,
            viewer_middle_pan: false,
            graph_middle_pan: false,
            viewer_dimensions: [0, 0],
            viewer_source_area: None,
            inspector_tabs: HashMap::new(),
            inspector_blocks: Vec::new(),
            pinned_inspectors: HashSet::new(),
            inspector_activation: HashMap::new(),
            previous_inspector_selection: None,
            inspector_scroll_target: None,
            wire_dragging: false,
            graph_pan: Vec2::ZERO,
            graph_zoom: 1.0,
            curve_editor: Default::default(),
            curve_tab: false,
            auto_key: false,
            context_editor_open: false,
            graph_size: Vec2::new(800.0, 340.0),
            graph_canvas: None,
            graph_context_anchor: None,
            binding_overlay_nodes: HashSet::new(),
            inspector_drag: None,
            workspace_drag: None,
            inspector_width: 420.0,
            viewer_height: 340.0,
            show_rename: false,
            rename_text: String::new(),
            preset_catalog: HashMap::new(),
            preset_dialog_node: None,
            preset_dialog_name: String::new(),
            preset_dialog_suggestion: String::new(),
            preset_dialog_selected: HashSet::new(),
            #[cfg(feature = "python")]
            python: None,
            #[cfg(feature = "python")]
            python_initialized: false,
        };
        if let Some(path) = options.effect_file.as_deref() {
            match app.command("project.load", json!({"path":path})) {
                Some(_) => {
                    let locking = app.controller.lock().map_err(|error| error.to_string()).and_then(|mut controller| controller.attach_effect_boundaries());
                    match locking {
                        Ok(()) => {
                            app.restore_ui_document();
                            app.viewer_node = None;
                            app.project_path.clear();
                            app.effect_session = Some(EffectFileSession::new(path, options.effect_title.clone().unwrap_or_else(|| "AniCraft FX".into()), options.effect_raster.as_ref().map(PathBuf::from)));
                            app.status = "Embedded AniCraft FX editor: source raster transfer enabled".into();
                        }
                        Err(error) => app.status = format!("Invalid AniCraft FX script: {error}"),
                    }
                }
                None => app.status = format!("Cannot load AniCraft FX session {path}"),
            }
        } else if options.composition {
            match CompositionRuntime::connect() {
                Ok(session) => {
                    app.diagnostics.push("IPC connection established and initial session graph requested");
                    app.composition = Some(session);
                },
                Err(error) => {
                    app.diagnostics.push(format!("ERROR: IPC connection failed: {error}"));
                    app.status = format!("PhotoCraft Composition: {error}");
                },
            }
        } else {
            app.initialize_document();
        }
        app.rescan_openfx();
        if options.remoting { app.toggle_remoting(); }
        if let Some(error) = preferences_error { app.settings_error(error); }
        else if let Ok(path) = application_settings::path() { app.diagnostics.push(format!("Application settings: {}", path.display())); }
        app
    }

    fn publish_effect_session(&mut self, force: bool) {
        if let Some(session) = &mut self.effect_session {
            if let Ok(controller) = self.controller.lock() {
                if let Err(error) = session.publish(&controller, force) {
                    self.status = format!("AniCraft FX sync failed: {error}");
                }
            }
        }
    }

    fn refresh_window_title(&mut self, ctx: &egui::Context) {
        if !self.window_title.is_empty() && self.last_window_title_check.elapsed() < Duration::from_millis(250) { return; }
        self.last_window_title_check = Instant::now();
        let title = if let Some(session) = &self.effect_session {
            format!("{} — ComposeCraft FX", session.title)
        } else if let Some(session) = &self.composition {
            format!("{} — ComposeCraft GUI", session.title())
        } else {
            let filename = Path::new(&self.project_path).file_name().and_then(|name| name.to_str()).filter(|name| !name.is_empty()).unwrap_or("Untitled");
            let modified = self.controller.lock().expect("controller lock").is_dirty();
            format!("{}{} — ComposeCraft GUI", filename, if modified { " *" } else { "" })
        };
        let title = format!("{title}{}", title_revision_suffix());
        if title != self.window_title {
            self.window_title = title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
    }

    fn context_editor(&mut self, ctx: &egui::Context) {
        let graph = self.controller.lock().expect("controller lock").graph().clone();
        let frame = self.timeline_channel.frame();
        let time = self.timeline_channel.time();
        let original = serde_json::to_string_pretty(graph.context_fields()).unwrap_or_else(|_| "{}".into());
        let draft_id = egui::Id::unique("context-draft");
        let mut draft = ctx.data_mut(|d| d.get_temp::<(String,String)>(draft_id)).filter(|(base,_)| base == &original).map(|(_,text)| text).unwrap_or_else(|| original.clone());
        let mut open = self.context_editor_open;
        let mut apply = None;
        egui::Window::new("Context").open(&mut open).default_width(380.0).show(ctx, |ui| {
            ui.label(format!("frame: {frame}    time: {time:.6}"));
            ui.weak("Additional JSON fields (frame and time are read-only)");
            if let Some(resolved) = self.effect_session.as_ref().and_then(|session| session.resolved_geometry_preview(graph.context_fields(), frame)) {
                if let Some(missing) = resolved.get("geometry:missing") {
                    ui.colored_label(Color32::LIGHT_RED, format!("AniCraft geometry selectors not found: {missing}"));
                }
                egui::CollapsingHeader::new("AniCraft geometry (live preview, read-only)").show(ui, |ui| {
                    ui.monospace(serde_json::to_string_pretty(&resolved).unwrap_or_default());
                });
            }
            if let Ok(context) = composition_core::ContextNode::new(frame,time,graph.context_fields().clone()) {
                for (name,value) in context.parameters() {
                    ui.add(egui::Label::new(format!("{name}: {value}")).sense(Sense::click())).context_menu(|ui| {
                        if ui.button("Copy parameter").clicked() {
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("parameter-clipboard"),(format!("${name}"),value.clone(),String::new()))); ui.close();
                        }
                    });
                }
            }

            ui.add(egui::TextEdit::multiline(&mut draft).code_editor().desired_rows(8).desired_width(f32::INFINITY));
            let parsed = serde_json::from_str::<composition_core::ContextFields>(&draft).map_err(|e| e.to_string()).and_then(|fields| { composition_core::ContextNode::new(frame,time,fields.clone())?; Ok(fields) });
            if let Err(error) = &parsed { ui.colored_label(Color32::LIGHT_RED,error); }
            if ui.add_enabled(parsed.is_ok(),egui::Button::new("Apply")).clicked() { apply = parsed.ok(); }
        });
        self.context_editor_open = open;
        if let Some(fields) = apply {
            let result = self.controller.lock().expect("controller lock").execute("graph.context.set", &json!({"fields":fields}));
            match result { Ok(_) => { self.dirty = true; ctx.data_mut(|d| d.remove::<(String,String)>(draft_id)); }, Err(error) => self.status = error }
        } else { ctx.data_mut(|d| d.insert_temp(draft_id,(original,draft))); }
    }

    fn snapshot(&self) -> Graph {
        self.controller.lock().expect("controller lock").scoped_graph(&self.container_path).unwrap_or_default()
    }

    fn selected_spatial_source(graph: &Graph, selected: Option<NodeId>) -> Option<NodeId> {
        let id = selected?;
        let node = graph.node(id)?;
        (!node.disabled && matches!(node.op, NodeOp::Line { .. } | NodeOp::FourPoints { .. } | NodeOp::Symmetry { .. })).then_some(id)
    }

    fn container_scope_key(&self) -> String {
        self.container_path.iter().map(u64::to_string).collect::<Vec<_>>().join("/")
    }

    fn preserve_graph_layout(&mut self) {
        if self.container_path.is_empty() {
            self.root_positions = self.node_positions.clone();
            self.root_ports = self.node_ports.clone();
            self.container_layouts.insert(String::new(), gui_document::ContainerGraphLayout {
                positions: self.node_positions.iter().map(|(id, point)| (*id, [point.x, point.y])).collect(),
                ports: self.node_ports.clone(),
                pan: [self.graph_pan.x, self.graph_pan.y],
                zoom: self.graph_zoom,
            });
        } else {
            self.container_layouts.insert(self.container_scope_key(), gui_document::ContainerGraphLayout {
                positions: self.node_positions.iter().map(|(id, point)| (*id, [point.x, point.y])).collect(),
                ports: self.node_ports.clone(),
                pan: [self.graph_pan.x, self.graph_pan.y],
                zoom: self.graph_zoom,
            });
        }
    }

    fn navigate_container(&mut self, depth: usize) {
        self.binding_overlay_nodes.clear();
        self.preserve_graph_layout();
        self.container_path.truncate(depth);
        if self.container_path.is_empty() {
            self.node_positions = self.root_positions.clone();
            self.node_ports = self.root_ports.clone();
            if let Some(layout) = self.container_layouts.get("") {
                self.graph_pan = Vec2::new(layout.pan[0], layout.pan[1]);
                self.graph_zoom = if layout.zoom > 0.0 { layout.zoom } else { 1.0 };
            }
        } else {
            let saved = self.container_layouts.get(&self.container_scope_key()).cloned().unwrap_or_default();
            self.node_positions = saved.positions.into_iter().map(|(id, point)| (id, Pos2::new(point[0], point[1]))).collect();
            self.node_ports = saved.ports;
            self.graph_pan = Vec2::new(saved.pan[0], saved.pan[1]);
            self.graph_zoom = if saved.zoom > 0.0 { saved.zoom } else { 1.0 };
        }
        self.clear_selection();
        self.pending_source = None;
        self.pending_input = None;
        self.dragged_node = None;
        self.node_shake = None;
        self.temporary_viewer = None;
        self.cancel_viewer_render();
        self.cancel_thumbnail_render();
        self.dirty = true;
        self.thumbnail_textures.clear();
        self.thumbnail_failures.clear();
    }

    fn enter_container(&mut self, id: NodeId) {
        if !self.snapshot().node(id).is_some_and(|node| matches!(node.op, NodeOp::Container { .. })) { return; }
        self.preserve_graph_layout();
        self.container_path.push(id);
        self.binding_overlay_nodes.clear();
        let saved = self.container_layouts.get(&self.container_scope_key()).cloned().unwrap_or_default();
        self.node_positions = saved.positions.into_iter().map(|(id, point)| (id, Pos2::new(point[0], point[1]))).collect();
        self.node_ports = saved.ports;
        self.graph_pan = Vec2::new(saved.pan[0], saved.pan[1]);
        self.graph_zoom = if saved.zoom > 0.0 { saved.zoom } else { 1.0 };
        self.clear_selection();
        self.pending_source = None;
        self.pending_input = None;
        self.temporary_viewer = None;
        self.cancel_viewer_render();
        self.cancel_thumbnail_render();
        self.dirty = true;
        self.thumbnail_textures.clear();
        self.thumbnail_failures.clear();
    }

    /// Redirect edits of bound parameters into an ephemeral tweak or source key.
    /// Retains all unbound changes in the ordinary graph command and never
    /// persists the overridden destination parameter itself.
    fn bound_parameter_edit(&mut self, method: &str, params: &mut Value) -> Result<bool, String> {
        if !matches!(method, "graph.set_op" | "node.parameter.set" | "ofx.parameter.set") { return Ok(false); }
        let Some(id) = params.get("id").and_then(Value::as_u64) else { return Ok(false); };
        let graph = self.snapshot();
        let Some(node) = graph.node(id) else { return Ok(false); };
        if node.bindings.is_empty() { return Ok(false); }
        let ofx = matches!(node.op, NodeOp::Ofx { .. });
        let old_op = serde_json::to_value(&node.op).map_err(|error| error.to_string())?;
        let mut operation = if method == "graph.set_op" {
            params.get("op").cloned().ok_or("missing edited operation")?
        } else {
            let mut op = old_op.clone();
            let name = params.get("name").and_then(Value::as_str).ok_or("missing parameter name")?;
            let value = params.get("value").cloned().ok_or("missing parameter value")?;
            let field = if ofx { op.get_mut("parameters").and_then(Value::as_object_mut) } else { op.as_object_mut() }.ok_or("malformed edited operation")?;
            field.insert(name.to_owned(), value);
            op
        };
        let frame = self.timeline_channel.frame();
        let time = self.timeline_channel.time();
        let previous = {
            let controller = self.controller.lock().map_err(|error| error.to_string())?;
            let preview = controller.preview_graph(frame)?;
            let scoped = if self.container_path.is_empty() { preview } else { preview.scoped(&self.container_path).map_err(|error| error.to_string())? };
            let context = composition_core::ContextNode::new(frame, time, scoped.context_fields().clone())?;
            scoped.resolved_operation(id, frame, &context).unwrap_or_else(|_| node.op.clone())
        };
        let previous = serde_json::to_value(previous).map_err(|error| error.to_string())?;
        let mut edits = Vec::new();
        for name in node.bindings.keys() {
            if matches!(node.op, NodeOp::AnimCurve { .. }) && name == "time" { continue; }
            let edited = if ofx { operation.get("parameters").and_then(Value::as_object).and_then(|fields| fields.get(name)) } else { operation.get(name) };
            let existing = if ofx { previous.get("parameters").and_then(Value::as_object).and_then(|fields| fields.get(name)) } else { previous.get(name) };
            let authored = if ofx { old_op.get("parameters").and_then(Value::as_object).and_then(|fields| fields.get(name)) } else { old_op.get(name) };
            let explicitly_edited = method == "graph.set_op" || params.get("name").and_then(Value::as_str) == Some(name.as_str());
            if explicitly_edited && edited.is_some() && edited != existing && edited != authored { edits.push((name.to_owned(), edited.cloned().unwrap_or(Value::Null))); }
            // Keep the operation's authored bound field, even when another
            // unbound parameter was edited in the same inspector interaction.
            let old = if ofx { old_op.get("parameters").and_then(Value::as_object).and_then(|params| params.get(name)) } else { old_op.get(name) };
            if let Some(value) = old.cloned() {
                let fields = if ofx { operation.get_mut("parameters").and_then(Value::as_object_mut) } else { operation.as_object_mut() }.ok_or("malformed edited operation")?;
                fields.insert(name.clone(), value);
            }
        }
        if edits.is_empty() {
            if method == "graph.set_op" {
                params["op"] = operation.clone();
                return Ok(operation == old_op);
            }
            return Ok(false);
        }
        // Validate every source before changing the controller's live state.
        let pending = {
            let controller = self.controller.lock().map_err(|error| error.to_string())?;
            let graph = if self.container_path.is_empty() { controller.graph().clone() } else { controller.graph().scoped(&self.container_path).map_err(|error| error.to_string())? };
            for (name, value) in &edits {
                graph.preview_bound_tweak(id, name, value, frame)?;
                if self.auto_key {
                    let mut copy = graph.clone();
                    copy.key_bound_parameter(id, name, value, time)?;
                }
            }
            edits
        };
        for (name, value) in pending {
            self.controller.lock().map_err(|error| error.to_string())?.execute("tweak.preview", &json!({"scope":self.container_path,"id":id,"name":name,"value":value,"frame":frame,"time":time}))?;
        }
        if self.auto_key { self.controller.lock().map_err(|error| error.to_string())?.execute("tweak.commit", &Value::Null)?; }
        self.dirty = true;
        self.viewer_failure_gate.clear();
        self.cancel_viewer_render();
        if method == "graph.set_op" {
            params["op"] = operation.clone();
            Ok(operation == old_op)
        } else { Ok(true) }
    }

    fn command(&mut self, method: &str, mut params: Value) -> Option<Value> {
        match self.bound_parameter_edit(method, &mut params) {
            Ok(true) => { self.status = format!("{method}: tweak accepted"); return Some(json!({"ok":true,"tweak":true})); }
            Ok(false) => {},
            Err(error) => { self.status = format!("{method}: {error}"); return None; }
        }
        let (result, affected) = {
            let mut controller = self.controller.lock().expect("controller lock");
            let viewer = self.viewer_node.or_else(|| controller.graph().nodes().iter().find(|node| matches!(node.op, NodeOp::Viewer)).map(|node| node.id));
            let previous = viewer.map(|output| controller.output_dependency_key(output));
            let result = if !self.container_path.is_empty() && (method.starts_with("graph.") || matches!(method, "ofx.add" | "ofx.parameter.set" | "node.parameter.set" | "node.keyframe.set" | "preset.list" | "preset.suggest" | "preset.save" | "preset.apply")) {
                controller.execute("graph.scope.execute", &json!({ "path": self.container_path, "method": method, "params": params }))
            } else { controller.execute(method, &params) };
            let output = viewer.filter(|output| controller.graph().node(*output).is_some()).or_else(|| controller.graph().nodes().iter().find(|node| matches!(node.op, NodeOp::Viewer)).map(|node| node.id));
            let current = output.map(|output| controller.output_dependency_key(output));
            (result, previous != current)
        };
        match result {
            Ok(result) => {
                if affected && !method.starts_with("render.") && !matches!(method, "ofx.scan" | "ofx.describe" | "preset.list" | "preset.suggest" | "preset.save") { self.dirty = true; }
                self.status = format!("{method}: OK");
                Some(result)
            }
            Err(error) => { self.status = format!("{method}: {error}"); None }
        }
    }

    fn initialize_document(&mut self) {
        let source = Self::startup_file();
        if let Some(path) = source {
            let imported = std::fs::read_to_string(&path).ok().and_then(|contents| serde_json::from_str::<Value>(&contents).ok());
            if let Some(document) = imported {
                if document.get("graph").is_some() && document.get("settings").is_some() {
                    if self.command("project.load", json!({ "path": path.to_string_lossy() })).is_some() { self.restore_ui_document(); self.loaded_layout_pending = true; return; }
                } else {
                    let graph = document.get("graph").cloned().unwrap_or(document);
                    if self.command("graph.import", json!({ "graph": graph })).is_some() {
                        self.after_document_change();
                        return;
                    }
                }
            }
            let error = format!("Unable to load startup graph: {}", path.display());
            self.new_project();
            self.status = error;
            return;
        }
        self.new_project();
    }

    fn startup_file() -> Option<PathBuf> {
        let mut roots = Vec::new();
        if let Ok(cwd) = std::env::current_dir() { roots.push(cwd); }
        if let Ok(executable) = std::env::current_exe() {
            for ancestor in executable.ancestors().take(7) { roots.push(ancestor.to_path_buf()); }
        }
        roots.into_iter().map(|root| root.join("scripts").join("start.json")).find(|candidate| candidate.is_file())
    }

    fn after_document_change(&mut self) {
        self.node_diagnostics_display.clear();
        self.node_diagnostics_visible_frame = None;
        self.performance_diagnostics.clear();
        self.viewer_aborted = None;
        self.timeline_channel.set_frame(self.timeline_channel.frame());
        self.diagnostic_taps.clear(); self.selected_diagnostic = None;
        self.binding_overlay_nodes.clear();
        self.cancel_viewer_render();
        self.cancel_thumbnail_render();
        self.container_path.clear();
        self.container_layouts.clear();
        self.root_positions.clear();
        self.root_ports.clear();
        self.temporary_viewer = None;
        self.last_spatial_preview = None;
        self.node_positions.clear();
        self.node_ports.clear();
        self.onscreen_slider_positions.clear();
        self.onscreen_ofx_slider_positions.clear();
        self.viewer_curve_picker_positions.clear();
        self.pan_extent_cache = None;
        self.drawing_crop_cache = None;
        self.drawing_add_positions.clear();
        self.drawing_color_target = None;
        self.drawing_color_anchor = None;
        self.drawing_weight_drag = None;
        self.onscreen_drag = None;
        self.transform_drag_start = None;
        self.crop_corner_drag = None;
        self.crop_corner_positions.clear();
        self.remote_selected_viewer = None;
        self.remote_source_preview = None;
        self.remote_source_size = [0, 0];
        self.thumbnail_textures.clear();
        self.thumbnail_failures.clear();
        self.thumbnail_keys.clear();
        self.last_output_key.clear();
        self.viewer_failure_gate.clear();
        self.pending_source = None;
        self.pending_input = None;
        self.wire_dragging = false;
        self.rewire_original = None;
        self.dragged_node = None;
        self.group_drag_node = None;
        self.viewer_pan = Vec2::ZERO;
        self.viewer_middle_pan = false;
        self.graph_middle_pan = false;
        self.clear_selection();
        self.pinned_inspectors.clear();
        self.inspector_tabs.clear();
        self.inspector_blocks.clear();
        self.inspector_activation.clear();
        self.previous_inspector_selection = None;
        self.inspector_scroll_target = None;
        self.viewer_node = self.snapshot().nodes().iter().find(|node| matches!(node.op, NodeOp::Viewer)).map(|node| node.id);
        self.dirty = true;
    }

    fn needs_save_confirmation(&self) -> bool {
        if self.effect_session.is_some() { return false; }
        let controller = self.controller.lock().expect("controller lock");
        // The initial empty scene is not an unsaved user edit. In particular,
        // changes to panel positions during initial layout cannot prompt.
        if self.project_path.is_empty() && (controller.is_new_scene_without_edits() || controller.is_pristine_empty_scene()) {
            return false;
        }
        controller.is_dirty()
    }

    fn request_document_action(&mut self, action: PendingAction, ctx: &egui::Context) {
        if self.effect_session.is_some() && action != PendingAction::Exit {
            self.status = "This window edits one embedded AniCraft FX graph".into();
            return;
        }
        self.save_ui_document();
        if self.needs_save_confirmation() { self.pending_action = Some(action); }
        else { self.perform_document_action(action, ctx); }
    }

    fn perform_document_action(&mut self, action: PendingAction, ctx: &egui::Context) {
        match action {
            PendingAction::New => self.new_project(),
            PendingAction::Open => self.open_project(),
            PendingAction::OpenRecent => {
                if let Some(path) = self.recent_target.take() { self.open_project_path(&path); }
            },
            PendingAction::Revert => self.revert_project(),
            PendingAction::Import => self.import_graph_file(),
            PendingAction::Exit => {
                self.exit_authorized = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            },
        }
    }

    fn unsaved_changes_dialog(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending_action else { return };
        egui::Window::new("Unsaved changes").collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label("The project contains unsaved changes.");
            ui.label("Save the project before continuing?");
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() && self.save_project(false) {
                    self.pending_action = None;
                    self.perform_document_action(action, ctx);
                }
                if ui.button("Discard changes").clicked() {
                    self.pending_action = None;
                    self.perform_document_action(action, ctx);
                }
                if ui.button("Cancel").clicked() { self.pending_action = None; }
            });
        });
    }

    fn project_settings_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.project_settings_draft.clone() else { return; };
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new("Project Settings").open(&mut open).resizable(false).default_width(400.0).show(ctx, |ui| {
            ui.horizontal(|ui| { ui.label("Resolution"); Self::number_field(ui, ("project-settings", "width"), &mut draft.width); ui.label("×"); Self::number_field(ui, ("project-settings", "height"), &mut draft.height); });
            ui.horizontal(|ui| { ui.label("Frame range"); Self::number_field(ui, ("project-settings", "first"), &mut draft.first_frame); ui.label("to"); Self::number_field(ui, ("project-settings", "last"), &mut draft.last_frame); });
            ui.horizontal(|ui| { ui.label("FPS"); Self::number_field(ui, ("project-settings", "fps"), &mut draft.frame_rate); });
            ui.weak("These settings define the project canvas, playback speed and Timeline range. A Writer with Force resolution enabled overrides the project size for its own output.");
            let validation = draft.validate();
            if let Err(error) = &validation { ui.colored_label(Color32::LIGHT_RED, error); }
            ui.horizontal(|ui| {
                if ui.add_enabled(validation.is_ok(), egui::Button::new("Apply")).clicked() { apply = true; }
                if ui.button("Cancel").clicked() { cancel = true; }
            });
        });
        if apply {
            if self.command("project.configure", json!(draft)).is_some() {
                let frame = self.timeline_channel.frame().clamp(draft.first_frame, draft.last_frame);
                self.set_timeline_frame(frame);
                self.viewer_failure_gate.clear();
                self.dirty = true;
                self.project_settings_draft = None;
            } else { self.project_settings_draft = Some(draft); }
        } else if !open || cancel { self.project_settings_draft = None; } else { self.project_settings_draft = Some(draft); }
    }

    fn reference_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_reference { return; }
        let mut open = self.show_reference;
        egui::Window::new("Import Reference").open(&mut open).resizable(true).default_width(440.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("...").on_hover_text("Choose project").clicked() {
                    if let Some(path) = rfd::FileDialog::new().add_filter("ComposeCraft project", &["json"]).pick_file() {
                        self.reference_path = path.to_string_lossy().into_owned();
                        if self.reference_namespace.is_empty() { self.reference_namespace = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("reference").chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect(); }
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut self.reference_path).desired_width(f32::INFINITY));
            });
            ui.horizontal(|ui| { ui.label("Namespace"); ui.text_edit_singleline(&mut self.reference_namespace); });
            ui.label("Referenced nodes remain editable but cannot be deleted. Missing nodes become black placeholders on reload.");
            if ui.button("Import Reference").clicked() {
                let path = self.reference_path.clone();
                let namespace = self.reference_namespace.clone();
                if self.command("project.reference.import", json!({ "path": path, "namespace": namespace })).is_some() { self.show_reference = false; }
            }
        });
        if self.show_reference { self.show_reference = open; }
    }

    fn rescan_openfx(&mut self) {
        self.ofx_scan = self.command("ofx.scan", Value::Null);
        if let Some(scan) = &self.ofx_scan {
            self.ofx_browser.set_scan(scan);
        } else {
            self.ofx_diagnostic = Some(OfxDiagnostic { action: "Scan libraries".into(), identifier: "All plugins".into(), binary: "OFX_PLUGIN_PATH and default OpenFX directories".into(), success: false, detail: self.status.clone() });
            self.show_ofx = true;
        }
    }

    fn invoke_openfx(&mut self, identifier: &str, binary: &str, create: bool) {
        self.invoke_openfx_at(identifier, binary, create, None, false);
    }

    fn invoke_openfx_at(&mut self, identifier: &str, binary: &str, create: bool, after: Option<NodeId>, replace: bool) {
        let method = if create { "ofx.add" } else { "ofx.describe" };
        let before = if create && after.is_some() && !replace { Some(self.snapshot()) } else { None };
        let result = self.command(method, json!({ "identifier": identifier, "path": binary, "after": after, "replace": replace }));
        let (success, detail) = match result {
            Some(value) if create => {
                if let Some(node_id) = value.get("id").and_then(Value::as_u64) {
                    if let (Some(source), Some(graph)) = (after, before.as_ref()) {
                        let height = self.snapshot().node(node_id).map_or(graph_layout::NODE_HEIGHT, |inserted| graph_layout::node_height(&inserted.op));
                        graph_layout::place_below(graph, &mut self.node_positions, source, node_id, height);
                    } else if !replace {
                        let position = self.graph_canvas.map(|canvas| {
                            let center = (canvas.center() - canvas.min - self.graph_pan) / self.graph_zoom.max(0.01);
                            Pos2::new(center.x - 84.0, center.y - 40.0)
                        }).unwrap_or(Pos2::new(300.0, 180.0));
                        self.node_positions.insert(node_id, position);
                    }
                    if replace { self.node_ports.remove(&node_id); }
                    self.select_only(node_id);
                    (true, format!("Node #{node_id} created and selected. CPU RGBA rendering is available if this effect supports the implemented host features."))
                } else {
                    self.status = "ofx.add: missing node ID in successful response".into();
                    (false, "The command reported success but did not return a node ID.".to_owned())
                }
            }
            Some(value) => (true, serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string())),
            None => (false, self.status.strip_prefix(&format!("{method}: ")).unwrap_or(&self.status).to_owned()),
        };
        self.ofx_diagnostic = Some(OfxDiagnostic {
            action: if create { "Create node" } else { "Inspect effect" }.into(),
            identifier: identifier.into(),
            binary: binary.into(),
            success,
            detail,
        });
        if !success { self.show_ofx = true; }
    }

    fn pointer_on_layer(rect: Rect, pointer: Option<Pos2>, owner: egui::LayerId, top: Option<egui::LayerId>) -> bool {
        pointer.is_some_and(|position| rect.contains(position) && top == Some(owner))
    }

    fn canvas_owns_pointer(ui: &egui::Ui, rect: Rect) -> bool {
        let pointer = ui.ctx().pointer_hover_pos();
        let top = pointer.and_then(|position| ui.ctx().layer_id_at(position));
        Self::pointer_on_layer(rect, pointer, ui.layer_id(), top)
    }

    fn middle_drag_allowed(active: bool, owns_pointer: bool, pressed: bool, down: bool) -> bool {
        owns_pointer && down && (active || pressed)
    }

    fn openfx_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_ofx { return; }
        let mut open = self.show_ofx;
        egui::Window::new("OpenFX Plugins")
            .id(egui::Id::unique("composecraft-openfx-browser-bounded-r12-16"))
            .open(&mut open)
            .resizable(true)
            .default_size([790.0, 520.0])
            .min_size([500.0, 310.0])
            .show(ctx, |ui| {
                if ui.button("Rescan installed OFX libraries").clicked() { self.rescan_openfx(); }
                ui.small("Click an effect name to create a node. Inspect does not change the graph.");
                ui.separator();
                let panel_height = ofx_browser::panel_height(ui.available_height());
                let mut action = None;
                ui.columns(2, |columns| {
                    let tree_width = columns[0].available_width();
                    columns[0].set_max_width(tree_width);
                    columns[0].set_min_height(panel_height);
                    action = self.ofx_browser.show(&mut columns[0]);
                    let ui = &mut columns[1];
                    let report_width = ui.available_width();
                    ui.set_max_width(report_width);
                    ui.set_min_height(panel_height);
                    ui.heading("Inspector / Diagnostics");
                        let report_height = (ui.available_height() - 12.0).max(90.0);
                        egui::ScrollArea::vertical()
                            .id_salt("composecraft-ofx-inspector-scroll")
                            .auto_shrink([false, false])
                            .max_height(report_height)
                            .show(ui, |ui| {
                                if let Some(diagnostic) = &self.ofx_diagnostic {
                                    ui.horizontal(|ui| {
                                        ui.colored_label(if diagnostic.success { Color32::from_rgb(128, 220, 128) } else { Color32::LIGHT_RED }, if diagnostic.success { "Operation succeeded" } else { "Operation failed" });
                                        if ui.small_button("Copy").on_hover_text("Copy the full OFX diagnostic").clicked() { ui.ctx().copy_text(diagnostic.transcript()); }
                                    });
                                    ui.add(egui::Label::new(ofx_browser::wrap_long_runs(&format!("{}: {}", diagnostic.action, diagnostic.identifier))).wrap());
                                    ui.add(egui::Label::new(ofx_browser::wrap_long_runs(&diagnostic.binary)).wrap());
                                    ui.separator();
                                    ui.add(egui::Label::new(ofx_browser::wrap_long_runs(&diagnostic.detail)).wrap());
                                    if !diagnostic.success { ui.small("The last missing property or suite may be optional. Consult the reported action and status."); }
                                } else {
                                    ui.small("Choose Inspect to view a plugin description here. Creation errors will also appear here.");
                                }
                                if let Some(scan) = &self.ofx_scan {
                                    if let Some(warnings) = scan["warnings"].as_array() {
                                        for warning in warnings.iter().take(8) { ui.add(egui::Label::new(egui::RichText::new(ofx_browser::wrap_long_runs(warning.as_str().unwrap_or(""))).color(Color32::YELLOW)).wrap()); }
                                    }
                                }
                            });
                });
                if let Some(action) = action {
                    match action {
                        BrowserAction::Add { identifier, binary } => self.invoke_openfx(&identifier, &binary, true),
                        BrowserAction::Inspect { identifier, binary } => self.invoke_openfx(&identifier, &binary, false),
                    }
                }
            });
        if self.show_ofx { self.show_ofx = open; }
    }

    fn new_project(&mut self) {
        if self.command("project.new", Value::Null).is_some() {
            self.diagnostic_taps.clear(); self.selected_diagnostic = None;
            self.loaded_layout_pending = false;
            self.after_document_change();
            self.project_path.clear();
            let graph = self.snapshot();
            for (index, node) in graph.nodes().iter().enumerate() {
                self.node_positions.insert(node.id, Self::default_position(index));
            }
            self.save_ui_document();
            if let Ok(mut controller) = self.controller.lock() { controller.accept_new_project_baseline(); }
        }
    }

    fn open_project(&mut self) {
        let dialog = rfd::FileDialog::new().add_filter("ComposeCraft project", &["json"]);
        if let Some(path) = dialog.pick_file() { self.open_project_path(&path.to_string_lossy()); }
    }

    fn settings_error(&mut self, error: String) {
        self.status = format!("Application settings: {error}");
        self.diagnostics.push(&self.status);
    }

    fn save_preference(&mut self, key: &str, value: Value) {
        if let Err(error) = application_settings::set(key, value) { self.settings_error(error); }
    }

    fn record_recent(&mut self, path: &Path) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).to_string_lossy().into_owned();
        self.recent_projects.retain(|previous| previous != &path);
        self.recent_projects.insert(0, path);
        self.recent_projects.truncate(4);
        self.save_preference("recent_projects", json!(self.recent_projects));
    }

    fn remove_recent(&mut self, path: &str) {
        self.recent_projects.retain(|previous| previous != path);
        self.save_preference("recent_projects", json!(self.recent_projects));
    }

    fn select_render_threads(&mut self, preference: usize) {
        self.render_thread_preference = preference;
        let workers = if preference == 0 { available_render_workers() } else { preference };
        self.controller.lock().expect("controller lock").set_render_workers(workers);
        self.cancel_viewer_render();
        self.cancel_thumbnail_render();
        self.viewer_failure_gate.clear();
        self.dirty = true;
        self.save_preference("render_threads", json!(preference));
    }

    fn open_project_path(&mut self, path: &str) {
        if !Path::new(path).is_file() {
            self.remove_recent(path);
            self.status = format!("Project not found: {path}");
            return;
        }
        if self.command("project.load", json!({ "path": path })).is_some() {
            self.diagnostic_taps.clear(); self.selected_diagnostic = None;
            self.project_path = path.to_owned();
            self.timeline_channel.set_frame(self.timeline_channel.frame());
            self.restore_ui_document();
            self.viewer_node = self.snapshot().nodes().iter().find(|node| matches!(node.op, NodeOp::Viewer)).map(|node| node.id);
            self.record_recent(Path::new(path));
            self.loaded_layout_pending = true;
        }
    }

    fn save_project(&mut self, save_as: bool) -> bool {
        if self.effect_session.is_some() {
            self.save_ui_document();
            self.publish_effect_session(true);
            return true;
        }
        let filename = if save_as || self.project_path.is_empty() {
            let suggested_name = Path::new(&self.project_path).file_name().and_then(|name| name.to_str()).unwrap_or("Untitled.json");
            let mut dialog = rfd::FileDialog::new().add_filter("ComposeCraft project", &["json"]).set_file_name(suggested_name);
            if !self.project_path.is_empty() {
                if let Some(folder) = Path::new(&self.project_path).parent() { dialog = dialog.set_directory(folder); }
            }
            dialog.save_file().map(|path| path.to_string_lossy().to_string())
        } else { Some(self.project_path.clone()) };
        if let Some(path) = filename {
            self.save_ui_document();
            if self.command("project.save", json!({ "path": path })).is_some() {
                self.record_recent(Path::new(&path));
                self.project_path = path;
                return true;
            }
        }
        false
    }

    fn revert_project(&mut self) {
        if self.project_path.is_empty() { self.status = "No saved project to revert".into(); return; }
        let path = self.project_path.clone();
        if self.command("project.load", json!({ "path": path })).is_some() {
            self.diagnostic_taps.clear(); self.selected_diagnostic = None;
            self.restore_ui_document();
            self.viewer_node = self.snapshot().nodes().iter().find(|node| matches!(node.op, NodeOp::Viewer)).map(|node| node.id);
            self.loaded_layout_pending = true;
        }
    }

    fn import_graph_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("JSON Graph", &["json"]).pick_file() {
            match std::fs::read_to_string(&path).and_then(|contents| serde_json::from_str::<Value>(&contents).map_err(std::io::Error::other)) {
                Ok(value) => {
                    let graph = value.get("graph").cloned().unwrap_or(value);
                    if self.command("graph.import", json!({ "graph": graph })).is_some() { self.after_document_change(); }
                }
                Err(error) => self.status = format!("Cannot import graph: {error}"),
            }
        }
    }

    fn restore_history_view(&mut self, method: &str) {
        let viewer = self.viewer_node;
        let previous_key = viewer.map(|id| self.controller.lock().expect("controller lock").output_dependency_key(id)).unwrap_or_default();
        let previous_preview = self.preview.clone();
        if self.command(method, Value::Null).is_some() {
            self.restore_ui_document();
            self.history_ui_sync_pending = true;
            let graph = self.snapshot();
            self.viewer_node = viewer.filter(|id| graph.node(*id).is_some()).or_else(|| graph.nodes().iter().find(|node| matches!(node.op, NodeOp::Viewer)).map(|node| node.id));
            if self.effect_session.is_some() {
                self.temporary_viewer = None;
                self.remote_selected_viewer = self.remote_selected_viewer.filter(|id| graph.node(*id).is_some_and(|node| matches!(node.op, NodeOp::Viewer)));
                if self.remote_selected_viewer.is_some() { self.dirty = true; }
                else { self.preview = self.remote_source_preview.clone(); self.viewer_dimensions = self.remote_source_size; self.viewer_source_area = None; self.dirty = false; }
                return;
            }
            let current_key = self.viewer_node.map(|id| self.controller.lock().expect("controller lock").output_dependency_key(id)).unwrap_or_default();
            if previous_key == current_key {
                self.preview = previous_preview;
                self.last_output_key = current_key;
                self.dirty = false;
            }
        }
    }

    fn undo(&mut self) {
        self.restore_history_view("project.undo");
    }

    fn redo(&mut self) {
        self.restore_history_view("project.redo");
    }

    fn add_node(&mut self, label: &str, op: Value) {
        let graph = self.snapshot();
        let label = if graph.nodes().iter().any(|n| n.name == label) {
            (1..).map(|i| format!("{label}{i}")).find(|name| !graph.nodes().iter().any(|n| n.name == *name)).unwrap_or_else(|| label.to_owned())
        } else { label.to_owned() };
        if let Some(result) = self.command("graph.add", json!({ "name": label, "op": op })) {
            if let Some(id) = result["id"].as_u64() {
                self.select_only(id);
                self.node_positions.insert(id, Pos2::new(80.0 + (id % 4) as f32 * 40.0, 80.0 + (id % 6) as f32 * 38.0));
            }
        }
    }

    fn default_position(index: usize) -> Pos2 {
        match index {
            0 => Pos2::new(45.0, 255.0),
            1 => Pos2::new(45.0, 80.0),
            2 => Pos2::new(265.0, 80.0),
            3 => Pos2::new(485.0, 155.0),
            4 => Pos2::new(705.0, 155.0),
            _ => Pos2::new(60.0 + (index % 4) as f32 * 195.0, 40.0 + (index / 4) as f32 * 115.0),
        }
    }

    fn position(&mut self, id: NodeId, index: usize) -> Pos2 {
        *self.node_positions.entry(id).or_insert_with(|| Self::default_position(index))
    }

    fn save_ui_document(&mut self) {
        self.preserve_graph_layout();
        let ui_state = GuiDocument {
            positions: self.root_positions.iter().map(|(id, position)| (*id, [position.x, position.y])).collect(),
            ports: self.root_ports.clone(),
            container_layouts: self.container_layouts.clone(),
            inspector_width: self.inspector_width,
            viewer_height: self.viewer_height,
            inspector_on_left: self.inspector_on_left,
            graph_above_viewer: self.graph_above_viewer,
            timeline_pinned: self.timeline_pinned,
            timeline_at_top: self.timeline_at_top,
            viewer_collapsed: self.viewer_collapsed,
            graph_collapsed: self.graph_collapsed,
            inspector_collapsed: self.inspector_collapsed,
            workspace_collapsed: self.workspace_collapsed,
            tool_dock_height: self.tool_dock_height,
            console_visible: self.show_console,
            editor_tab: if self.performance_diagnostics_tab && Self::performance_diagnostics_enabled() { 3 } else if self.console_active { 2 } else if self.curve_tab { 1 } else { 0 },
            render_queue_visible: self.show_render_queue,
            active_tool_tab: 1,
            pinned_inspectors: {
                let mut ids: Vec<_> = self.pinned_inspectors.iter().copied().collect();
                ids.sort_unstable();
                ids
            },
            inspector_tabs: self.inspector_tabs.clone(),
            onscreen_slider_positions: self.onscreen_slider_positions.clone(),
        };
        if let Ok(value) = serde_json::to_value(ui_state) {
            if let Ok(mut controller) = self.controller.lock() {
                if controller.execute("project.ui.get", &Value::Null).ok().as_ref() != Some(&value) { let _ = controller.execute(if self.history_ui_sync_pending { "project.ui.sync" } else { "project.ui.set" }, &value); }
            }
        }
    }

    fn restore_ui_document(&mut self) {
        self.binding_overlay_nodes.clear();
        if let Some(value) = self.command("project.ui.get", Value::Null) {
            if let Ok(doc) = serde_json::from_value::<GuiDocument>(value) {
                self.container_path.clear();
                self.node_positions = doc.positions.into_iter().map(|(id, point)| (id, Pos2::new(point[0], point[1]))).collect();
                self.node_ports = doc.ports;
                self.root_positions = self.node_positions.clone();
                self.root_ports = self.node_ports.clone();
                self.container_layouts = doc.container_layouts;
                self.onscreen_slider_positions = doc.onscreen_slider_positions;
                self.onscreen_drag = None;
                self.inspector_width = doc.inspector_width;
                self.viewer_height = doc.viewer_height;
                self.inspector_on_left = doc.inspector_on_left;
                self.graph_above_viewer = doc.graph_above_viewer;
                self.timeline_pinned = doc.timeline_pinned;
                self.timeline_at_top = doc.timeline_at_top;
                self.viewer_collapsed = doc.viewer_collapsed;
                self.graph_collapsed = doc.graph_collapsed;
                self.inspector_collapsed = false;
                self.workspace_collapsed = false;
                self.inspector_width = self.inspector_width.max(180.0);
                let graph = self.snapshot();
                self.inspector_tabs = doc.inspector_tabs.into_iter().filter(|(id, _)| graph.node(*id).is_some()).collect();
                self.pinned_inspectors = doc.pinned_inspectors.into_iter().filter(|id| graph.node(*id).is_some()).collect();
                let mut pinned: Vec<_> = self.pinned_inspectors.iter().copied().collect();
                pinned.sort_unstable();
                self.inspector_blocks = pinned;
                self.previous_inspector_selection = None;
                self.inspector_activation.clear();
                self.inspector_scroll_target = None;
                self.tool_dock_height = doc.tool_dock_height;
                self.show_console = doc.console_visible;
                self.console_active = doc.console_visible && (doc.editor_tab == 2 || (doc.editor_tab == 0 && doc.active_tool_tab == 0));
                self.curve_tab = doc.editor_tab == 1;
                self.performance_diagnostics_tab = doc.editor_tab == 3 && Self::performance_diagnostics_enabled();
                self.show_render_queue = doc.render_queue_visible;
                self.console_floating = false;
                self.render_queue_floating = false;
            }
        }
        self.cancel_viewer_render();
        self.cancel_thumbnail_render();
        self.thumbnail_textures.clear();
        self.thumbnail_failures.clear();
        self.clear_selection();
        self.viewer_node = None;
        self.dirty = true;
    }

    fn duplicate_selected(&mut self) {
        let Some(id) = self.selected else { return; };
        if let Some(result) = self.command("graph.duplicate", json!({ "id": id })) {
            if let Some(new_id) = result["id"].as_u64() {
                let old = self.node_positions.get(&id).copied().unwrap_or(Pos2::new(100.0, 100.0));
                self.node_positions.insert(new_id, old + Vec2::new(36.0, 48.0));
                if let Some(layout) = self.node_ports.get(&id).cloned() { self.node_ports.insert(new_id, layout); }
                self.select_only(new_id);
            }
        }
    }

    fn port_at(rect: Rect, port: Port) -> Pos2 {
        match port.side {
            Side::Top => Pos2::new(rect.left() + rect.width() * port.t, rect.top()),
            Side::Right => Pos2::new(rect.right(), rect.top() + rect.height() * port.t),
            Side::Bottom => Pos2::new(rect.left() + rect.width() * port.t, rect.bottom()),
            Side::Left => Pos2::new(rect.left(), rect.top() + rect.height() * port.t),
        }
    }

    fn port_nearest(rect: Rect, position: Pos2) -> (Side, f32) {
        let distances = [
            (Side::Top, (position.y - rect.top()).abs()),
            (Side::Right, (position.x - rect.right()).abs()),
            (Side::Bottom, (position.y - rect.bottom()).abs()),
            (Side::Left, (position.x - rect.left()).abs()),
        ];
        let side = distances.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).map(|entry| entry.0).unwrap_or(Side::Top);
        let t = match side {
            Side::Top | Side::Bottom => ((position.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0),
            Side::Right | Side::Left => ((position.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0),
        };
        (side, t)
    }

    fn wire_route(from: Pos2, _source: Side, to: Pos2, _destination: Side, _zoom: f32) -> Vec<Pos2> {
        vec![from, to]
    }

    fn wire_arrow(painter: &egui::Painter, from: Pos2, to: Pos2, zoom: f32) {
        let vector = to - from;
        let distance = vector.length();
        if distance < 18.0 { return; }
        let direction = vector / distance;
        let orthogonal = Vec2::new(-direction.y, direction.x);
        let tip = to - direction * (8.0 * zoom).max(5.0);
        let base = tip - direction * (11.0 * zoom).max(7.0);
        let wing = (5.0 * zoom).max(3.5);
        let stroke = Stroke::new((2.6 * zoom).max(2.0), Color32::from_rgb(183, 207, 221));
        painter.line_segment([base + orthogonal * wing, tip], stroke);
        painter.line_segment([base - orthogonal * wing, tip], stroke);
    }

    // None denotes the implicit Context, not an image port. Resolve node names
    // exactly as the parameter resolver does (including ambiguity rejection).
    fn binding_overlay_edges(graph: &Graph, shown: &HashSet<Option<NodeId>>) -> BTreeSet<(Option<NodeId>, NodeId)> {
        let mut edges = BTreeSet::new();
        for consumer in graph.nodes() {
            for binding in consumer.bindings.values() {
                for expression in binding.split(',').map(str::trim).filter(|value| !value.is_empty()) {
                    let provider = if expression.starts_with('$') {
                        None
                    } else {
                        let name = expression.rsplit_once('.').map_or(expression, |(name, _)| name);
                        if name.is_empty() || name.starts_with('$') { continue; }
                        let mut candidates = graph.nodes().iter().filter(|node| node.name == name);
                        let Some(node) = candidates.next() else { continue; };
                        if candidates.next().is_some() || node.id == consumer.id { continue; }
                        Some(node.id)
                    };
                    if shown.contains(&provider) || shown.contains(&Some(consumer.id)) {
                        edges.insert((provider, consumer.id));
                    }
                }
            }
        }
        edges
    }

    fn binding_arrow(painter: &egui::Painter, source: Rect, destination: Rect, zoom: f32) {
        let delta = destination.center() - source.center();
        if delta.length_sq() < 1.0 { return; }
        let direction = delta.normalized();
        let edge = |r: Rect| {
            let half = r.size() * 0.5;
            (half.x / direction.x.abs().max(1e-6)).min(half.y / direction.y.abs().max(1e-6))
        };
        let from = source.center() + direction * edge(source);
        let to = destination.center() - direction * edge(destination);
        if (to - from).dot(direction) < 6.0 { return; }
        let color = Color32::from_rgb(215, 150, 255);
        let stroke = Stroke::new((1.6 * zoom).clamp(1.5, 3.0), color);
        painter.line_segment([from, to], stroke);
        let wing = Vec2::new(-direction.y, direction.x) * (5.0 * zoom).clamp(4.0, 9.0);
        let base = to - direction * (11.0 * zoom).clamp(8.0, 18.0);
        painter.line_segment([base + wing, to], stroke);
        painter.line_segment([base - wing, to], stroke);
    }

    fn output_socket_channels(graph: &Graph, node: &Node, index: usize, depth: usize) -> std::collections::BTreeMap<String, &'static str> {
        if depth >= 64 { return Default::default(); }
        let registry = composition_node_registry::NodeRegistry::builtin();
        let mut channels: std::collections::BTreeMap<String, &'static str> = registry.get(&node.op).and_then(|kernel| kernel.output_descriptions(node).get(index).cloned()).map(|output| output.channels.into_iter().filter_map(|channel| channel.contract.data_family().map(|family| (channel.name, family))).collect()).unwrap_or_default();
        let slot = if node.disabled { Some(0) } else { match &node.op {
            NodeOp::Merge { operation: MergeOperation::Transient, .. } => Some(0),
            NodeOp::Merge { format_source, swap, .. } => Some(format_source.input_index() ^ (*swap as usize)),
            NodeOp::ChannelMath { .. } | NodeOp::RasterMix { .. } | NodeOp::ChannelShuffle { .. } | NodeOp::AlphaMult { .. } | NodeOp::Flip { .. } | NodeOp::FourPoints { .. } | NodeOp::Symmetry { .. } | NodeOp::Line { .. } => Some(0),
            NodeOp::Over => Some(1),
            NodeOp::PolyCurve { curve_source: CurveSource::Input, .. } => Some(0),
            NodeOp::Shape { options, .. } | NodeOp::Ramp { options, .. } | NodeOp::PolyCurve { options, .. } if options.apply => Some(0),
            NodeOp::ParticleModify { .. } | NodeOp::Blur { .. } | NodeOp::Fit { .. } | NodeOp::Pan { .. } | NodeOp::Transform { .. } | NodeOp::Crop { .. } | NodeOp::Displace { .. } | NodeOp::Grade { .. } | NodeOp::ColorCorrect { .. } | NodeOp::Exposure { .. } | NodeOp::Invert | NodeOp::Output | NodeOp::Placeholder { .. } => Some(0),
            _ => None,
        }};
        if let Some(slot) = slot { if let Some(source) = node.inputs.get(slot).copied().flatten().and_then(|id| graph.node(id)) {
            let upstream = Self::output_socket_channels(graph, source, node.input_outputs.get(slot).copied().unwrap_or(0), depth+1);
            if node.disabled { channels = upstream; } else {
                let polycurve = matches!(&node.op, NodeOp::PolyCurve { .. });
                let input_curve = matches!(&node.op, NodeOp::PolyCurve { curve_source: CurveSource::Input, .. });
                let apply = node.op.generator_options().is_some_and(|options| options.apply);
                for (name, family) in upstream {
                    let spline = matches!(name.as_str(), "spline.width" | "spline.offset" | "spline.opacity");
                    if polycurve && !(input_curve && spline || index == 0 && apply && !spline) { continue; }
                    channels.entry(name).or_insert(family);
                }
            }
        }}
        channels
    }

    fn output_socket_color(channels: &std::collections::BTreeMap<String, &'static str>) -> Color32 {
        let families: BTreeSet<&str> = channels.values().copied().collect();
        if families.len() != 1 { return Color32::WHITE; }
        match families.iter().next().copied() {
            Some("raster") => Color32::from_rgb(221, 181, 101),
            Some("curve") => Color32::from_rgb(107, 205, 239),
            Some("spline") => Color32::from_rgb(109, 206, 165),
            Some("ramp") => Color32::from_rgb(213, 146, 237),
            Some("static") => Color32::from_rgb(145, 191, 154),
            Some("int2") => Color32::from_rgb(115, 157, 235),
            Some("animated") => Color32::from_rgb(228, 127, 110),
            Some("binary") => Color32::from_rgb(156, 163, 176),
            _ => Color32::WHITE,
        }
    }

    fn output_socket_tooltip(node: &Node, index: usize, channels: &std::collections::BTreeMap<String, &'static str>) -> String {
        let mut lines = Vec::new();
        if let Some(port) = node.outputs.get(index) { if !port.name.is_empty() && !matches!(port.name.as_str(), "RGBA" | "raster" | "Other") { lines.push(port.name.clone()); } }
        lines.extend(channels.keys().cloned());
        if lines.is_empty() { "No declared channels".into() } else { lines.join("\n") }
    }

    fn distance_to_segment(point: Pos2, from: Pos2, to: Pos2) -> f32 {
        let delta = to - from;
        let length_squared = delta.length_sq();
        if length_squared <= f32::EPSILON { return point.distance(from); }
        let t = ((point - from).dot(delta) / length_squared).clamp(0.0, 1.0);
        point.distance(from + delta * t)
    }

    fn wire_crosses_rect(points: &[Pos2], rect: Rect) -> bool {
        points.windows(2).any(|segment| {
            let a = segment[0];
            let b = segment[1];
            if rect.contains(a) || rect.contains(b) { return true; }
            let d = b - a;
            let edges = [(-d.x, a.x - rect.left()), (d.x, rect.right() - a.x), (-d.y, a.y - rect.top()), (d.y, rect.bottom() - a.y)];
            let mut minimum = 0.0_f32;
            let mut maximum = 1.0_f32;
            for (slope, distance) in edges {
                if slope.abs() < 1e-6 {
                    if distance < 0.0 { return false; }
                } else {
                    let t = distance / slope;
                    if slope < 0.0 { minimum = minimum.max(t); } else { maximum = maximum.min(t); }
                    if minimum > maximum { return false; }
                }
            }
            true
        })
    }

    fn class_color(op: &NodeOp) -> Color32 {
        match op {
            NodeOp::Read { .. } | NodeOp::ExternalSource { .. } | NodeOp::Write { .. } => Color32::from_rgb(99, 93, 71),
            NodeOp::Merge { .. } | NodeOp::ChannelMath { .. } | NodeOp::RasterMix { .. } | NodeOp::Over => Color32::from_rgb(69, 106, 68),
            NodeOp::Push { .. } | NodeOp::Pull { .. } | NodeOp::ParticleEmit { .. } | NodeOp::ParticleSimulate { .. } | NodeOp::ParticleModify { .. } | NodeOp::ParticleRender { .. } => Color32::from_rgb(85, 89, 145),
            NodeOp::Blur { .. } | NodeOp::Grade { .. } | NodeOp::ColorCorrect { .. } | NodeOp::Exposure { .. } | NodeOp::Invert | NodeOp::Pan { .. } | NodeOp::Transform { .. } | NodeOp::Crop { .. } | NodeOp::Displace { .. } | NodeOp::ChannelShuffle { .. } | NodeOp::AlphaMult { .. } | NodeOp::Flip { .. } | NodeOp::FourPoints { .. } | NodeOp::Symmetry { .. } | NodeOp::Line { .. } => Color32::from_rgb(147, 98, 43),
            NodeOp::Background { .. } | NodeOp::Checkerboard { .. } | NodeOp::Pattern { .. } | NodeOp::VectorField { .. } | NodeOp::Solid { .. } | NodeOp::Fit { .. } | NodeOp::Shape { .. } | NodeOp::Ramp { .. } | NodeOp::PolyCurve { .. } | NodeOp::CurveRegion { .. } | NodeOp::SdfMeta { .. } => Color32::from_rgb(74, 80, 85),
            NodeOp::Viewer | NodeOp::Output => Color32::from_rgb(77, 84, 106),
            NodeOp::Ofx { .. } => Color32::from_rgb(71, 85, 116),
            NodeOp::Container { .. } => Color32::from_rgb(96, 70, 120),
            NodeOp::ContainerInput { .. } | NodeOp::ContainerOutput { .. } => Color32::from_rgb(90, 95, 112),
            NodeOp::Placeholder { .. } => Color32::from_rgb(110, 48, 48),
            _ => Color32::from_rgb(74, 80, 85),
        }
    }

    fn brighten(color: Color32, factor: f32) -> Color32 {
        Color32::from_rgb((color.r() as f32 * factor).min(255.0) as u8, (color.g() as f32 * factor).min(255.0) as u8, (color.b() as f32 * factor).min(255.0) as u8)
    }

    fn thumbnail_fit_bounds(source: [u32; 2], target: [usize; 2]) -> Option<[usize; 4]> {
        if source[0] == 0 || source[1] == 0 || target[0] == 0 || target[1] == 0 { return None; }
        let scale = (target[0] as f64 / source[0] as f64).min(target[1] as f64 / source[1] as f64);
        let width = ((source[0] as f64 * scale).round() as usize).clamp(1, target[0]);
        let height = ((source[1] as f64 * scale).round() as usize).clamp(1, target[1]);
        Some([(target[0] - width) / 2, (target[1] - height) / 2, width, height])
    }

    fn source_thumbnail(source: [u32; 2], pixels: &[u8]) -> Option<egui::ColorImage> {
        let count = (source[0] as usize).checked_mul(source[1] as usize)?.checked_mul(4)?;
        if count != pixels.len() { return None; }
        let width = 148_usize;
        let height = 75_usize;
        let fit = Self::thumbnail_fit_bounds(source, [width, height])?;
        let mut result = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let checker = if (x / 8 + y / 8) % 2 == 0 { 0.22 } else { 0.4 };
                let sample = if x >= fit[0] && y >= fit[1] && x < fit[0] + fit[2] && y < fit[1] + fit[3] {
                    let px = ((x - fit[0]) as u64 * source[0] as u64 / fit[2] as u64) as usize;
                    let py = ((y - fit[1]) as u64 * source[1] as u64 / fit[3] as u64) as usize;
                    pixels.get((py * source[0] as usize + px) * 4..).and_then(|data| data.get(..4))
                } else { None };
                let alpha = sample.map_or(0.0, |rgba| rgba[3] as f32 / 255.0);
                for channel in 0..3 {
                    let value = sample.map_or(0.0, |rgba| rgba[channel] as f32 / 255.0);
                    result.push(((value * alpha + checker * (1.0 - alpha)) * 255.0).round() as u8);
                }
                result.push(255);
            }
        }
        Some(egui::ColorImage::from_rgba_unmultiplied([width, height], &result))
    }

    fn cancel_thumbnail_render(&mut self) {
        self.thumbnail_server.cancel();
        self.thumbnail_job = None;
    }

    fn poll_thumbnail_render(&mut self, ctx: &egui::Context) {
        let Some(result) = self.thumbnail_server.take() else { return; };
        let Some((id, frame, key, scope)) = self.thumbnail_job.take() else { return; };
        if scope != self.container_scope_key() { return; }
        let graph = self.snapshot();
        let Some(node) = graph.node(id) else { return; };
        if matches!(node.op, NodeOp::Ramp { .. }) && frame != self.timeline_channel.frame() { return; }
        let current_key = format!("{}:{frame}", self.controller.lock().expect("controller lock").transient_output_dependency_key(&graph, id));
        if key != current_key { return; }
        self.thumbnail_keys.insert(id, key);
        match result {
            Ok(image) => {
                self.thumbnail_failures.remove(&id);
                self.thumbnail_textures.insert(id, ctx.load_texture(format!("node-preview-{id}"), image, egui::TextureOptions::LINEAR));
            }
            Err(_) => { self.thumbnail_textures.remove(&id); self.thumbnail_failures.insert(id); }
        }
    }

    fn make_thumbnail(&mut self, ctx: &egui::Context, id: NodeId, frame_number: i32) {
        self.poll_thumbnail_render(ctx);
        let graph = self.snapshot();
        let (key, settings, workers) = {
            let controller = self.controller.lock().expect("controller lock");
            (format!("{}:{frame_number}", controller.transient_output_dependency_key(&graph, id)), controller.settings().clone(), controller.render_workers())
        };
        if self.thumbnail_keys.get(&id).is_some_and(|previous| previous == &key) && (self.thumbnail_textures.contains_key(&id) || self.thumbnail_failures.contains(&id)) { return; }
        // Thumbnails are opportunistic: never enqueue an unbounded list or compete
        // for new jobs while a Viewer request is pending.
        if self.viewer_server.has_work() || self.thumbnail_server.has_work() { return; }
        let float_input = self.effect_session.as_ref().and_then(|session| session.float_raster().map(|(width, height, frame, pixels)| (*width, *height, *frame, pixels.clone(), session.native_curves().to_vec())));
        let graph = if let Some(path) = self.effect_session.as_ref().and_then(EffectFileSession::raster_path).filter(|_| float_input.is_none()) {
            match Self::remote_preview_graph(&graph, path) { Ok(graph) => graph, Err(_) => return }
        } else { graph };
        self.thumbnail_job = Some((id, frame_number, key, self.container_scope_key()));
        self.thumbnail_server.submit(ctx, move |cancelled| {
            if let Some((width, height, host_frame, pixels, curves)) = float_input {
                let rendered = composecraft_runtime::render_branch_with_native_curves(&graph, id, width, height, host_frame, &pixels, &curves)?;
                Ok(Self::thumbnail_image(&rendered.image))
            } else {
                let (frame, _) = render_preview_snapshot(&graph, &settings, id, frame_number, workers.min(2), cancelled)?;
                Ok(Self::thumbnail_image(&frame))
            }
        });
    }

    fn thumbnail_image(frame: &composition_core::Frame) -> egui::ColorImage {
        let width = 148_usize;
        let height = 75_usize;
        let fit = Self::thumbnail_fit_bounds([frame.width, frame.height], [width, height]);
        let mut rgba = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let color = fit.and_then(|[left, top, fitted_width, fitted_height]| {
                    if x < left || y < top || x >= left + fitted_width || y >= top + fitted_height { return None; }
                    let px = ((x - left) as u64 * frame.width as u64 / fitted_width as u64) as u32;
                    let py = ((y - top) as u64 * frame.height as u64 / fitted_height as u64) as u32;
                    frame.pixel(px, py).map(|pixel| pixel.straight())
                }).unwrap_or([0.0; 4]);
                let checker = if (x / 8 + y / 8) % 2 == 0 { 0.22 } else { 0.4 };
                for channel in &color[..3] {
                    rgba.push(((Self::display_srgb(*channel) * color[3] + checker * (1.0 - color[3])) * 255.0).round() as u8);
                }
                rgba.push(255);
            }
        }
        egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba)
    }

    fn display_srgb(value: f32) -> f32 {
        let value = value.clamp(0.0, 1.0);
        if value <= 0.0031308 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }
    }

    fn viewer_preview_size(width: u32, height: u32, divisor: u32) -> [u32; 2] {
        let divisor = match divisor { 2 => 2, 4 => 4, _ => 1 };
        [width.div_ceil(divisor).max(1), height.div_ceil(divisor).max(1)]
    }

    fn viewer_rgba_image(width: u32, height: u32, rgba: &[u8], divisor: u32) -> egui::ColorImage {
        let [w, h] = Self::viewer_preview_size(width, height, divisor);
        if [w, h] == [width, height] { return egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba); }
        let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h { for x in 0..w {
            let sx = x as u64 * width as u64 / w as u64;
            let sy = y as u64 * height as u64 / h as u64;
            let index = ((sy * width as u64 + sx) * 4) as usize;
            pixels.extend_from_slice(&rgba[index..index + 4]);
        } }
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels)
    }

    fn rendered_frame_image(frame: &composition_core::Frame, channels: &str, divisor: u32) -> egui::ColorImage {
                let [width, height] = Self::viewer_preview_size(frame.width, frame.height, divisor);
                let mut pixels = Vec::with_capacity((width * height * 4) as usize);
                for y in 0..height {
                    for x in 0..width {
                        let source_x = x as u64 * frame.width as u64 / width as u64;
                        let source_y = y as u64 * frame.height as u64 / height as u64;
                        let straight = frame.pixel(source_x as u32, source_y as u32).map(|pixel| pixel.straight()).unwrap_or([0.0; 4]);
                        let checker = if (source_x / 16 + source_y / 16) % 2 == 0 { 0.24 } else { 0.33 };
                        let rgb = match channels {
                            "R" => [straight[0]; 3],
                            "G" => [straight[1]; 3],
                            "B" => [straight[2]; 3],
                            "A" => [straight[3]; 3],
                            "Y" => [straight[0] * 0.2126 + straight[1] * 0.7152 + straight[2] * 0.0722; 3],
                            _ => [straight[0], straight[1], straight[2]],
                        };
                        for channel in rgb {
                            let displayed = if channels == "A" { channel } else { channel * straight[3] + checker * (1.0 - straight[3]) };
                            let encoded = if channels == "A" { displayed.clamp(0.0, 1.0) } else { Self::display_srgb(displayed) };
                            pixels.push((encoded * 255.0).round() as u8);
                        }
                        pixels.push(255);
                    }
                }
                let image = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &pixels);
                image
    }

    fn available_native_curve_names(&self) -> Vec<String> {
        let files = self.effect_session.as_ref().map(|session| session.native_curves().to_vec())
            .or_else(|| self.composition.as_ref().and_then(|session| session.native_curves()).map(|curves| curves.as_ref().clone()))
            .unwrap_or_default();
        let mut names: Vec<String> = files.iter().map(|file| composition_core::native_curve_name(file).to_owned()).filter(|name| !name.is_empty()).collect();
        names.sort();
        names.dedup();
        names
    }

    fn incoming_native_curve_names(&self, input: Option<NodeId>) -> Vec<String> {
        let mut names = self.available_native_curve_names();
        let graph = self.snapshot();
        let mut cursor = input;
        let mut visited = std::collections::HashSet::new();
        if cursor.is_none() { return Vec::new(); }
        while let Some(id) = cursor {
            if !visited.insert(id) { break; }
            let Some(source) = graph.node(id) else { break; };
            match &source.op {
                NodeOp::ExternalSource { excluded } => {
                    names.retain(|name| !excluded.contains(name));
                    break;
                }
                NodeOp::CurveSelect { excluded } => {
                    names.retain(|name| !excluded.contains(name));
                    cursor = source.inputs.first().copied().flatten();
                }
                _ => break,
            }
        }
        names
    }

    fn curve_selection_editor(ui: &mut egui::Ui, node: NodeId, names: &[String], excluded: &mut Vec<String>) -> bool {
        ui.strong(format!("Native curves ({})", names.len()));
        if names.is_empty() { ui.weak("No native curves received for this frame. The host must send the curves channel."); }
        let mut changed = false;
        ui.horizontal(|ui| {
            if ui.small_button("All").clicked() { changed |= !excluded.is_empty(); excluded.clear(); }
            if ui.small_button("None").clicked() {
                for name in names { if !excluded.contains(name) { excluded.push(name.clone()); changed = true; } }
            }
        });
        egui::ScrollArea::vertical().id_salt(("native-curve-select", node)).max_height(220.0).show(ui, |ui| {
            for name in names {
                let mut checked = !excluded.contains(name);
                if ui.checkbox(&mut checked, name).changed() {
                    changed = true;
                    if checked { excluded.retain(|item| item != name); }
                    else { excluded.push(name.clone()); }
                }
            }
        });
        changed
    }

    fn remote_preview_graph(graph: &Graph, source: &Path) -> Result<Graph, String> {
        let input = graph.nodes().iter().find(|node| node.name == composecraft_runtime::INPUT_NAME && matches!(node.op, NodeOp::Read { .. } | NodeOp::ImageInput | NodeOp::ExternalSource { .. })).ok_or("AC_LAYER is missing")?.id;
        let mut preview = graph.clone();
        let op = NodeOp::Read { filename: source.to_string_lossy().into_owned(), first_frame: -99999, last_frame: 99999, before: composition_core::BoundaryMode::Hold, after: composition_core::BoundaryMode::Hold };
        preview.set_op(input, op).map_err(|error| error.to_string())?;
        // The external source has three outputs; file-based preview contains only raster.
        // Reconnect combined/raster consumers to Read output 0 and disconnect curves-only links.
        if matches!(graph.node(input).map(|node| &node.op), Some(NodeOp::ExternalSource { .. })) {
            let connections: Vec<_> = preview.nodes().iter().flat_map(|node| node.inputs.iter().enumerate().filter_map(move |(slot, src)| (*src == Some(input)).then_some((node.id, slot, node.input_outputs[slot])))).collect();
            for (target, slot, port) in connections {
                if port == 2 { preview.disconnect(target, slot).map_err(|error| error.to_string())?; }
                else if port == 1 { preview.connect_output(input, 0, target, slot).map_err(|error| error.to_string())?; }
            }
        }
        Ok(preview)
    }

    fn cancel_viewer_render(&mut self) {
        self.viewer_server.cancel();
        self.viewer_job = None;
        self.writer_refresh_pending = false;
    }

    // Completed values persist while a later Viewer job resets the engine's
    // counters and fills new ROI strips. Never overwrite a displayed result
    // with the empty map between render submissions.
    fn store_completed_node_diagnostics(cache: &mut HashMap<i32, HashMap<NodeId, NodeExecutionStats>>, frame: i32, completed: HashMap<NodeId, NodeExecutionStats>) {
        if completed.is_empty() { return; }
        if cache.len() >= 32 && !cache.contains_key(&frame) {
            if let Some(oldest) = cache.keys().copied().min() { cache.remove(&oldest); }
        }
        cache.insert(frame, completed);
    }

    fn record_visible_node_diagnostics(cache: &mut HashMap<i32, HashMap<NodeId, NodeExecutionStats>>, visible_frame: &mut Option<i32>, frame: i32, completed: HashMap<NodeId, NodeExecutionStats>) {
        if !completed.values().any(|stats| stats.executions > 0) { return; }
        Self::store_completed_node_diagnostics(cache, frame, completed);
        *visible_frame = Some(frame);
    }

    fn displayed_node_diagnostics<'a>(cache: &'a HashMap<i32, HashMap<NodeId, NodeExecutionStats>>, visible_frame: Option<i32>) -> Option<&'a HashMap<NodeId, NodeExecutionStats>> {
        visible_frame.and_then(|frame| cache.get(&frame))
    }

    fn remember_node_diagnostics(&mut self, frame: i32) {
        if !std::env::var("COMPOSECRAFT_NODE_DIAGNOSTICS").is_ok_and(|value| value.eq_ignore_ascii_case("ON")) { return; }
        Self::record_visible_node_diagnostics(&mut self.node_diagnostics_display, &mut self.node_diagnostics_visible_frame, frame, composition_engine::node_diagnostics_for_frame(frame));
    }

    fn viewer_needs_snapshot(playing: bool, pending_tweaks: bool, fractional: bool, spatial: bool, temporary: bool, writer_connected: bool) -> bool {
        playing || pending_tweaks || fractional || spatial || temporary || !writer_connected
    }

    fn viewer_image(frame: Arc<composition_core::Frame>, area: [u32; 4], channels: &str, divisor: u32) -> ViewerImage {
        let image = if frame.width == 0 || frame.height == 0 || frame.pixels.is_empty() { None } else { Some(Self::rendered_frame_image(&frame, channels, divisor)) };
        ViewerImage { dimensions: [frame.width, frame.height], area, image }
    }

    fn poll_viewer_render(&mut self, ctx: &egui::Context) {
        let Some(result) = self.viewer_server.take() else { return; };
        let Some(job) = self.viewer_job.take() else { return; };
        if self.writer_refresh_pending { self.writer_refresh_pending = false; self.dirty = true; ctx.request_repaint(); }
        if job.frame != self.timeline_channel.frame() { self.dirty = true; return; }
        match result {
            Ok(rendered) => {
                self.viewer_failure_gate.clear();
                if let Some(image) = rendered.image {
                    self.viewer_source_area = Some(rendered.area);
                    self.viewer_dimensions = rendered.dimensions;
                    if job.trace { self.diagnostics.push(format!("VIEWER OK output={} frame={} size={}x{}", job.output, job.frame, rendered.dimensions[0], rendered.dimensions[1])); }
                    if self.status.starts_with("Viewer:") || self.status.starts_with("Remote Viewer:") { self.status.clear(); }
                    self.preview = Some(ctx.load_texture(if job.remote { "anicraft-viewer-preview" } else { "compositor-preview" }, image, egui::TextureOptions::LINEAR));
                    let writer_finished = if job.live_writer {
                        let controller = self.controller.lock().expect("controller lock");
                        controller.viewer_writer_preview_completed(job.output, job.frame)
                    } else { true };
                    if writer_finished { self.remember_node_diagnostics(job.frame); }
                } else { self.status = "Viewer: no raster pixels available".into(); }
            }
            Err(error) => {
                self.status = format!("{}Viewer: {error}", if job.remote { "Remote " } else { "" });
                if job.trace { self.diagnostics.push(format!("VIEWER ERROR output={} frame={}: {error}", job.output, job.frame)); }
                if error.contains("invalidated") || error.contains("render cancelled") {
                    self.dirty = true;
                    ctx.request_repaint_after(Duration::from_millis(80));
                } else if !job.remote { self.viewer_failure_gate.failed(job.output, job.frame, job.key); }
            }
        }
    }

    fn update_remote_viewer(&mut self, ctx: &egui::Context) {
        let source = self.effect_session.as_ref().and_then(EffectFileSession::raster_path).map(|path| path.to_path_buf());
        let base_graph = self.temporary_viewer.as_ref().map(|temporary| temporary.graph.clone()).unwrap_or_else(|| self.snapshot());
        let spatial_source = if self.temporary_viewer.is_none() { Self::selected_spatial_source(&base_graph, self.selected) } else { None };
        let spatial_preview = spatial_source.and_then(|id| TemporaryViewer::new(&base_graph, id, None, None, [0, 0], None, String::new(), self.timeline_channel.frame(), true).ok());
        let spatial_id = spatial_preview.as_ref().map(|preview| preview.source);
        if self.last_spatial_preview != spatial_id {
            self.last_spatial_preview = spatial_id;
            self.cancel_viewer_render();
            self.dirty = true;
        }
        let output = spatial_preview.as_ref().map(|preview| preview.viewer).or_else(|| self.temporary_viewer.as_ref().map(|temporary| temporary.viewer)).or(self.remote_selected_viewer);
        let (Some(source), Some(output)) = (source, output) else {
            self.cancel_viewer_render();
            if self.remote_selected_viewer.is_none() && self.temporary_viewer.is_none() {
                self.preview = self.remote_source_preview.clone();
                self.viewer_dimensions = self.remote_source_size;
                self.viewer_source_area = None;
                self.dirty = false;
            }
            return;
        };
        let revision = self.controller.lock().expect("controller lock").graph_render_revision();
        if revision != self.last_graph_revision { self.last_graph_revision = revision; self.dirty = true; }
        if !self.dirty { self.poll_viewer_render(ctx); return; }
        let mut original = spatial_preview.map(|preview| preview.graph).unwrap_or(base_graph);
        let frame = self.timeline_channel.frame();
        let render_frame = self.render_frame_for_timeline(frame);
        let fields = self.controller.lock().expect("controller lock").graph().context_fields().clone();
        let context = if let Some(session) = &self.effect_session {
            session.context_node(&fields, frame, self.timeline_channel.time())
        } else { composition_core::ContextNode::new(frame,self.timeline_channel.time(),fields) };
        if let Ok(context) = context { original.set_context_override(context); }
        let graph = match Self::remote_preview_graph(&original, &source) {
            Ok(graph) => graph,
            Err(error) => { self.cancel_viewer_render(); self.status = format!("Remote Viewer: {error}"); return; }
        };
        let float_raster = self.effect_session.as_ref().and_then(EffectFileSession::float_raster).map(|(w,h,_,pixels)| (*w,*h,pixels.to_vec()));
        let native_curves = self.effect_session.as_ref().map(|session| session.native_curves().to_vec()).unwrap_or_default();
        let (settings, workers) = { let controller = self.controller.lock().expect("controller lock"); (controller.settings().clone(), controller.render_workers()) };
        let channels = self.viewer_channels;
        let divisor = self.viewer_divisor;
        self.dirty = false;
        self.viewer_job = Some(ViewerJob { output, frame, key: String::new(), trace: false, remote: true, live_writer: false });
        self.viewer_server.submit(ctx, move |cancelled| {
            if std::env::var("COMPOSECRAFT_NODE_DIAGNOSTICS").is_ok_and(|value| value.eq_ignore_ascii_case("ON")) { composition_engine::clear_node_diagnostics_for_frame(frame); }
            let (image, area) = if let Some((width, height, pixels)) = float_raster {
                composecraft_runtime::render_branch_with_native_curves(&original, output, width, height, render_frame, &pixels, &native_curves).and_then(composecraft_runtime::crop_for_viewer).map(|(image, area)| (Arc::new(image), area))?
            } else { render_preview_snapshot(&graph, &settings, output, render_frame, workers, cancelled)? };
            Ok(Self::viewer_image(image, area, channels, divisor))
        });
    }

    fn render_frame_for_timeline(&self, frame: i32) -> i32 {
        self.effect_session.as_ref().and_then(|session| {
            let (local, _) = session.host_timing()?;
            let (_, _, absolute, _) = session.float_raster()?;
            Some((i64::from(*absolute) + i64::from(frame) - i64::from(local)).clamp(i64::from(i32::MIN),i64::from(i32::MAX)) as i32)
        }).unwrap_or(frame)
    }

    fn update_preview(&mut self, ctx: &egui::Context) {
        if self.performance_diagnostics.is_running() {
            ctx.request_repaint_after(Duration::from_millis(75));
            return;
        }
        if let Some(session) = &mut self.effect_session {
            let previous_timing = session.host_timing();
            let first_source = self.remote_source_preview.is_none();
            match session.raster_update() {
                Ok(Some((width, height, rgba))) => {
                    if let Some(image) = Self::source_thumbnail([width, height], &rgba) {
                        let inputs: Vec<NodeId> = self.controller.lock().expect("controller lock").graph().nodes().iter().filter(|node| node.name == composecraft_runtime::INPUT_NAME && matches!(node.op, NodeOp::Read { .. } | NodeOp::ImageInput | NodeOp::ExternalSource { .. })).map(|node| node.id).collect();
                        for id in inputs {
                            let texture = ctx.load_texture(format!("anicraft-layer-thumbnail-{id}"), image.clone(), egui::TextureOptions::LINEAR);
                            self.thumbnail_textures.insert(id, texture);
                        }
                    }
                    let texture = ctx.load_texture("anicraft-fx-source", Self::viewer_rgba_image(width, height, &rgba, self.viewer_divisor), egui::TextureOptions::LINEAR);
                    self.remote_source_preview = Some(texture.clone());
                    self.remote_source_size = [width, height];
                    if let Some((frame,time)) = session.host_timing() {
                        if first_source || previous_timing != session.host_timing() { self.timeline_channel.set_position(frame,time); }
                    } else if let Some((_,_,frame,_)) = session.float_raster() { if first_source {self.timeline_channel.set_frame(*frame);} }
                    self.cancel_viewer_render();
                    self.pan_extent_cache = None;
                    self.drawing_crop_cache = None;
                    self.cancel_thumbnail_render();
                    self.thumbnail_keys.clear();
                    if self.remote_selected_viewer.is_none() && self.temporary_viewer.is_none() && self.selected.is_none() {
                        self.preview = Some(texture);
                        self.viewer_dimensions = [width, height];
                        self.viewer_source_area = None;
                    } else { self.dirty = true; }
                    self.viewer_fit = true;
                    self.viewer_pan = Vec2::ZERO;
                    self.status = format!("AniCraft source raster received: {width}x{height}");
                }
                Ok(None) => {}
                Err(error) => self.status = error,
            }
            self.update_remote_viewer(ctx);
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }
        if self.composition_mode { return; }
        // Publish an already completed result before new Writer progress can
        // mark the Viewer dirty and supersede that result. This also preserves
        // its finished node diagnostics on the graph.
        self.poll_viewer_render(ctx);
        // Only clone the graph for spatial controls, not for every normal Viewer repaint.
        let spatial_candidate = self.temporary_viewer.is_none() && self.selected.is_some_and(|id| {
            if !self.container_path.is_empty() { true } else {
                self.controller.lock().expect("controller lock").graph().node(id).is_some_and(|node| matches!(node.op, NodeOp::FourPoints { .. } | NodeOp::Symmetry { .. } | NodeOp::Line { .. }))
            }
        });
        let spatial_graph = spatial_candidate.then(|| self.snapshot());
        let spatial_source = spatial_graph.as_ref().and_then(|graph| {
            Self::selected_spatial_source(graph, self.selected)
        });
        let spatial_preview = spatial_source.and_then(|source| spatial_graph.as_ref().and_then(|graph| TemporaryViewer::new(graph, source, None, None, [0, 0], None, String::new(), self.timeline_channel.frame(), true).ok()));
        let (revision, graph_revision, output_key) = {
            let controller = self.controller.lock().expect("controller lock");
            if controller.render_running() { ctx.request_repaint_after(Duration::from_millis(100)); }
            let output = self.viewer_node.filter(|id| controller.graph().node(*id).is_some()).or_else(|| controller.graph().nodes().iter().find(|node| matches!(node.op, NodeOp::Viewer)).map(|node| node.id));
            let output_key = spatial_preview.as_ref().map(|preview| controller.transient_output_dependency_key(&preview.graph, preview.viewer)).unwrap_or_else(|| output.map(|id| controller.output_dependency_key(id)).unwrap_or_default());
            let revision = if spatial_preview.is_some() || self.playing { 0 } else { output.map(|id| controller.output_preview_revision(id)).unwrap_or(0) };
            (revision, controller.graph_render_revision(), output_key)
        };
        if graph_revision != self.last_graph_revision {
            self.last_graph_revision = graph_revision;
            let scoped = self.snapshot();
            let controller = self.controller.lock().expect("controller lock");
            self.thumbnail_textures.retain(|id, _| self.thumbnail_keys.get(id).is_some_and(|key| key.starts_with(&format!("{}:", controller.transient_output_dependency_key(&scoped, *id)))));
            self.thumbnail_failures.retain(|id| scoped.node(*id).is_some());
            self.thumbnail_keys.retain(|id, key| key.starts_with(&format!("{}:", controller.transient_output_dependency_key(&scoped, *id))));
        }
        if output_key != self.last_output_key {
            self.last_output_key = output_key;
            self.dirty = true;
        }
        if revision != self.last_revision {
            self.last_revision = revision;
            if !self.dirty && self.viewer_job.as_ref().is_some_and(|job| job.live_writer && job.frame == self.timeline_channel.frame() && job.key == self.last_output_key) {
                // Writer progress alone must not repeatedly supersede an in-flight read.
                self.writer_refresh_pending = true;
            } else { self.dirty = true; }
        }
        if self.viewer_aborted.as_ref().is_some_and(|(frame, key)| *frame == self.timeline_channel.frame() && *key == self.last_output_key) {
            self.dirty = false;
            return;
        }
        self.viewer_aborted = None;
        if !self.dirty { self.poll_viewer_render(ctx); return; }
        self.cancel_viewer_render();
        self.dirty = false;
        let graph = self.snapshot();
        let trace_ofx = self.show_diagnostics && self.diagnostics.trace_ofx();
        let output = spatial_preview.as_ref().map(|preview| preview.viewer).or_else(|| self.temporary_viewer.as_ref().map(|temporary| temporary.viewer)).or_else(|| self.viewer_node.filter(|id| graph.node(*id).is_some())).or_else(|| graph.nodes().iter().find(|node| matches!(node.op, NodeOp::Viewer)).map(|node| node.id)).or_else(|| graph.nodes().iter().find(|node| matches!(node.op, NodeOp::Output)).map(|node| node.id));
        let Some(output) = output else { return; };
        let evaluation = EvaluationContext::at_frame(self.timeline_channel.frame());
        let time = self.timeline_channel.time();
        let fractional = time != f64::from(evaluation.frame);
        let attempt_key = if fractional { format!("{}:time={:016x}", self.last_output_key, time.to_bits()) } else { self.last_output_key.clone() };
        match self.viewer_failure_gate.check(output, evaluation.frame, &attempt_key, Instant::now()) {
            ViewerRenderPermission::Suppress => return,
            ViewerRenderPermission::Wait => {
                self.dirty = true;
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            ViewerRenderPermission::Run => {}
        }
        let writer_preview_ready = spatial_preview.is_some() || self.temporary_viewer.is_some() || self.controller.lock().expect("controller lock").viewer_has_writer_preview_data(output, evaluation.frame);
        if trace_ofx {
            let diagnostic_graph = spatial_preview.as_ref().map(|preview| &preview.graph).or_else(|| self.temporary_viewer.as_ref().map(|temporary| &temporary.graph)).unwrap_or(&graph);
            let mut reachable = Vec::new();
            let mut seen = HashSet::new();
            let mut pending = vec![output];
            while let Some(id) = pending.pop() {
                if !seen.insert(id) { continue; }
                if let Some(node) = diagnostic_graph.node(id) {
                    if let NodeOp::Ofx { plugin_identifier, .. } = &node.op { reachable.push(format!("{}:{}", node.id, plugin_identifier)); }
                    pending.extend(node.inputs.iter().flatten().copied());
                }
            }
            self.diagnostics.push(format!("VIEWER request output={output} frame={} reachable OFX=[{}]", evaluation.frame, reachable.join(", ")));
            if reachable.is_empty() { self.diagnostics.push("VIEWER notice: no OFX node is reachable from the selected Viewer output"); }
        }
        let (mut render_graph, settings, workers) = {
            let controller = self.controller.lock().expect("controller lock");
            (if controller.has_pending_tweaks() && self.temporary_viewer.is_none() {
                let tweaked = controller.preview_graph(evaluation.frame).unwrap_or_else(|_| controller.graph().clone());
                if let Some(source) = spatial_source {
                    TemporaryViewer::new(&tweaked, source, None, None, [0, 0], None, String::new(), evaluation.frame, true).map(|preview| preview.graph).unwrap_or(tweaked)
                } else { tweaked }
             } else { spatial_preview.as_ref().map(|preview| preview.graph.clone()).or_else(|| self.temporary_viewer.as_ref().map(|temporary| temporary.graph.clone())).unwrap_or_else(|| controller.graph().clone()) }, controller.settings().clone(), controller.render_workers())
        };
        // Preserve the shared live Writer-preview executor and subscriptions. Its
        // actual Writer computation runs off the GUI thread in the Controller.
        // A fractional preview uses a private execution snapshot rather than
        // the integer-keyed live Writer preview cache.
        if fractional {
            let fields = render_graph.context_fields().clone();
            match composition_core::ContextNode::new(evaluation.frame, time, fields) {
                Ok(context) => render_graph.set_context_override(context),
                Err(error) => { self.status = format!("Viewer Context: {error}"); return; }
            }
        }
        let pending_tweaks = self.controller.lock().expect("controller lock").has_pending_tweaks();
        // During playback, render the selected frame as a complete snapshot.
        // Live Writer previews publish progressive bands; advancing the timeline
        // while waiting on their revision events can leave the displayed frame
        // unchanged even though the playhead moves.
        if Self::viewer_needs_snapshot(self.playing, pending_tweaks, fractional, spatial_preview.is_some(), self.temporary_viewer.is_some(), composecraft_runtime::io_pipeline::connected_writer(&render_graph, output).is_some()) {
            let channels = self.viewer_channels;
            let divisor = self.viewer_divisor;
            let frame = evaluation.frame;
            self.viewer_job = Some(ViewerJob { output, frame, key: attempt_key, trace: trace_ofx, remote: false, live_writer: false });
            self.viewer_server.submit(ctx, move |cancelled| {
                if std::env::var("COMPOSECRAFT_NODE_DIAGNOSTICS").is_ok_and(|value| value.eq_ignore_ascii_case("ON")) { composition_engine::clear_node_diagnostics_for_frame(frame); }
                let (image, area) = render_preview_snapshot(&render_graph, &settings, output, frame, workers, cancelled)?;
                Ok(Self::viewer_image(image, area, channels, divisor))
            });
            return;
        }
        let plan = self.controller.lock().expect("controller lock").prepare_frame_viewer(output, evaluation.frame);
        let (executor, prepared) = match plan {
            Ok(plan) => plan,
            Err(error) => {
                self.status = format!("Viewer: {error}");
                if trace_ofx { self.diagnostics.push(format!("VIEWER ERROR output={output} frame={}: {error}", evaluation.frame)); }
                self.viewer_failure_gate.failed(output, evaluation.frame, attempt_key);
                return;
            }
        };
        // Starting the Writer can race the first ready band. Do not fetch an
        // empty preview; its subscription will request a new display.
        ctx.request_repaint_after(Duration::from_millis(40));
        if !writer_preview_ready && !self.controller.lock().expect("controller lock").viewer_has_writer_preview_data(output, evaluation.frame) {
            self.viewer_failure_gate.clear();
            return;
        }
        let channels = self.viewer_channels;
        let divisor = self.viewer_divisor;
        let frame = evaluation.frame;
        self.viewer_job = Some(ViewerJob { output, frame, key: attempt_key, trace: trace_ofx, remote: false, live_writer: true });
        self.viewer_server.submit(ctx, move |_| {
            let (image, area) = display_prepared_viewer(executor.as_ref(), &render_graph, output, frame, prepared.as_ref())?;
            Ok(Self::viewer_image(image, area, channels, divisor))
        });
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        #[cfg(feature = "python")]
        let python_snapshot = self.python.as_ref().and_then(|host| host.menu_snapshot().ok()).unwrap_or(Value::Null);
        egui::MenuBar::new().ui(ui, |ui| {
            #[cfg(feature = "python")]
            python_menu::render_roots(ui, "File", &python_snapshot, self.python.as_ref(), &mut self.console_log, &self.icon_assets);
            ui.menu_button("File", |ui| {
                #[cfg(feature = "python")]
                if let Some(host) = self.python.as_ref() { python_menu::render_contents(ui, &["File".to_owned()], &python_snapshot, host, &mut self.console_log, &self.icon_assets); }
                if ui.button("New Project        Ctrl+N").clicked() { self.request_document_action(PendingAction::New, ui.ctx()); ui.close(); }
                if ui.button("Open Project...    Ctrl+O").clicked() { self.request_document_action(PendingAction::Open, ui.ctx()); ui.close(); }
                if ui.button("Save Project      Ctrl+S").clicked() { self.save_project(false); ui.close(); }
                if ui.button("Save Project As... Ctrl+Shift+S").clicked() { self.save_project(true); ui.close(); }
                if ui.button("Project Settings...").clicked() { self.project_settings_draft = Some(self.controller.lock().expect("controller lock").settings().clone()); ui.close(); }
                if !self.recent_projects.is_empty() {
                    ui.menu_button("Recent Projects", |ui| {
                        for path in self.recent_projects.clone() {
                            let caption = Path::new(&path).file_name().and_then(|name| name.to_str()).unwrap_or(&path);
                            if ui.button(caption).on_hover_text(path.as_str()).clicked() {
                                self.recent_target = Some(path);
                                self.request_document_action(PendingAction::OpenRecent, ui.ctx());
                                ui.close();
                            }
                        }
                    });
                }
                if ui.add_enabled(!self.project_path.is_empty(), egui::Button::new("Revert to Saved")).clicked() { self.request_document_action(PendingAction::Revert, ui.ctx()); ui.close(); }
                ui.separator();
                if ui.button("Import Graph JSON...").clicked() { self.request_document_action(PendingAction::Import, ui.ctx()); ui.close(); }
                if ui.button("Import Reference...").clicked() { self.show_reference = true; ui.close(); }
                if ui.button("Refresh References").clicked() { self.command("project.reference.refresh", Value::Null); ui.close(); }
                if ui.button("Copy Graph JSON").clicked() {
                    if let Ok(text) = serde_json::to_string_pretty(&self.snapshot()) { ui.ctx().copy_text(text); }
                    ui.close();
                }
                ui.separator();
                if ui.button("Exit").clicked() { self.request_document_action(PendingAction::Exit, ui.ctx()); ui.close(); }
            });
            #[cfg(feature = "python")]
            python_menu::render_roots(ui, "Edit", &python_snapshot, self.python.as_ref(), &mut self.console_log, &self.icon_assets);
            ui.menu_button("Edit", |ui| {
                #[cfg(feature = "python")]
                if let Some(host) = self.python.as_ref() { python_menu::render_contents(ui, &["Edit".to_owned()], &python_snapshot, host, &mut self.console_log, &self.icon_assets); }
                let history = self.controller.lock().expect("controller lock").execute("project.history", &Value::Null).unwrap_or_else(|_| json!({}));
                if ui.add_enabled(history["undo"].as_u64().unwrap_or(0) > 0, egui::Button::new("Undo        Ctrl+Z")).clicked() { self.undo(); ui.close(); }
                if ui.add_enabled(history["redo"].as_u64().unwrap_or(0) > 0, egui::Button::new("Redo        Ctrl+Y")).clicked() { self.redo(); ui.close(); }
                ui.separator();
                if ui.button("Copy Nodes        Ctrl+C").clicked() { self.copy_selected(ui.ctx()); ui.close(); }
                if ui.button("Paste Nodes       Ctrl+V").clicked() { self.paste_selected(None, ui.ctx().pointer_hover_pos()); ui.close(); }
                if ui.button("Delete Selected   Delete").clicked() { self.delete_selected(); ui.close(); }
                if ui.button("Duplicate Node   Ctrl+D").clicked() { self.duplicate_selected(); ui.close(); }
                if ui.button("Rename Node      N").clicked() { self.begin_rename(); ui.close(); }
            });
            #[cfg(feature = "python")]
            python_menu::render_roots(ui, "Render", &python_snapshot, self.python.as_ref(), &mut self.console_log, &self.icon_assets);
            ui.menu_button("Render", |ui| {
                #[cfg(feature = "python")]
                if let Some(host) = self.python.as_ref() { python_menu::render_contents(ui, &["Render".to_owned()], &python_snapshot, host, &mut self.console_log, &self.icon_assets); }
                let current = self.controller.lock().expect("controller lock").render_workers();
                let thread_label = if self.render_thread_preference == 0 { format!("Auto ({current})") } else { current.to_string() };
                ui.menu_button(format!("Render threads: {thread_label}"), |ui| {
                    let capacity = available_render_workers();
                    if ui.selectable_label(self.render_thread_preference == 0, format!("Auto ({capacity})")).clicked() {
                        self.select_render_threads(0);
                        ui.close();
                    }
                    for count in 1..=capacity {
                        if ui.selectable_label(self.render_thread_preference == count, count.to_string()).clicked() {
                            self.select_render_threads(count);
                            ui.close();
                        }
                    }
                });
                if ui.button("Render Selected Writes...     F7").clicked() { self.queue_writes(true); ui.close(); }
                if ui.button("Render All Writes...     F5").clicked() { self.queue_writes(false); ui.close(); }
                if ui.button("Show Render Queue").clicked() { self.open_render_queue_dock(); ui.close(); }
            });
            #[cfg(feature = "python")]
            python_menu::render_roots(ui, "Cache", &python_snapshot, self.python.as_ref(), &mut self.console_log, &self.icon_assets);
            ui.menu_button("Cache", |ui| {
                #[cfg(feature = "python")]
                if let Some(host) = self.python.as_ref() { python_menu::render_contents(ui, &["Cache".to_owned()], &python_snapshot, host, &mut self.console_log, &self.icon_assets); }
                if ui.button("Refresh Viewer Cache").clicked() { self.viewer_failure_gate.clear(); self.dirty = true; ui.close(); }
            });
            #[cfg(feature = "python")]
            python_menu::render_roots(ui, "Window", &python_snapshot, self.python.as_ref(), &mut self.console_log, &self.icon_assets);
            ui.menu_button("Window", |ui| {
                #[cfg(feature = "python")]
                if let Some(host) = self.python.as_ref() { python_menu::render_contents(ui, &["Window".to_owned()], &python_snapshot, host, &mut self.console_log, &self.icon_assets); }
                if ui.button("Python Console").clicked() { self.open_console_dock(); ui.close(); }
                if ui.button("Render Queue").clicked() { self.open_render_queue_dock(); ui.close(); }
                if ui.button("Reset Layout").clicked() { self.reset_layout(); ui.close(); }
                if ui.button(if self.inspector_collapsed { "Show Properties" } else { "Hide Properties" }).clicked() { self.inspector_collapsed = !self.inspector_collapsed; if !self.inspector_collapsed { self.workspace_collapsed = false; self.inspector_width = self.inspector_width.max(260.0); } ui.close(); }
                if ui.button(if self.viewer_collapsed { "Show Viewer" } else { "Hide Viewer" }).clicked() { self.viewer_collapsed = !self.viewer_collapsed; self.graph_collapsed = false; self.viewer_height = if self.viewer_collapsed { 0.0 } else { 340.0 }; ui.close(); }
                if ui.button(if self.graph_collapsed { "Show Node Graph" } else { "Hide Node Graph" }).clicked() { self.graph_collapsed = !self.graph_collapsed; self.viewer_collapsed = false; self.viewer_height = if self.graph_collapsed { 10000.0 } else { 340.0 }; ui.close(); }
                if self.timeline_pinned && ui.button(if self.timeline_at_top { "Timeline Below Viewer" } else { "Timeline Above Viewer" }).clicked() { self.timeline_at_top = !self.timeline_at_top; ui.close(); }
                if ui.button("OpenFX Plugins...").clicked() { self.show_ofx = true; ui.close(); }
                if ui.button("Diagnostics...").clicked() { self.show_diagnostics = true; ui.close(); }
            });
            #[cfg(feature = "python")]
            python_menu::render_roots(ui, "Help", &python_snapshot, self.python.as_ref(), &mut self.console_log, &self.icon_assets);
            ui.menu_button("Help", |ui| {
                #[cfg(feature = "python")]
                if let Some(host) = self.python.as_ref() { python_menu::render_contents(ui, &["Help".to_owned()], &python_snapshot, host, &mut self.console_log, &self.icon_assets); } ui.label("ComposeCraft — see README.md and docs/gui.md"); });
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button(if self.remote_server.is_some() { format!("API :{}", self.remote_port) } else if self.remote_error.is_some() { "API: ERROR".to_owned() } else { "API: OFF".to_owned() }, |ui| {
                    ui.label("Automation · localhost JSON TCP");
                    if self.remote_server.is_some() {
                        ui.label(format!("127.0.0.1:{}", self.remote_port));
                    } else {
                        ui.horizontal(|ui| {
                            ui.label("Port");
                            ui.add(egui::DragValue::new(&mut self.remote_port).range(0..=65535))
                                .on_hover_text("Local TCP listener port (0 = system-assigned)");
                        });
                    }
                    if let Some(server) = self.remote_server.as_ref() {
                        if ui.button("Copy access token").clicked() { ui.ctx().copy_text(server.token().to_string()); ui.close(); }
                        if ui.button("Disable access").clicked() { self.toggle_remoting(); ui.close(); }
                    } else {
                        if let Some(error) = self.remote_error.as_deref() { ui.colored_label(Color32::from_rgb(226, 100, 90), error); }
                        if ui.button("Enable access / Retry").clicked() { self.toggle_remoting(); ui.close(); }
                    }
                });
            });
        });
    }

    // Longer usage notes live in Node Info, not in the scroll-heavy Controls tab.
    fn node_usage(op: &NodeOp) -> &'static [&'static str] {
        match op {
            NodeOp::Solid { .. } => &["Constant RGBA over the project canvas."],
            NodeOp::Blur { .. } => &["Gaussian blur; radius is in image pixels, zero is identity. The deferred evaluator requests neighboring samples."],
            NodeOp::Background { .. } => &["Optional raster input is composited with the generated color. Fallback dimensions apply without an input raster."],
            NodeOp::Checkerboard { .. } => &["Optional raster input is composited with the checkerboard. Fallback dimensions apply without an input raster."],
            NodeOp::Pattern { .. } => &["Scalar mask output: R=G=B in [0,1], alpha=1. Can drive Grade / ColorCorrect mask inputs.", "Spatial order: Zoom → Rotate → Offset, then Frequency. Rotation is about (0,0). Time is in frames; period is in field coordinates after Pixel Scale."],
            NodeOp::VectorField { .. } => &["Signed vector field: R=X and G=Y in [-1,1], B=0, alpha=1. Connect to Displace input 2.", "Spatial order: Zoom → Rotate → Offset, then Frequency. Time is in frames; period is in field coordinates after Pixel Scale."],
            NodeOp::Displace { .. } => &["Displacement amounts are image pixels. Input 1 is source raster; input 2 is the signed vector field. Without a field the source is unchanged."],
            NodeOp::Fit { .. } => &["Input 1 is source raster; optional input 2 supplies raster dimensions. Without input 2, fallback size applies."],
            NodeOp::Read { .. } => &["Reader supports PNG, JPEG, TIFF, BMP, TGA, WebP, EXR and SVG images."],
            NodeOp::PolyCurve { .. } => &["With Input selected the live input curve drives the shape. Make an editable copy to change its control points.", "Rasterization is in output pixels independently of viewer zoom; subdivision settings affect colored NURBS. Length opacity is independent of width opacity."],
            NodeOp::CurveRegion { .. } => &["Region uses two closed contours, outer then inner, with no stroke."],
            NodeOp::SdfMeta { .. } => &["Pixar / RiBlobby-style implicit composition from closed curves and their fill colors.", "Reducing Inputs disconnects removed sockets while retaining the indices of remaining inputs."],
            NodeOp::Transform { .. } => &["Three points define a parallelgram: Point 0 is the top-left origin, Point X1 is the X-axis endpoint, Point Y2 is the Y-axis endpoint. Coordinates and pivots are in image pixels in Controls.", "On screen: drag Point 0 to translate, Ctrl+Point 0 to rotate around Rotate pivot, Ctrl+Point X1/Y2 to scale one axis, Shift+Point X1/Y2 for uniform scaling, Alt+Point X1/Y2 to shear, Alt+Point 0 to offset just the origin. Transform matrices travel as channel metadata without changing pixels or authored points."],
            NodeOp::Pan { .. } => &["Pan attaches a translation/zoom matrix to selected raster, curve, and point channels without raster resampling. Data channels can be excluded individually."],
            NodeOp::Crop { .. } => &["Crop is metadata: zero width or height extends to the image edge. Viewer and Writer honor the bounds; intermediate pixels remain unchanged."],
            NodeOp::ChannelShuffle { .. } => &["Select RGBA channels or constants 0 and 1. Examples: A (single component), AAA1, R00A, G001."],
            NodeOp::AlphaMult { .. } => &["Premultiply / unpremultiply linear RGBA. Most upstream images are already premultiplied."],
            NodeOp::FourPoints { .. } => &["Projective raster transformer: stores a homography without resampling. Manual coordinates are normalized to the canvas (0 = top/left, 1 = bottom/right). Named Point channels use pixel coordinates and override manual corners when present."],
            NodeOp::Symmetry { .. } => &["Mirror or repeat a sector radially. Manual center and axis coordinates are normalized; named Point inputs use pixel coordinates.", "Sway is available only when Sides is even."],
            NodeOp::Line { .. } => &["Draw onto the input raster. Manual endpoint controls use pixel coordinates; named Point channels override them when available.", "Cap affects exposed ends of enabled line sections. Width Opacity: 0 is left edge, 1 is right edge; drag spline points, double-click to add and right-click to remove."],
            NodeOp::RasterMix { .. } => &["0 = raster A, 1 = raster B; optional Mask multiplies the mix amount."],
            NodeOp::ChannelMath { .. } => &["Per-channel operations on straight linear RGBA. Mask 0 preserves A; Mask 1 applies the selected operations."],
            NodeOp::Merge { .. } => &["On Top composites B over A, clipped by A alpha. Transient passes A unchanged while B executes for side effects and is discarded."],
            NodeOp::DataFilter { .. } => &["Selectively passes named channels, leaving other packet data unchanged."],
            NodeOp::DataMerge { .. } => &["Merge channels in input order 1→N. For the same channel name and type, the highest input wins."],
            NodeOp::Point { .. } => &["Add or update named points carrying position and RGBA."],
            NodeOp::ParticleEmit { .. } => &["Append particles to a supplied ParticleSystem or create a new one. New system name is used only when no incoming system exists. Blank uses this node name.", "Empty Source name chooses the first compatible Point / Curve / Raster source. Input 1 accepts a particle packet; input 2 is an optional emission source.", "Particle generation and integration are CPU-parallel."],
            NodeOp::ParticleSimulate { .. } => &["Integrates local positions and velocities. Additional force is divided by mass; direct particle acceleration is unchanged. Expired particles are removed."],
            NodeOp::ParticleModify { .. } => &["Samples the second input raster at each particle position. RGBA supplies R/G for vectors, RGBA for color, and R for scalars. Other channels broadcast. The sample is multiplied by Scale, then applied to the selected attribute. Outside raster and invalid operations preserve the attribute."],
            NodeOp::ParticleRender { .. } => &["Renders particles in CPU linear premultiplied RGBA. The first input supplies particles; with Apply to input, optional raster input 2 (or raster data in input 1) is the compositing background. Without a raster, fallback dimensions apply.", "Size scale controls stroke width; Velocity stroke scale controls length. Stroke center position: 0 = particle at tail, 0.5 = middle, 1 = head. Stroke falloff: 0 = fade outward from particle to both ends, 1 = no fade.", "Circle falloff: 0 = solid disc, 1 = linear alpha fade to circumference. Particle attributes remain available downstream."],
            NodeOp::Push { .. } => &["Store a frame-indexed packet in RAM without removing its other channels. Fallback is used when Source is disconnected or the forced fallback frame is requested.", "Pull addresses Push by NAME, not node ID. Duplicate names are ambiguous."],
            NodeOp::Pull { .. } => &["Read an already cached frame without evaluating Source. If missing, use that Push node's Fallback input or a transparent raster."],
            NodeOp::CurveSelect { .. } => &["Filter native curves by name. Connect ExternalSource's Curves output or another CurveSelect."],
            NodeOp::ExternalSource { .. } => &["Application-host source. Output 1: Raster + Curves; output 2: Raster; output 3: native Craft NURBS Curves. Geometry remains independent of raster pixels."],
            NodeOp::Ofx { .. } => &["OpenFX plugin with CPU RGBA float image processing. Parameters and onscreen controls are loaded from the plugin."],
            NodeOp::Container { .. } => &["Double-click or use Open Container to edit its internal graph. Contents are serialized as JSON in the container node."],
            NodeOp::ImageInput => &["External input supplied by an application host."],
            _ => &[],
        }
    }

    fn node_info(&mut self, ui: &mut egui::Ui, node_id: NodeId) {
        let graph = self.snapshot();
        let Some(node) = graph.node(node_id).cloned() else {
            ui.label("Select a node to see its information.");
            return;
        };
        egui::Grid::new(("node-info-grid", node_id)).num_columns(2).show(ui, |ui| {
            for (label, value) in [
                ("Plugin", Self::node_kind(&node.op).to_owned()),
                ("Node ID", node.id.to_string()),
            ] {
                ui.strong(label);
                ui.label(value);
                ui.end_row();
            }
        });
        if let NodeOp::Ofx { plugin_identifier, plugin_path, inputs, .. } = &node.op {
            ui.label(format!("OpenFX ID: {plugin_identifier}"));
            ui.label(format!("Plugin file: {plugin_path}"));
            ui.label(format!("Declared inputs: {inputs}"));
        }
        if let NodeOp::ContainerInput { index } | NodeOp::ContainerOutput { index } = &node.op {
            ui.label(format!("Container socket: {}", index + 1));
        }
        if let NodeOp::Placeholder { inputs, outputs } = &node.op {
            ui.label(format!("Missing reference: {inputs} inputs, {outputs} outputs"));
        }
        let usage = Self::node_usage(&node.op);
        if !usage.is_empty() {
            ui.separator();
            ui.strong("Usage");
            for note in usage { ui.label(*note); }
        }
        ui.collapsing("Bindings help", |ui| {
            ui.label("Bindings accept Node.parameter, $context, components (a.x, b.y) and named nodes. Right-click to copy or paste.");
        });
        ui.separator();
        ui.label("Description");
        let mut description = node.description.clone();
        let description_changed = ui.add(egui::TextEdit::multiline(&mut description).desired_rows(3).desired_width((ui.available_width() - 6.0).max(100.0))).changed();
        let default = Self::class_color(&node.op);
        let mut rgb = node.color.unwrap_or([default.r(), default.g(), default.b()]);
        let mut color_changed = false;
        let mut reset_color = false;
        ui.horizontal(|ui| {
            ui.label("Node Color");
            color_changed = ui.color_edit_button_srgb(&mut rgb).changed();
            reset_color = ui.small_button("Use Class Color").clicked();
        });
        if description_changed || color_changed || reset_color {
            self.command("graph.style", json!({ "id": node.id, "description": description, "color": if reset_color { None } else if color_changed { Some(rgb) } else { node.color } }));
        }
        ui.separator();
        for (input, source) in node.inputs.iter().enumerate() {
            let label = source.and_then(|source_id| graph.node(source_id)).map(|source_node| source_node.name.as_str()).unwrap_or("Disconnected");
            ui.label(format!("Input {}: {}", input + 1, label));
        }
        ui.separator();
        ui.strong("Presets");
        let kind = composecraft_automation::presets::node_type(&node.op);
        if self.preset_catalog.get(&node.id).is_none_or(|(previous, _)| previous != &kind) {
            if let Some(value) = self.command("preset.list", json!({ "id": node.id })) { self.preset_catalog.insert(node.id, (kind.clone(), value)); }
        }
        ui.horizontal(|ui| {
            if ui.small_button("Rescan presets").clicked() {
                if let Some(value) = self.command("preset.list", json!({ "id": node.id })) { self.preset_catalog.insert(node.id, (kind.clone(), value)); }
            }
            if ui.small_button("Save preset...").clicked() {
                self.preset_dialog_node = Some(node.id);
                self.preset_dialog_name = "Preset".into();
                self.preset_dialog_suggestion = String::new();
                self.preset_dialog_selected = node.parameter_values_at(self.timeline_channel.frame()).keys().cloned().collect();
            }
        });
        let catalog = self.preset_catalog.get(&node.id).map(|(_, value)| value.clone()).unwrap_or(Value::Null);
        if let Some(items) = catalog.get("presets").and_then(Value::as_array) {
            if items.is_empty() { ui.weak("No presets for this node type."); }
            for entry in items {
                let name = entry.get("name").and_then(Value::as_str).unwrap_or("");
                let display = entry.get("display_name").and_then(Value::as_str).unwrap_or(name);
                let path = entry.get("path").and_then(Value::as_str).unwrap_or("");
                let origin = entry.get("source").and_then(Value::as_str).unwrap_or("");
                let response = ui.add(egui::Label::new(display).sense(Sense::click())).on_hover_text(format!("{origin}: {path} (double-click to apply)"));
                if response.double_clicked() {
                    let frame = self.timeline_channel.frame();
                    if self.command("preset.apply", json!({ "id": node.id, "name": name, "source": path, "frame": frame })).is_some() {
                        self.status = format!("Applied preset {display} on frame {frame}");
                    }
                }
            }
        }
        if let Some(warnings) = catalog.get("warnings").and_then(Value::as_array) {
            for warning in warnings { if let Some(message) = warning.as_str() { ui.colored_label(Color32::YELLOW, message); } }
        }
    }

    fn preset_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.preset_dialog_node else { return; };
        let graph = self.snapshot();
        let Some(node) = graph.node(id) else { self.preset_dialog_node = None; return; };
        let frame = self.timeline_channel.frame();
        let names: Vec<String> = node.parameter_values_at(frame).keys().cloned().collect();
        let mut open = true;
        let mut saved = false;
        egui::Window::new("Save node preset").id(egui::Id::unique(("composecraft-preset-save", id))).open(&mut open).resizable(true).default_width(360.0).show(ctx, |ui| {
            ui.label(format!("{} — frame {}", node.name, frame));
            ui.horizontal(|ui| {
                ui.label("Name");
                if ui.add(egui::TextEdit::singleline(&mut self.preset_dialog_name).desired_width(240.0)).changed() { self.preset_dialog_suggestion.clear(); }
            });
            if !self.preset_dialog_name.trim().is_empty() && self.preset_dialog_suggestion.is_empty() {
                if let Some(response) = self.command("preset.suggest", json!({ "id": id, "name": self.preset_dialog_name })) {
                    self.preset_dialog_suggestion = response.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
                }
            }
            if self.preset_dialog_suggestion != self.preset_dialog_name.trim() && !self.preset_dialog_suggestion.is_empty() {
                ui.label(format!("Will save as: {}", self.preset_dialog_suggestion));
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.strong("Parameters");
                if ui.small_button("Select all").clicked() { self.preset_dialog_selected = names.iter().cloned().collect(); }
                if ui.small_button("Clear all").clicked() { self.preset_dialog_selected.clear(); }
            });
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for name in &names {
                    let mut included = self.preset_dialog_selected.contains(name);
                    if ui.checkbox(&mut included, name).changed() {
                        if included { self.preset_dialog_selected.insert(name.clone()); } else { self.preset_dialog_selected.remove(name); }
                    }
                }
            });
            ui.separator();
            let enabled = !self.preset_dialog_name.trim().is_empty() && !self.preset_dialog_selected.is_empty();
            if ui.add_enabled(enabled, egui::Button::new("Save preset")).clicked() {
                let selected: Vec<String> = names.iter().filter(|name| self.preset_dialog_selected.contains(*name)).cloned().collect();
                if let Some(response) = self.command("preset.save", json!({ "id": id, "name": self.preset_dialog_name, "frame": frame, "selected": selected })) {
                    let actual = response.get("name").and_then(Value::as_str).unwrap_or("Preset");
                    self.status = format!("Saved preset {actual}");
                    self.preset_dialog_name.clear();
                    if let Some(value) = self.command("preset.list", json!({ "id": id })) { self.preset_catalog.insert(id, (composecraft_automation::presets::node_type(&node.op), value)); }
                    saved = true;
                }
            }
        });
        if !open || saved { self.preset_dialog_node = None; }
    }

    fn ramp_preview_strip(ui: &mut egui::Ui, gradient: &composition_core::RampData, mode: composition_core::RampMode, name: &str) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(100.0), 18.0), Sense::click());
        let stops = composition_core::ramp_stops(gradient, mode);
        for index in 0..96 {
            let t = (index as f32 + 0.5) / 96.0;
            let rgba = composition_core::ramp_color(&stops, mode, t);
            let base = if index / 6 % 2 == 0 { 0.35 } else { 0.55 };
            let c = |v: f32| (255.0 * (Self::display_srgb(v) * rgba[3] + base * (1.0 - rgba[3]))).clamp(0.0, 255.0) as u8;
            let left = rect.left() + rect.width() * index as f32 / 96.0;
            let right = rect.left() + rect.width() * (index + 1) as f32 / 96.0;
            ui.painter().rect_filled(Rect::from_min_max(Pos2::new(left, rect.top()), Pos2::new(right, rect.bottom())), egui::CornerRadius::ZERO, Color32::from_rgb(c(rgba[0]), c(rgba[1]), c(rgba[2])));
        }
        if !name.is_empty() {
            let center = composition_core::ramp_color(&stops, mode, 0.5);
            let brightness = (center[0] * 0.2126 + center[1] * 0.7152 + center[2] * 0.0722) * center[3] + 0.45 * (1.0 - center[3]);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, name, FontId::proportional(12.0), if brightness > 0.5 { Color32::BLACK } else { Color32::WHITE });
        }
        response
    }

    fn length_opacity_editor(ui: &mut egui::Ui, key: impl std::hash::Hash + std::fmt::Debug, profile: &mut Profile) -> bool {
        let mut changed = false;
        egui::CollapsingHeader::new("Length Opacity").id_salt(("length-opacity", &key)).show(ui, |ui| {

            let mut remove = None;
            for index in 0..profile.points.len() {
                let count = profile.points.len();
                ui.horizontal(|ui| {
                    ui.label(format!("{}", index + 1));
                    if index == 0 || index + 1 == count { ui.label(if index == 0 { "Start" } else { "End" }); }
                    else {
                        let lower = profile.points[index - 1][0] + 1e-6;
                        let upper = profile.points[index + 1][0] - 1e-6;
                        let mut position = profile.points[index][0];
                        if Self::number_field(ui, (&key, index, "position"), &mut position) && lower <= upper { profile.points[index][0] = position.clamp(lower, upper); changed = true; }
                        if ui.small_button("×").clicked() { remove = Some(index); }
                    }
                    let mut alpha = profile.points[index][1];
                    if Self::number_field(ui, (&key, index, "alpha"), &mut alpha) { profile.points[index][1] = alpha.clamp(0.0, 1.0); changed = true; }
                });
            }
            if let Some(index) = remove { profile.points.remove(index); changed = true; }
            if profile.points.len() < 128 && ui.small_button("+ Point").clicked() {
                let insert = profile.points.windows(2).enumerate().max_by(|(_, a), (_, b)| (a[1][0] - a[0][0]).total_cmp(&(b[1][0] - b[0][0]))).map(|(index, _)| index + 1).unwrap_or(1);
                let a = profile.points[insert - 1]; let b = profile.points[insert];
                profile.points.insert(insert, [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]);
                changed = true;
            }
        });
        changed
    }

    fn number_field<T>(ui: &mut egui::Ui, key: impl std::hash::Hash + std::fmt::Debug, value: &mut T) -> bool
    where T: Copy + PartialEq + std::fmt::Display + std::str::FromStr {
        let id = ui.make_persistent_id(("numeric-enter", key));
        let mut draft = ui.ctx().data_mut(|data| data.get_temp::<String>(id)).unwrap_or_else(|| value.to_string());
        let response = ui.add(egui::TextEdit::singleline(&mut draft).id_salt(id).desired_width(66.0));
        let enter = ui.ctx().input(|input| input.key_pressed(egui::Key::Enter));
        if enter && (response.has_focus() || response.lost_focus()) {
            let changed = draft.trim().parse::<T>().ok().filter(|parsed| parsed.to_string().parse::<f64>().ok().is_some_and(f64::is_finite)).is_some_and(|parsed| {
                let different = parsed != *value;
                *value = parsed;
                different
            });
            ui.ctx().data_mut(|data| data.remove::<String>(id));
            return changed;
        }
        if response.has_focus() {
            ui.ctx().data_mut(|data| data.insert_temp(id, draft));
        } else {
            ui.ctx().data_mut(|data| data.remove::<String>(id));
        }
        false
    }

    fn interactive_range(value: f32, low: f32, high: f32, positive: bool) -> std::ops::RangeInclusive<f32> {
        let padding = (high - low).abs().max(1.0) * 0.1;
        let minimum = low.min(value - padding).max(if positive { 0.0001 } else { -f32::MAX });
        let maximum = high.max(value + padding).min(f32::MAX).max(minimum + 0.0001);
        minimum..=maximum
    }

    /// Shared Grade / ColorCorrect mask controls; the node's second input is
    /// always named Mask. With nothing connected, this section is inert.
    fn mask_controls(ui: &mut egui::Ui, id: NodeId, channel: &mut MaskChannel, invert: &mut bool, input_number: usize) -> bool {
        let mut changed = false;
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(format!("Mask (input {input_number})"));
            changed |= Self::enum_dropdown(ui, (id, "mask-channel"), channel, &[
                ("Luma", MaskChannel::Luma), ("Red", MaskChannel::Red), ("Green", MaskChannel::Green),
                ("Blue", MaskChannel::Blue), ("Alpha", MaskChannel::Alpha),
            ]);
            changed |= ui.checkbox(invert, "Invert").changed();
        });

        changed
    }

    fn angle_parameter_row(ui: &mut egui::Ui, node: NodeId, label: &str, radians: &mut f32, low: f32, high: f32) -> bool {
        let mut degrees = radians.to_degrees();
        if Self::scalar_parameter_row(ui, node, label, &mut degrees, low, high, false) {
            let degrees = degrees.clamp(low, high);
            *radians = degrees.to_radians();
            return true;
        }
        false
    }

    fn scalar_parameter_row(ui: &mut egui::Ui, node: NodeId, label: &str, value: &mut f32, low: f32, high: f32, positive: bool) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(label);
            let mut typed = *value;
            if Self::number_field(ui, (node, "color-correct", label), &mut typed) && typed.is_finite() && (!positive || typed > 0.0) {
                *value = typed;
                changed = true;
            }
            let range = Self::interactive_range(*value, low, high, positive);
            changed |= ui.add_sized([ui.available_width().max(72.0), 18.0], egui::Slider::new(value, range).show_value(false)).on_hover_text(format!("Drag to change {label}; use the adjacent field to enter an exact value")).changed();
        });
        changed
    }

    fn shift_rgb_preserving_balance(values: &mut [f32; 3], requested_mean: f32, positive: bool) -> bool {
        let original_mean = values.iter().map(|component| *component / 3.0).sum::<f32>();
        let mut delta = requested_mean - original_mean;
        if positive {
            let smallest = values.iter().copied().fold(f32::INFINITY, f32::min);
            delta = delta.max(0.0001 - smallest);
        }
        if !delta.is_finite() || delta == 0.0 || values.iter().any(|component| !(*component + delta).is_finite()) { return false; }
        for component in values { *component += delta; }
        true
    }

    fn grade_rgb_row(ui: &mut egui::Ui, label: &str, values: &mut [f32; 3], low: f32, high: f32, positive: bool) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(label);
            let original_mean = values.iter().map(|component| *component / 3.0).sum::<f32>();
            let minimum = if positive { original_mean + 0.0001 - values.iter().copied().fold(f32::INFINITY, f32::min) } else { -f32::MAX };
            let mut master = original_mean;
            let range = Self::interactive_range(master, low, high, false);
            let range = (*range.start()).max(minimum)..=*range.end();
            if ui.add_sized([ui.available_width().max(96.0), 18.0], egui::Slider::new(&mut master, range).show_value(false)).on_hover_text("Drag to shift all R/G/B channels equally, keeping their differences").changed() {
                changed |= Self::shift_rgb_preserving_balance(values, master, positive);
            }
        });
        ui.horizontal(|ui| {
            for (index, component) in values.iter_mut().enumerate() {
                let (name, color) = match index {
                    0 => ("R", Color32::from_rgb(242, 100, 100)),
                    1 => ("G", Color32::from_rgb(112, 220, 121)),
                    _ => ("B", Color32::from_rgb(115, 159, 246)),
                };
                ui.label(egui::RichText::new(name).color(color));
                let mut next = *component;
                if ui.add_sized([64.0, 20.0], egui::DragValue::new(&mut next).speed(0.01)).on_hover_text(format!("Drag {name} to adjust independently; double-click to type an exact value")).changed()
                    && next.is_finite() && (!positive || next > 0.0) {
                    *component = next;
                    changed = true;
                }
            }
        });
        changed
    }

    fn ofx_color_channels(value: &Value) -> Option<(Vec<f32>, usize)> {
        let array = value.as_array()?;
        if array.len() != 3 && array.len() != 4 { return None; }
        let mut channels = Vec::with_capacity(array.len());
        for item in array {
            let number = item.as_f64()?;
            if !number.is_finite() || number < f32::MIN as f64 || number > f32::MAX as f64 { return None; }
            channels.push(number as f32);
        }
        let length = channels.len();
        Some((channels, length))
    }

    fn ofx_color_field(ui: &mut egui::Ui, value: &mut Value) -> bool {
        let Some((channels, length)) = Self::ofx_color_channels(value) else { return false; };
        if length == 3 {
            let mut rgb = [channels[0], channels[1], channels[2]];
            if ui.color_edit_button_rgb(&mut rgb).changed() { *value = json!(rgb); return true; }
        } else {
            let mut rgba = [channels[0], channels[1], channels[2], channels[3]];
            if ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed() { *value = json!(rgba); return true; }
        }
        false
    }

    fn ofx_parameter_field(ui: &mut egui::Ui, node_id: NodeId, name: &str, value: &mut Value, kind: Option<&OnscreenControlKind>) -> bool {
        match kind {
            Some(OnscreenControlKind::Color) => return Self::ofx_color_field(ui, value),
            Some(OnscreenControlKind::Slider { min, max }) => {
                if let Some(number) = value.as_f64() {
                    let mut number = number as f32;
                    if ui.add(egui::Slider::new(&mut number, *min..=*max).show_value(true)).changed() {
                        *value = json!(number);
                        return true;
                    }
                }
                return false;
            }
            Some(OnscreenControlKind::Checkbox) => {
                if let Some(boolean) = value.as_bool() {
                    let mut boolean = boolean;
                    if ui.checkbox(&mut boolean, "").changed() { *value = json!(boolean); return true; }
                }
                return false;
            }
            Some(OnscreenControlKind::Dropdown { options }) => {
                if let Some(text) = value.as_str() {
                    let mut selected = text.to_owned();
                    egui::ComboBox::from_id_salt((node_id, "ofx-choice", name)).selected_text(selected.as_str()).show_ui(ui, |ui| {
                        for option in options { ui.selectable_value(&mut selected, option.clone(), option.as_str()); }
                    });
                    if selected != text { *value = json!(selected); return true; }
                }
                return false;
            }
            Some(OnscreenControlKind::Point) | Some(OnscreenControlKind::Area) => {
                if let Some(array) = value.as_array() {
                    let mut numbers = array.iter().filter_map(Value::as_f64).collect::<Vec<_>>();
                    let mut changed = false;
                    for (index, number) in numbers.iter_mut().enumerate() { changed |= Self::number_field(ui, (node_id, "ofx-control", name, index), number); }
                    if changed { *value = json!(numbers); }
                    return changed;
                }
                return false;
            }
            None => {}
        }
        if let Some(number) = value.as_f64() {
            let mut number = number;
            if Self::number_field(ui, (node_id, "ofx", name), &mut number) { *value = json!(number); return true; }
        } else if let Some(boolean) = value.as_bool() {
            let mut boolean = boolean;
            if ui.checkbox(&mut boolean, "").changed() { *value = json!(boolean); return true; }
        } else if let Some(text) = value.as_str() {
            let mut text = text.to_owned();
            if ui.text_edit_singleline(&mut text).changed() { *value = json!(text); return true; }
        } else if let Some(array) = value.as_array() {
            if array.iter().all(Value::is_number) {
                let mut numbers = array.iter().filter_map(Value::as_f64).collect::<Vec<_>>();
                let mut changed = false;
                for (index, number) in numbers.iter_mut().enumerate() { changed |= Self::number_field(ui, (node_id, "ofx-array", name, index), number); }
                if changed { *value = json!(numbers); return true; }
            } else { ui.label(value.to_string()); }
        } else { ui.label(value.to_string()); }
        false
    }

    fn ofx_control_hint(parameter_type: &str, value: &Value) -> &'static str {
        match parameter_type {
            "OfxParamTypeDouble2D" if value.as_array().is_some_and(|values| values.len() == 2) => "point",
            "OfxParamTypeRGB" | "OfxParamTypeRGBA" if value.is_array() => "color",
            "OfxParamTypeBoolean" if value.is_boolean() => "toggle",
            _ => "",
        }
    }

    fn ofx_field_row(ui: &mut egui::Ui, node_id: NodeId, name: &str, parameters: &mut std::collections::BTreeMap<String, Value>, _hidden: &BTreeSet<String>, described: &[composition_core::OnscreenControl], layout: &[composition_core::OfxParameterLayout]) -> bool {
        let kind = described.iter().find(|control| control.parameter == name).map(|control| &control.kind);
        let metadata = layout.iter().find(|item| item.name == name);
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(name);
            if let Some(value) = parameters.get_mut(name) {
                if let Some(choice) = metadata.filter(|item| item.parameter_type == "OfxParamTypeChoice" && !item.choice_options.is_empty()) {
                    changed |= ofx_layout::choice_field(ui, (node_id, "ofx-enum", name), value, choice);
                } else {
                    changed |= Self::ofx_parameter_field(ui, node_id, name, value, kind);
                }
            }
        });
        changed
    }

    fn ofx_group_rows(ui: &mut egui::Ui, node_id: NodeId, page: &ParameterPage, parameters: &mut std::collections::BTreeMap<String, Value>, hidden: &BTreeSet<String>, described: &[composition_core::OnscreenControl], layout: &[composition_core::OfxParameterLayout]) -> bool {
        let mut changed = false;
        for item in &page.items {
            match item {
                FieldGroup::Parameter(name) => { changed |= Self::ofx_field_row(ui, node_id, name, parameters, hidden, described, layout); }
                FieldGroup::Group { name, parameters: names } => {
                    if names.is_empty() { continue; }
                    egui::CollapsingHeader::new(name).id_salt((node_id, "ofx-group", &page.name, name)).default_open(true).show(ui, |ui| {
                        for field in names { changed |= Self::ofx_field_row(ui, node_id, field, parameters, hidden, described, layout); }
                    });
                }
            }
        }
        changed
    }

    fn spatial_targets_editor(&mut self, ui: &mut egui::Ui, graph: &Graph, node: &Node, targets: &mut composition_core::TransformTargets) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("Transform data");
            changed |= ui.checkbox(&mut targets.raster, "Raster").changed();
            changed |= ui.checkbox(&mut targets.curves, "Curves").changed();
            changed |= ui.checkbox(&mut targets.points, "Points").changed();
        });
        egui::CollapsingHeader::new("Data channels").id_salt((node.id, "spatial-channel-list")).show(ui, |ui| {
            let mut channels = node.inputs.first().and_then(|id| *id).and_then(|id| graph.node(id))
                .map(|source| Self::output_socket_channels(graph, source, node.input_outputs.first().copied().unwrap_or(0), 0)).unwrap_or_default();
            let host_revision = self.effect_session.as_ref().map_or(0, |session| session.host_context_revision());
            let graph_revision = self.controller.lock().expect("controller lock").graph_render_revision();
            let key = egui::Id::new(("spatial-data-preview", node.id, self.timeline_channel.frame(), graph_revision, host_revision));
            let mut cached = ui.ctx().data(|data| data.get_temp::<Result<Vec<(String, String)>, String>>(key));
            let refresh = ui.small_button("Refresh input channels").clicked();
            if (refresh || cached.is_none()) && node.inputs.first().copied().flatten().is_some() {
                let source = node.inputs[0].expect("connected spatial node");
                let settings = self.controller.lock().expect("controller lock").settings().clone();
                let mut inspected = graph.clone();
                let external: std::sync::Arc<dyn composition_node_api::ExternalSource> = if let Some(session) = &self.effect_session {
                    if let Ok(context) = session.context_node(inspected.context_fields(), self.timeline_channel.frame(), self.timeline_channel.time()) { inspected.set_context_override(context); }
                    if let Some(reader) = inspected.nodes().iter().find(|candidate| candidate.name == composecraft_runtime::INPUT_NAME).map(|candidate| candidate.id) {
                        let raster = session.float_raster().map(|(width, height, _, pixels)| (*width, *height, pixels.clone()));
                        std::sync::Arc::new(transient_diagnostics::HostFileSource::new(std::sync::Arc::new(inspected.clone()), reader, raster))
                    } else { transient_diagnostics::file_source(std::sync::Arc::new(inspected.clone())) }
                } else { transient_diagnostics::file_source(std::sync::Arc::new(inspected.clone())) };
                let result = transient_diagnostics::inspect_channels(inspected, settings, (source, node.input_outputs.first().copied().unwrap_or(0)), self.timeline_channel.frame(), external);
                ui.ctx().data_mut(|data| data.insert_temp(key, result.clone()));
                cached = Some(result);
            }
            if let Some(Ok(actual)) = cached {
                channels = actual.into_iter().filter_map(|(name, kind)| {
                    let family = match kind.as_str() { "Raster" => "raster", "Curve" | "Curves" | "NativeCurves" => "curve", "Point" | "Point/RGBA" => "point", _ => return None };
                    Some((name, family))
                }).collect();
            }
            let has_native = channels.contains_key("native.curves");
            for (name, family) in channels {
                if !matches!(family, "raster" | "curve" | "point") || matches!(name.as_str(), "raster info" | "size") { continue; }
                let mut enabled = !targets.excluded.contains(&name);
                if ui.checkbox(&mut enabled, format!("{name}  [{family}]")).changed() {
                    if enabled { targets.excluded.retain(|item| item != &name); }
                    else { targets.excluded.push(name.clone()); }
                    changed = true;
                }
            }
            if has_native { for name in self.incoming_native_curve_names(node.inputs.first().copied().flatten()) {
                let mut enabled = !targets.excluded.contains(&name);
                if ui.checkbox(&mut enabled, format!("{name}  [native curve]")).changed() {
                    if enabled { targets.excluded.retain(|entry| entry != &name); }
                    else { targets.excluded.push(name.clone()); }
                    changed = true;
                }
            } }
            ui.horizontal(|ui| {
                ui.label("Exclude by name");
                let mut names = targets.excluded.join(", ");
                if ui.text_edit_singleline(&mut names).changed() {
                    targets.excluded = names.split(',').map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned).collect();
                    changed = true;
                }
            });
        });
        changed
    }

    fn inspector(&mut self, ui: &mut egui::Ui, node_id: NodeId) {
        let graph = self.snapshot();
        let Some(node) = graph.node(node_id).cloned() else {
            ui.label("Select a node to edit its parameters.");
            return;
        };
        let mut operation = node.op.clone();
        if !node.bindings.is_empty() {
            let frame = self.timeline_channel.frame();
            if let Ok(controller) = self.controller.lock() {
                if let Ok(graph) = controller.preview_graph(frame).and_then(|graph| if self.container_path.is_empty() { Ok(graph) } else { graph.scoped(&self.container_path).map_err(|error| error.to_string()) }) {
                    if let Ok(context) = composition_core::ContextNode::new(frame, self.timeline_channel.time(), graph.context_fields().clone()) {
                        if let Ok(resolved) = graph.resolved_operation(node.id, frame, &context) { operation = resolved; }
                    }
                }
            }
        }
        let mut changed = false;
        let mut resize_container = None;
        match &mut operation {
            NodeOp::AnimCurve { time, splines } => {
                ui.horizontal(|ui| { ui.label("Time"); changed |= Self::number_field(ui, (node.id,"anim-time"), time); });
                let mut remove = None;
                for (index, spline) in splines.iter_mut().enumerate() {
                    egui::CollapsingHeader::new(&spline.name).id_salt((node.id,"anim",index)).default_open(true).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Name"); changed |= ui.text_edit_singleline(&mut spline.name).changed();
                            if ui.small_button("×").clicked() { remove = Some(index); }
                        });
                        changed |= ui.color_edit_button_srgb(&mut spline.color).changed();
                        use composition_core::CurveExtrapolation::{Constant,Slope};
                        ui.horizontal(|ui| { ui.label("Pre"); changed |= Self::enum_dropdown(ui,(node.id,index,"pre"),&mut spline.pre,&[("Constant",Constant),("Slope",Slope)]); });
                        ui.horizontal(|ui| { ui.label("Post"); changed |= Self::enum_dropdown(ui,(node.id,index,"post"),&mut spline.post,&[("Constant",Constant),("Slope",Slope)]); });
                    });
                }
                if let Some(i) = remove { splines.remove(i); self.curve_editor.spline_removed(node.id,i); changed = true; }
                if ui.button("+ Spline").clicked() {
                    let mut spline = composition_core::AnimSpline::default();
                    let index = (1..).find(|i| !splines.iter().any(|s| s.name == format!("value{i}"))).unwrap_or(1);
                    spline.name = format!("value{index}"); splines.push(spline); changed = true;
                }
                if ui.button("Curve Editor").clicked() { self.curve_tab = true; self.console_active = false; self.performance_diagnostics_tab = false; }
            }
            NodeOp::Blur { radius } => {
                ui.horizontal(|ui| { ui.label("Radius (px)"); changed |= ui.add(egui::DragValue::new(radius).range(0.0..=32.0).speed(0.1)).changed(); });
            }
            NodeOp::Solid { rgba } => {
                ui.horizontal(|ui| {
                    ui.label("Color RGBA");
                    changed |= ui.color_edit_button_rgba_unmultiplied(rgba).changed();
                });
            }
            NodeOp::Background { rgba, width, height } => {
                ui.horizontal(|ui| {
                    ui.label("Color RGBA");
                    changed |= ui.color_edit_button_rgba_unmultiplied(rgba).changed();
                });
                ui.horizontal(|ui| {
                    ui.label("Fallback size");
                    changed |= Self::number_field(ui, (node.id, "fallback-width"), width).then(|| *width = (*width).clamp(1, 32768)).is_some();
                    ui.label("×");
                    changed |= Self::number_field(ui, (node.id, "fallback-height"), height).then(|| *height = (*height).clamp(1, 32768)).is_some();
                });

            }
            NodeOp::Checkerboard { color_a, color_b, cell_size, width, height } => {
                ui.horizontal(|ui| { ui.label("Color A"); changed |= ui.color_edit_button_rgba_unmultiplied(color_a).changed(); });
                ui.horizontal(|ui| { ui.label("Color B"); changed |= ui.color_edit_button_rgba_unmultiplied(color_b).changed(); });
                ui.horizontal(|ui| {
                    ui.label("Cell size");
                    changed |= Self::number_field(ui, (node.id, "cell-size"), cell_size).then(|| *cell_size = (*cell_size).clamp(1.0, 4096.0)).is_some();
                });
                ui.horizontal(|ui| {
                    ui.label("Fallback size");
                    changed |= Self::number_field(ui, (node.id, "fallback-width"), width).then(|| *width = (*width).clamp(1, 32768)).is_some();
                    ui.label("×");
                    changed |= Self::number_field(ui, (node.id, "fallback-height"), height).then(|| *height = (*height).clamp(1, 32768)).is_some();
                });

            }
            NodeOp::Pattern { settings } => {
                changed |= Self::pattern_settings_editor(ui, node.id, settings);

            }
            NodeOp::VectorField { settings, mode } => {
                changed |= Self::pattern_settings_editor(ui, node.id, settings);
                ui.horizontal(|ui| {
                    ui.label("Vector Mode");
                    changed |= Self::enum_dropdown(ui, (node.id, "vector-mode"), mode, &[
                        ("Independent", FieldVectorMode::Independent), ("Gradient", FieldVectorMode::Gradient), ("Curl", FieldVectorMode::Curl),
                    ]);
                });

            }
            NodeOp::Displace { amount, border, interpolation } => {

                changed |= Self::scalar_parameter_row(ui, node.id, "Strength X", &mut amount[0], -64.0, 64.0, false);
                changed |= Self::scalar_parameter_row(ui, node.id, "Strength Y", &mut amount[1], -64.0, 64.0, false);
                for axis in amount.iter_mut() { *axis = (*axis).clamp(-512.0, 512.0); }
                ui.horizontal(|ui| {
                    ui.label("Interpolation");
                    changed |= Self::enum_dropdown(ui, (node.id, "displace-interpolation"), interpolation, &[
                        ("Nearest", InterpolationMode::NearestPoint), ("Bilinear", InterpolationMode::Bilinear), ("Bicubic", InterpolationMode::Bicubic),
                    ]);
                });
                ui.horizontal(|ui| {
                    ui.label("Border");
                    changed |= Self::enum_dropdown(ui, (node.id, "displace-border"), border, &[
                        ("Color", FitBorderMode::Color), ("Clamp", FitBorderMode::Clamp), ("Periodic", FitBorderMode::Periodic),
                    ]);
                });

            }
            NodeOp::Fit { mode, align, border, bgcolor, interpolation, width, height } => {
                ui.horizontal(|ui| {
                    ui.label("Fallback size");
                    changed |= Self::number_field(ui, (node.id, "fallback-width"), width).then(|| *width = (*width).clamp(1, 32768)).is_some();
                    ui.label("×");
                    changed |= Self::number_field(ui, (node.id, "fallback-height"), height).then(|| *height = (*height).clamp(1, 32768)).is_some();
                });
                ui.horizontal(|ui| {
                    ui.label("Background");
                    changed |= ui.color_edit_button_rgba_unmultiplied(bgcolor).changed();
                });
                ui.horizontal(|ui| {
                    ui.label("Mode");
                    changed |= Self::enum_dropdown(ui, (node.id, "mode"), mode, &[("Fit", FitMode::Fit), ("Fill", FitMode::Fill), ("Unscaled", FitMode::Unscaled), ("VFit", FitMode::VFit), ("HFit", FitMode::HFit)]);
                });
                ui.horizontal(|ui| {
                    ui.label("Interpolation");
                    changed |= Self::enum_dropdown(ui, (node.id, "interpolation"), interpolation, &[("Nearest Point", InterpolationMode::NearestPoint), ("Bilinear", InterpolationMode::Bilinear), ("Bicubic", InterpolationMode::Bicubic)]);
                });
                ui.horizontal(|ui| {
                    ui.label("Border");
                    changed |= Self::enum_dropdown(ui, (node.id, "border"), border, &[("Color", FitBorderMode::Color), ("Clamp", FitBorderMode::Clamp), ("Periodic", FitBorderMode::Periodic)]);
                });
                let align_items: &[( &str, FitAlign )] = match mode {
                    FitMode::VFit => &[("Left", FitAlign::Start), ("Center", FitAlign::Center), ("Right", FitAlign::End)],
                    FitMode::HFit => &[("Top", FitAlign::Start), ("Middle", FitAlign::Center), ("Bottom", FitAlign::End)],
                    _ => &[("Start", FitAlign::Start), ("Center", FitAlign::Center), ("End", FitAlign::End)],
                };
                ui.horizontal(|ui| {
                    ui.label("Align");
                    changed |= Self::enum_dropdown(ui, (node.id, "align"), align, align_items);
                });

            }
            NodeOp::Read { filename, first_frame, last_frame, before, after } => {
                self.bind_node_timeline(node.id);
                ui.label("File");
                ui.horizontal(|ui| {
                    if ui.small_button("…").on_hover_text("Choose input image").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("Images / SVG", &["jpg", "jpeg", "png", "tif", "tiff", "bmp", "tga", "webp", "exr", "svg"]).pick_file() {
                            if let Some((pattern, first, last)) = composecraft_automation::discover_sequence(&path) {
                                *filename = pattern;
                                *first_frame = first;
                                *last_frame = last;
                            } else { *filename = path.to_string_lossy().to_string(); }
                            changed = true;
                        }
                    }
                    changed |= ui.add(egui::TextEdit::singleline(filename).desired_width(ui.available_width())).changed();
                });
                ui.horizontal(|ui| {
                    ui.label("First");
                    changed |= Self::number_field(ui, (node.id, "first-frame"), first_frame);
                    ui.label("Last");
                    changed |= Self::number_field(ui, (node.id, "last-frame"), last_frame);
                });
                ui.horizontal(|ui| {

                    if ui.small_button("Inspect raster").clicked() {
                        let result = self.controller.lock().expect("controller lock").reader_raster_format(node.id);
                        self.status = match result {
                            Ok(Some(format)) => format!("Reader raster: {:?}, {:?}, source {:?}", format.dimensions, format.components, format.source_sample_format),
                            Ok(None) => "Reader did not declare a raster".into(),
                            Err(error) => format!("Reader metadata: {error}"),
                        };
                    }
                });
                ui.horizontal(|ui| { ui.label("Before"); changed |= Self::boundary_picker(ui, (node.id, "before"), before); });
                ui.horizontal(|ui| { ui.label("After"); changed |= Self::boundary_picker(ui, (node.id, "after"), after); });
            }
            NodeOp::Write { filename, first_frame, last_frame, frame_increment, renderable, format, force_resolution, roi_rows, delay, border, interpolation } => {
                changed |= ui.checkbox(renderable, "Renderable").on_hover_text("Participates in explicit render jobs and diagnostic HTTP rendering; Viewer is unaffected").changed();
                self.bind_node_timeline(node.id);
                ui.label("File");
                ui.horizontal(|ui| {
                    if ui.small_button("…").on_hover_text("Choose output image").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("Images", &["jpg", "jpeg", "png", "tif", "tiff", "bmp", "tga", "webp", "exr"]).save_file() {
                            let mut selected = path;
                            if *first_frame < *last_frame {
                                if let (Some(stem), Some(ext)) = (selected.file_stem().and_then(|name| name.to_str()), selected.extension().and_then(|name| name.to_str())) {
                                    let sequence = format!("{stem}.####.{ext}");
                                    selected.set_file_name(sequence);
                                }
                            }
                            *filename = selected.to_string_lossy().to_string();
                            changed = true;
                        }
                    }
                    changed |= ui.add(egui::TextEdit::singleline(filename).desired_width(ui.available_width())).changed();
                });
                ui.horizontal(|ui| {
                    ui.label("First");
                    changed |= Self::number_field(ui, (node.id, "first-frame"), first_frame);
                    ui.label("Last");
                    changed |= Self::number_field(ui, (node.id, "last-frame"), last_frame);
                    ui.label("Step");
                    changed |= Self::number_field(ui, (node.id, "frame-increment"), frame_increment).then(|| *frame_increment = (*frame_increment).clamp(1, 100)).is_some();
                });
                ui.horizontal(|ui| {
                    changed |= ui.checkbox(force_resolution, "Force resolution").changed();
                });
                if *force_resolution {
                    ui.horizontal(|ui| {
                        ui.label("Output size");
                        let target = format.get_or_insert_with(|| composition_core::RasterFormat::rgba32f(Some([1920, 1080])));
                        let dimensions = target.dimensions.get_or_insert([1920, 1080]);
                        changed |= Self::number_field(ui, (node.id, "writer-width"), &mut dimensions[0]).then(|| dimensions[0] = dimensions[0].clamp(1, 32768)).is_some();
                        ui.label("×");
                        changed |= Self::number_field(ui, (node.id, "writer-height"), &mut dimensions[1]).then(|| dimensions[1] = dimensions[1].clamp(1, 32768)).is_some();
                    });
                }
                ui.horizontal(|ui| {
                    ui.label("ROI rows");
                    changed |= Self::number_field(ui, (node.id, "roi-rows"), roi_rows).then(|| *roi_rows = (*roi_rows).clamp(1, 256)).is_some();
                    ui.label("Delay (ms)");
                    changed |= Self::number_field(ui, (node.id, "delay"), delay).then(|| *delay = (*delay).clamp(0, 60_000)).is_some();
                });
                ui.horizontal(|ui| {
                    ui.label("Border");
                    changed |= Self::enum_dropdown(ui, (node.id, "writer-border"), border, &[("Color", FitBorderMode::Color), ("Clamp", FitBorderMode::Clamp), ("Periodic", FitBorderMode::Periodic)]);
                });
                ui.horizontal(|ui| {
                    ui.label("Interpolation");
                    changed |= Self::enum_dropdown(ui, (node.id, "writer-interp"), interpolation, &[("Nearest Point", InterpolationMode::NearestPoint), ("Bilinear", InterpolationMode::Bilinear), ("Bicubic", InterpolationMode::Bicubic)]);
                });
                if ui.add_enabled(*renderable, egui::Button::new("Render This Write...")).clicked() {
                    self.command("render.enqueue", json!({"write":node.id}));
                    self.show_render_queue = true;
                }
            }
            NodeOp::Shape { mode, rgba, corner_one, corner_two, options } => {
                changed |= Self::enum_dropdown(ui, (node.id, "shape-mode"), mode, &[("Box", composition_core::ShapeMode::Box), ("Circle", composition_core::ShapeMode::Circle)]);
                ui.horizontal(|ui| { ui.label("Color"); changed |= ui.color_edit_button_rgba_unmultiplied(rgba).changed(); });
                for (index, point) in [corner_one, corner_two].into_iter().enumerate() { ui.horizontal(|ui| { ui.label("Corner"); for (axis, value) in point.iter_mut().enumerate() { changed |= Self::number_field(ui, (node.id, "shape-corner", index, axis), value); } }); }
                changed |= Self::generator_properties(ui, node.id, options, true);
            }
            NodeOp::Ramp { mode, gradient, options } => {
                if Self::enum_dropdown(ui, (node.id, "ramp-mode"), mode, &[("Linear", composition_core::RampMode::Linear), ("Radial", composition_core::RampMode::Radial), ("Conical", composition_core::RampMode::Conical), ("Heightmap", composition_core::RampMode::Heightmap)]) {
                    if *mode == composition_core::RampMode::Conical { composition_core::seed_conical_vertices(gradient); }
                    changed = true;
                }
                Self::ramp_preview_strip(ui, gradient, *mode, "");
                let kind = composecraft_automation::presets::node_type(&node.op);
                if self.preset_catalog.get(&node.id).is_none_or(|(previous, _)| previous != &kind) {
                    if let Some(value) = self.command("preset.list", json!({"id":node.id})) { self.preset_catalog.insert(node.id, (kind, value)); }
                }
                let catalog = self.preset_catalog.get(&node.id).map(|(_, value)| value.clone()).unwrap_or(Value::Null);
                ui.horizontal(|ui| {
                    ui.menu_button("Gradient presets ▾", |ui| {
                        if let Some(items) = catalog.get("presets").and_then(Value::as_array) {
                            for entry in items {
                                let name = entry.get("name").and_then(Value::as_str).unwrap_or("");
                                let path = entry.get("path").and_then(Value::as_str).unwrap_or("");
                                let values = composecraft_automation::presets::load(&node, path, name).unwrap_or_default();
                                if let Some(saved) = values.get("gradient").and_then(|value| serde_json::from_value::<composition_core::RampData>(value.clone()).ok()) {
                                    let saved_mode = values.get("mode").and_then(|value| serde_json::from_value::<composition_core::RampMode>(value.clone()).ok()).unwrap_or(*mode);
                                    if Self::ramp_preview_strip(ui, &saved, saved_mode, name).clicked() {
                                        let frame = self.timeline_channel.frame();
                                        if self.command("preset.apply", json!({"id":node.id,"name":name,"source":path,"frame":frame})).is_some() { self.status = format!("Gradient preset: {name}"); }
                                        ui.close();
                                    }
                                }
                            }
                        }
                    });
                    if ui.small_button("+ Save").on_hover_text("Save gradient and mode with the existing node presets").clicked() {
                        self.preset_dialog_node = Some(node.id);
                        self.preset_dialog_name = "Gradient".into();
                        self.preset_dialog_suggestion.clear();
                        self.preset_dialog_selected = HashSet::from(["gradient".into(), "mode".into()]);
                    }
                });
                ui.separator();
                ui.strong(format!("Gradient points ({})", gradient.vertices.len() + 2));
                let mut remove = None;
                for (index, vertex) in std::iter::once(&mut gradient.start).chain(std::iter::once(&mut gradient.end)).chain(gradient.vertices.iter_mut()).enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("#{}", index + 1));
                        for (axis, value) in vertex.point.iter_mut().enumerate() {
                            ui.label(if axis == 0 { "X" } else { "Y" });
                            changed |= Self::number_field(ui, (node.id, "ramp-point", index, axis), value);
                        }
                        changed |= Self::straight_vertex_color_button(ui, &mut vertex.rgba, true);
                        if index >= 2 && ui.small_button("×").clicked() { remove = Some(index - 2); }
                    });
                }
                if let Some(index) = remove { gradient.vertices.remove(index); changed = true; }
                if gradient.vertices.len() < 256 && ui.small_button("+ Point").clicked() {
                    let rgba = composition_core::ramp_color(&composition_core::ramp_stops(gradient, *mode), *mode, 0.5);
                    gradient.vertices.push(composition_core::RampVertex {
                        point: [(gradient.start.point[0] + gradient.end.point[0]) * 0.5, (gradient.start.point[1] + gradient.end.point[1]) * 0.5],
                        rgba,
                    });
                    changed = true;
                }
                changed |= Self::generator_properties(ui, node.id, options, true);
            }
            NodeOp::PolyCurve { curve, curve_source, extra_curves, primary_enabled, primary_file_path, primary_file, primary_blend, fill_enabled, stroke_enabled, fill, stroke, stroke_width, join, cap, adaptive_sampling, max_segment_length_px, max_deviation_px, options } => {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("Curve blocks ({})", 1 + extra_curves.len()));
                    if ui.button("+ Curve").clicked() { extra_curves.push(composition_core::PolyCurveLayer::default()); self.active_polycurve.insert(node.id, extra_curves.len()); changed = true; }
                    if !extra_curves.is_empty() && ui.small_button("Remove selected").clicked() {
                        let active = self.active_polycurve.get(&node.id).copied().unwrap_or(0).min(extra_curves.len());
                        if active == 0 {
                            let block = extra_curves.remove(0);
                            *curve = block.curve; *fill_enabled = block.fill_enabled; *stroke_enabled = block.stroke_enabled;
                            *fill = block.fill; *stroke = block.stroke; *stroke_width = block.stroke_width;
                            *join = block.join; *cap = block.cap; *primary_file_path = block.file_path;
                            *primary_file = block.file; *primary_blend = block.blend; *primary_enabled = block.enabled;
                        } else { extra_curves.remove(active - 1); }
                        self.active_polycurve.insert(node.id, active.min(extra_curves.len()));
                        changed = true;
                    }
                });
                let is_active = self.active_polycurve.get(&node.id).copied().unwrap_or(0) == 0;
                ui.horizontal(|ui| {
                    if ui.selectable_label(is_active, "Curve 1 (primary)").clicked() { self.active_polycurve.insert(node.id, 0); }
                    if !extra_curves.is_empty() && ui.small_button("↓").on_hover_text("Move primary below second curve").clicked() {
                        let next = &mut extra_curves[0];
                        std::mem::swap(curve, &mut next.curve);
                        std::mem::swap(fill, &mut next.fill); std::mem::swap(stroke, &mut next.stroke);
                        std::mem::swap(fill_enabled, &mut next.fill_enabled); std::mem::swap(stroke_enabled, &mut next.stroke_enabled);
                        std::mem::swap(stroke_width, &mut next.stroke_width); std::mem::swap(join, &mut next.join);
                        std::mem::swap(cap, &mut next.cap); std::mem::swap(primary_file_path, &mut next.file_path);
                        std::mem::swap(primary_file, &mut next.file); std::mem::swap(primary_blend, &mut next.blend); std::mem::swap(primary_enabled, &mut next.enabled);
                        let active = self.active_polycurve.get(&node.id).copied().unwrap_or(0);
                        self.active_polycurve.insert(node.id, match active { 0 => 1, 1 => 0, _ => active });
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    changed |= ui.checkbox(primary_enabled, "Enabled").changed();
                    ui.label("Blend"); changed |= Self::enum_dropdown(ui, (node.id, "primary-blend"), primary_blend, &[ ("Over", MergeOperation::Over), ("On Top", MergeOperation::OnTop), ("Behind", MergeOperation::Behind), ("Plus", MergeOperation::Plus), ("Multiply", MergeOperation::Multiply), ("Screen", MergeOperation::Screen), ("Difference", MergeOperation::Difference) ]);
                });
                let mut load_primary_path = false;
                ui.horizontal(|ui| {
                    ui.label("Curve JSON");
                    let response = ui.add(egui::TextEdit::singleline(primary_file_path).desired_width(220.0));
                    changed |= response.changed();
                    load_primary_path |= response.lost_focus() && !primary_file_path.is_empty();
                    if ui.small_button("Browse").clicked() { if let Some(path) = rfd::FileDialog::new().add_filter("Craft NURBS", &["json"]).pick_file() { *primary_file_path = path.to_string_lossy().into_owned(); changed = true; load_primary_path = true; } }
                });
                if load_primary_path {
                    match Self::load_polycurve_bundle(primary_file_path) {
                        Ok((imported, file)) => { *curve = imported; *primary_file = Some(file); *curve_source = CurveSource::Local; changed = true; },
                        Err(error) => self.status = format!("CurveFile import: {error}"),
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("Import / Reset from JSON").clicked() {
                        match Self::load_polycurve_bundle(primary_file_path) {
                            Ok((imported, file)) => { *curve = imported; *primary_file = Some(file); *curve_source = CurveSource::Local; changed = true; }
                            Err(error) => self.status = format!("CurveFile import: {error}"),
                        }
                    }
                    if ui.button("Export JSON").clicked() {
                        match Self::save_polycurve_bundle(primary_file_path, curve, primary_file.as_ref(), *stroke, *stroke_width) {
                            Ok(()) => self.status = format!("CurveFile saved: {primary_file_path}"),
                            Err(error) => self.status = format!("CurveFile export: {error}"),
                        }
                    }
                });
                if let Some(bundle) = primary_file.as_mut() {

                    for binding in &mut bundle.debris {
                        ui.horizontal(|ui| { ui.label(format!("Debris {} blend", binding.name)); changed |= Self::number_field(ui, (node.id, "db", binding.id.0), &mut binding.blend); });
                    }
                }
                ui.horizontal(|ui| {
                    ui.label("Source");
                    changed |= Self::enum_dropdown(ui, (node.id, "curve-source"), curve_source, &[("Local", CurveSource::Local), ("Input (live)", CurveSource::Input), ("Edited input", CurveSource::EditedInput)]);
                });
                if node.inputs.first().copied().flatten().is_some() && ui.button(if *curve_source == CurveSource::EditedInput { "Reload input for editing" } else { "Edit input copy" }).clicked() {
                    match self.input_curve(&node) {
                        Ok(source) => { *fill_enabled = source.fill_rgba.is_some(); if let Some(rgba) = source.fill_rgba { *fill = rgba; } *curve = source; *curve_source = CurveSource::EditedInput; self.drawing_color_target = None; changed = true; }
                        Err(error) => self.status = error,
                    }
                }
                if *curve_source != CurveSource::Input {
                    ui.horizontal(|ui| { ui.label("Curve name"); changed |= ui.text_edit_singleline(&mut curve.name).changed(); });
                    if Self::enum_dropdown(ui, (node.id, "curve-mode"), &mut curve.mode, &[("Polygon", CurveMode::Polygon), ("NURBS", CurveMode::Nurbs)]) { curve.native = None; changed = true; }
                    if ui.checkbox(&mut curve.closed, "Closed").changed() { curve.native = None; changed = true; }
                    let mut colored = curve.colored.is_some();
                    if ui.checkbox(&mut colored, "Colored NURBS").changed() {
                        curve.colored = colored.then(|| curve.colored.clone().unwrap_or_default());
                        if colored && curve.mode != CurveMode::Nurbs { curve.mode = CurveMode::Nurbs; curve.native = None; }
                        changed = true;
                    }
                    if let Some(style) = curve.colored.as_mut() {
                        changed |= Self::length_opacity_editor(ui, (node.id, 1), &mut style.length_opacity);
                    }
                    let mut topology_changed = false;
                    egui::CollapsingHeader::new(format!("Vertices ({})", curve.vertices.len())).id_salt((node.id, "poly-vertices")).show(ui, |ui| {
                        for (index, vertex) in curve.vertices.iter_mut().enumerate() {
                            egui::CollapsingHeader::new(format!("Vertex {}", index+1)).id_salt((node.id,"poly-vertex",index)).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label("X"); changed |= Self::number_field(ui, (node.id,index,"vx"), &mut vertex.point[0]);
                                    ui.label("Y"); changed |= Self::number_field(ui, (node.id,index,"vy"), &mut vertex.point[1]);
                                });
                                if ui.checkbox(&mut vertex.corner, "Corner").changed() { topology_changed = true; changed = true; }
                                ui.horizontal(|ui| {
                                    ui.label("Weight");
                                    if vertex.corner { ui.label(format!("{} (corner)", vertex.weight)); }
                                    else if Self::number_field(ui, (node.id,index,"weight"), &mut vertex.weight) { vertex.weight = vertex.weight.clamp(1e-100, 1e100); changed = true; }
                                });
                                let mut own_color = vertex.rgba.is_some();
                                if ui.checkbox(&mut own_color, "Vertex RGBA").changed() { vertex.rgba = own_color.then_some(*stroke); changed = true; }
                                if let Some(rgba) = &mut vertex.rgba { changed |= Self::straight_vertex_color_button(ui, rgba, true); }
                            });
                        }
                    });
                    if topology_changed { curve.native = None; }
                }
                ui.horizontal(|ui| { changed |= ui.checkbox(fill_enabled, "Fill").changed(); if *fill_enabled { changed |= ui.color_edit_button_rgba_unmultiplied(fill).changed(); } });
                ui.horizontal(|ui| { changed |= ui.checkbox(stroke_enabled, "Stroke").changed(); if *stroke_enabled { changed |= ui.color_edit_button_rgba_unmultiplied(stroke).changed(); } });
                if *stroke_enabled {
                    ui.horizontal(|ui| { ui.label("Stroke width"); if Self::number_field(ui, (node.id, "stroke-width"), stroke_width) { *stroke_width = stroke_width.clamp(0.0, 32768.0); changed = true; } });
                    ui.horizontal(|ui| { ui.label("Join"); changed |= Self::enum_dropdown(ui, (node.id, "stroke-join"), join, &[("Miter", composition_core::StrokeJoin::Miter), ("Round", composition_core::StrokeJoin::Round), ("Bevel", composition_core::StrokeJoin::Bevel)]); });
                    ui.horizontal(|ui| { ui.label("Cap"); changed |= Self::enum_dropdown(ui, (node.id, "stroke-cap"), cap, &[("Butt", composition_core::StrokeCap::Butt), ("Round", composition_core::StrokeCap::Round), ("Square", composition_core::StrokeCap::Square)]); });
                    if curve.colored.is_some() || *curve_source == CurveSource::Input {
                        egui::CollapsingHeader::new("Sampling quality").id_salt((node.id, "curve-sampling")).default_open(true).show(ui, |ui| {
                            changed |= ui.checkbox(adaptive_sampling, "Adaptive sampling").on_hover_text("Limit the colored stroke centerline arc length and deviation in output pixels. Off uses legacy 64-step sampling.").changed();
                            ui.add_enabled_ui(*adaptive_sampling, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label("Max segment (px)");
                                    let mut value = *max_segment_length_px;
                                    if Self::number_field(ui, (node.id, "max-segment-length-px"), &mut value) && value > 0.0 { *max_segment_length_px = value; changed = true; }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Max deviation (px)");
                                    let mut value = *max_deviation_px;
                                    if Self::number_field(ui, (node.id, "max-deviation-px"), &mut value) && value > 0.0 { *max_deviation_px = value; changed = true; }
                                });
                            });

                        });
                    }
                }
                let mut modify: Option<(usize, &'static str)> = None;
                for (index, block) in extra_curves.iter_mut().enumerate() {
                    egui::CollapsingHeader::new(format!("Curve {} · {}", index+2, block.curve.name)).id_salt((node.id, "poly-extra", index)).default_open(true).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.selectable_label(self.active_polycurve.get(&node.id).copied() == Some(index+1), "Edit onscreen").clicked() { self.active_polycurve.insert(node.id, index+1); }
                            if ui.small_button("↑").clicked() { modify = Some((index, "up")); }
                            if ui.small_button("↓").clicked() { modify = Some((index, "down")); }
                            if ui.small_button("Remove").clicked() { modify = Some((index, "delete")); }
                            changed |= ui.checkbox(&mut block.enabled, "Enabled").changed();
                        });
                        changed |= ui.text_edit_singleline(&mut block.curve.name).changed();
                        ui.horizontal(|ui| { ui.label("Blend"); changed |= Self::enum_dropdown(ui, (node.id, "extra-blend", index), &mut block.blend, &[("Over",MergeOperation::Over),("On Top",MergeOperation::OnTop),("Behind",MergeOperation::Behind),("Plus",MergeOperation::Plus),("Multiply",MergeOperation::Multiply),("Screen",MergeOperation::Screen),("Difference",MergeOperation::Difference)]); });
                        ui.horizontal(|ui| { changed |= ui.checkbox(&mut block.fill_enabled,"Fill").changed(); changed |= ui.color_edit_button_rgba_unmultiplied(&mut block.fill).changed(); });
                        ui.horizontal(|ui| { changed |= ui.checkbox(&mut block.stroke_enabled,"Stroke").changed(); changed |= ui.color_edit_button_rgba_unmultiplied(&mut block.stroke).changed(); });
                        ui.horizontal(|ui| { ui.label("Width"); changed |= Self::number_field(ui,(node.id,"extra-width",index),&mut block.stroke_width); });
                        changed |= Self::enum_dropdown(ui,(node.id,"extra-join",index),&mut block.join,&[("Round",composition_core::StrokeJoin::Round),("Bevel",composition_core::StrokeJoin::Bevel),("Miter",composition_core::StrokeJoin::Miter)]);
                        let mut colored = block.curve.colored.is_some();
                        if ui.checkbox(&mut colored,"Colored NURBS").changed() { block.curve.colored = colored.then(|| block.curve.colored.clone().unwrap_or_default()); changed = true; }
                        if let Some(style) = block.curve.colored.as_mut() {
                            changed |= Self::length_opacity_editor(ui, (node.id, index + 2), &mut style.length_opacity);
                        }
                        let mut load_block_path = false;
                        ui.horizontal(|ui| {
                            ui.label("Curve JSON");
                            let response = ui.add(egui::TextEdit::singleline(&mut block.file_path).desired_width(190.0));
                            changed |= response.changed();
                            load_block_path |= response.lost_focus() && !block.file_path.is_empty();
                            if ui.small_button("Browse").clicked() { if let Some(path) = rfd::FileDialog::new().add_filter("Craft NURBS", &["json"]).pick_file() { block.file_path = path.to_string_lossy().into_owned(); changed = true; load_block_path = true; } }
                        });
                        if load_block_path {
                            match Self::load_polycurve_bundle(&block.file_path) {
                                Ok((curve, file)) => { block.curve = curve; block.file = Some(file); changed = true; },
                                Err(error) => self.status = format!("CurveFile import: {error}"),
                            }
                        }
                        ui.horizontal(|ui| {
                            if ui.button("Import / Reset").clicked() { match Self::load_polycurve_bundle(&block.file_path) { Ok((curve, file)) => { block.curve = curve; block.file = Some(file); changed = true; }, Err(error) => self.status = format!("CurveFile: {error}") } }
                            if ui.button("Export JSON").clicked() { match Self::save_polycurve_bundle(&block.file_path,&block.curve,block.file.as_ref(),block.stroke,block.stroke_width) { Ok(()) => self.status = format!("CurveFile saved: {}",block.file_path), Err(error) => self.status = format!("CurveFile: {error}") } }
                        });
                        if let Some(file) = block.file.as_mut() {

                            for binding in &mut file.debris { ui.horizontal(|ui| { ui.label(format!("{} blend",binding.name)); changed |= Self::number_field(ui,(node.id,"extra-debris",index,binding.id.0),&mut binding.blend); }); }
                        }
                        egui::CollapsingHeader::new("Vertices").id_salt((node.id,"extra-vertices",index)).show(ui, |ui| {
                            for (v, vertex) in block.curve.vertices.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(format!("{}",v+1));
                                    changed |= Self::number_field(ui,(node.id,"ev",index,v,"x"),&mut vertex.point[0]);
                                    changed |= Self::number_field(ui,(node.id,"ev",index,v,"y"),&mut vertex.point[1]);
                                    changed |= Self::number_field(ui,(node.id,"ew",index,v),&mut vertex.weight);
                                });
                            }
                        });
                    });
                }
                if let Some((index, action)) = modify {
                    let old_active = self.active_polycurve.get(&node.id).copied().unwrap_or(0);
                    match action {
                        "delete" => {
                            extra_curves.remove(index);
                            self.active_polycurve.insert(node.id, if old_active == index + 1 { 0 } else if old_active > index + 1 { old_active - 1 } else { old_active });
                            changed = true;
                        },
                        "up" if index == 0 => {
                            let next = &mut extra_curves[0];
                            std::mem::swap(curve, &mut next.curve);
                            std::mem::swap(fill, &mut next.fill); std::mem::swap(stroke, &mut next.stroke);
                            std::mem::swap(fill_enabled, &mut next.fill_enabled); std::mem::swap(stroke_enabled, &mut next.stroke_enabled);
                            std::mem::swap(stroke_width, &mut next.stroke_width); std::mem::swap(join, &mut next.join);
                            std::mem::swap(cap, &mut next.cap); std::mem::swap(primary_file_path, &mut next.file_path);
                            std::mem::swap(primary_file, &mut next.file); std::mem::swap(primary_blend, &mut next.blend); std::mem::swap(primary_enabled, &mut next.enabled);
                            self.active_polycurve.insert(node.id, match old_active { 0 => 1, 1 => 0, _ => old_active });
                            changed = true;
                        },
                        "up" => {
                            extra_curves.swap(index,index-1);
                            self.active_polycurve.insert(node.id, if old_active == index+1 { index } else if old_active == index { index+1 } else { old_active });
                            changed = true;
                        },
                        "down" if index+1 < extra_curves.len() => {
                            extra_curves.swap(index,index+1);
                            self.active_polycurve.insert(node.id, if old_active == index+1 { index+2 } else if old_active == index+2 { index+1 } else { old_active });
                            changed = true;
                        },
                        _ => {},
                    }
                }
                changed |= Self::generator_properties(ui, node.id, options, false);
            }
            NodeOp::CurveRegion { rgba, feather, options } => {

                ui.horizontal(|ui| { ui.label("Fill"); changed |= ui.color_edit_button_rgba_unmultiplied(rgba).changed(); });
                ui.label("Feather (inner → outer)");
                changed |= Self::spline_widget(ui, (node.id, "region-feather"), feather, 0.0, 1.0);
                changed |= Self::generator_properties(ui, node.id, options, true);
            }
            NodeOp::SdfMeta { inputs, weights, radius, threshold, detail, options } => {

                ui.horizontal(|ui| {
                    ui.label("Inputs");
                    let mut count = *inputs;
                    if Self::number_field(ui, (node.id, "sdf-inputs"), &mut count) {
                        let count = count.clamp(1, 64);
                        if count != *inputs { *inputs = count; weights.resize(count, 1.0); changed = true; }
                    }
                });

                ui.horizontal(|ui| { ui.label("Radius (px)"); if Self::number_field(ui, (node.id, "sdf-radius"), radius) { *radius = radius.clamp(0.01, 1e6); changed = true; } });
                ui.horizontal(|ui| { ui.label("Threshold"); if Self::number_field(ui, (node.id, "sdf-threshold"), threshold) { *threshold = threshold.clamp(0.01, 16.0); changed = true; } });
                ui.horizontal(|ui| { ui.label("Contour detail"); if Self::number_field(ui, (node.id, "sdf-detail"), detail) { *detail = (*detail).clamp(32, 256); changed = true; } });
                egui::CollapsingHeader::new("Component weights").id_salt((node.id, "sdf-weights")).default_open(true).show(ui, |ui| {
                    for (index, weight) in weights.iter_mut().enumerate() { ui.horizontal(|ui| { ui.label(format!("Curve {}", index+1)); if Self::number_field(ui, (node.id, "sdf-weight", index), weight) { *weight = weight.clamp(-16.0, 16.0); changed = true; } }); }
                });
                ui.horizontal(|ui| { ui.label("Output size"); if Self::number_field(ui, (node.id, "sdf-width"), &mut options.width) { options.width = options.width.clamp(1, 32768); changed = true; } if Self::number_field(ui, (node.id, "sdf-height"), &mut options.height) { options.height = options.height.clamp(1, 32768); changed = true; } });
            }
            NodeOp::Crop { x, y, width, height } => {
                ui.horizontal(|ui| {
                    ui.label("Origin");
                    changed |= Self::number_field(ui, (node.id, "crop-x"), x);
                    changed |= Self::number_field(ui, (node.id, "crop-y"), y);
                });
                ui.horizontal(|ui| {
                    ui.label("Size");
                    changed |= Self::number_field(ui, (node.id, "crop-width"), width);
                    changed |= Self::number_field(ui, (node.id, "crop-height"), height);
                });

            }
            NodeOp::Transform { basis, rotate_pivot, scale_pivot, targets } => {
                let size = node.inputs.first().copied().flatten().and_then(|source| self.pan_input_dimensions(source)).or_else(|| self.controller.lock().ok().map(|controller| [controller.settings().width, controller.settings().height])).unwrap_or([1920, 1080]);
                let width = size[0].max(1) as f32; let height = size[1].max(1) as f32;
                for (index, label) in ["Point 0", "Point X1", "Point Y2"].iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(*label);
                        let mut x = basis[index][0] * width; let mut y = basis[index][1] * height;
                        if Self::number_field(ui, (node.id, "transform", index, "x"), &mut x) { basis[index][0] = x / width; changed = true; }
                        if Self::number_field(ui, (node.id, "transform", index, "y"), &mut y) { basis[index][1] = y / height; changed = true; }
                    });
                }
                for (name, label, pivot) in [("rotate", "Rotate pivot", rotate_pivot), ("scale", "Scale pivot", scale_pivot)] {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        let mut x = pivot[0]*width; let mut y = pivot[1]*height;
                        if Self::number_field(ui, (node.id, "transform", name, "x"), &mut x) { pivot[0] = x / width; changed = true; }
                        if Self::number_field(ui, (node.id, "transform", name, "y"), &mut y) { pivot[1] = y / height; changed = true; }
                    });
                }
                changed |= self.spatial_targets_editor(ui, &graph, &node, targets);
            }
            NodeOp::Pan { zoom_origin, zoom, move_by, targets, .. } => {
                ui.horizontal(|ui| {
                    ui.label("Zoom Origin");
                    changed |= Self::number_field(ui, (node.id, "zoom-origin-x"), &mut zoom_origin[0]);
                    changed |= Self::number_field(ui, (node.id, "zoom-origin-y"), &mut zoom_origin[1]);
                });
                ui.horizontal(|ui| {
                    ui.label("Move");
                    changed |= Self::number_field(ui, (node.id, "move-x"), &mut move_by[0]);
                    changed |= Self::number_field(ui, (node.id, "move-y"), &mut move_by[1]);
                });
                ui.horizontal(|ui| {
                    ui.label("Zoom");
                    changed |= ui.add(egui::Slider::new(zoom, -10.0..=10.0)).changed();
                });
                changed |= self.spatial_targets_editor(ui, &graph, &node, targets);
            }
            NodeOp::Exposure { stops } => {
                ui.horizontal(|ui| { ui.label("Exposure"); changed |= ui.add(egui::Slider::new(stops, -10.0..=10.0)).changed(); });
            }
            NodeOp::Grade { black_point, white_point, lift, gain, multiply, offset, gamma, clamp_black, clamp_white, mix, mask_channel, mask_invert } => {
                for (label, rgb, low, high, positive) in [
                    ("Black Point", black_point, -1.0, 2.0, false),
                    ("White Point", white_point, -1.0, 4.0, false),
                    ("Lift", lift, -2.0, 2.0, false),
                    ("Gain", gain, -2.0, 4.0, false),
                    ("Multiply", multiply, -2.0, 4.0, false),
                    ("Offset", offset, -2.0, 2.0, false),
                    ("Gamma", gamma, 0.01, 4.0, true),
                ] {
                    changed |= Self::grade_rgb_row(ui, label, rgb, low, high, positive);
                }
                changed |= ui.checkbox(clamp_black, "Clamp Black").changed();
                changed |= ui.checkbox(clamp_white, "Clamp White").changed();
                changed |= ui.add(egui::Slider::new(mix, 0.0..=1.0).text("Mix")).changed();
                changed |= Self::mask_controls(ui, node.id, mask_channel, mask_invert, 2);
            }
            NodeOp::ColorCorrect { saturation, contrast, gamma, gain, offset, mix, pivot, temperature, tint,
                shadows, midtones, highlights, shadows_saturation, midtones_saturation, highlights_saturation,
                mask_channel, mask_invert } => {
                ui.label("Master");
                for (label, value, low, high, positive) in [
                    ("Saturation", saturation, 0.0, 2.0, false),
                    ("Contrast", contrast, 0.01, 4.0, true),
                    ("Pivot", pivot, 0.01, 1.0, true),
                    ("Temperature", temperature, -1.0, 1.0, false),
                    ("Tint", tint, -1.0, 1.0, false),
                    ("Gamma", gamma, 0.01, 4.0, true),
                    ("Gain", gain, -2.0, 4.0, false),
                    ("Offset", offset, -2.0, 2.0, false),
                ] {
                    changed |= Self::scalar_parameter_row(ui, node.id, label, value, low, high, positive);
                }
                ui.collapsing("Shadows / Midtones / Highlights", |ui| {
                    for (label, channels, sat) in [
                        ("Shadows", shadows, shadows_saturation),
                        ("Midtones", midtones, midtones_saturation),
                        ("Highlights", highlights, highlights_saturation),
                    ] {
                        ui.label(label);
                        changed |= Self::grade_rgb_row(ui, label, channels, 0.0, 2.0, false);
                        changed |= Self::scalar_parameter_row(ui, node.id, &format!("{label} saturation"), sat, 0.0, 2.0, false);
                    }
                });
                changed |= ui.add(egui::Slider::new(mix, 0.0..=1.0).text("Mix")).changed();
                changed |= Self::mask_controls(ui, node.id, mask_channel, mask_invert, 2);
            }
            NodeOp::ChannelShuffle { shuffle } => {

                ui.horizontal(|ui| {
                    ui.label("Shuffle");
                    let mut typed = shuffle.clone();
                    if ui.text_edit_singleline(&mut typed).changed() {
                        let normalized = typed.trim().to_ascii_uppercase();
                        if !normalized.is_empty() && normalized.len() <= 4 && normalized.bytes().all(|c| matches!(c, b'R' | b'G' | b'B' | b'A' | b'0' | b'1')) { *shuffle = normalized; changed = true; }
                    }
                });

            }
            NodeOp::AlphaMult { mode } => {
                changed |= Self::enum_dropdown(ui, (node.id, "alpha-mode"), mode, &[("Premultiply", composition_core::AlphaMultiplyMode::Premultiply), ("Unpremultiply", composition_core::AlphaMultiplyMode::Unpremultiply)]);

            }
            NodeOp::Flip { horizontal, vertical } => {
                changed |= ui.checkbox(horizontal, "Horizontal").changed();
                changed |= ui.checkbox(vertical, "Vertical").changed();
            }
            NodeOp::FourPoints { corners, corner_names } => {

                for (i, label) in ["Top left", "Top right", "Bottom right", "Bottom left"].into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        changed |= Self::number_field(ui, (node.id, "corner-x", i), &mut corners[i][0]);
                        changed |= Self::number_field(ui, (node.id, "corner-y", i), &mut corners[i][1]);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Point name");
                        changed |= ui.text_edit_singleline(&mut corner_names[i]).on_hover_text("Optional Point channel (pixel coordinates). Empty/missing = use the manual position.").changed();
                    });
                }

            }
            NodeOp::Symmetry { mode, center, center_name, axis, axis_name, sides, sway, source_left } => {

                changed |= Self::enum_dropdown(ui, (node.id, "symmetry-mode"), mode, &[("Mirror", composition_core::SymmetryMode::Mirror), ("Central", composition_core::SymmetryMode::Central)]);
                for (label, point, name) in [("Center", center, center_name), ("Axis point", axis, axis_name)] {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        changed |= Self::number_field(ui, (node.id, label, "x"), &mut point[0]);
                        changed |= Self::number_field(ui, (node.id, label, "y"), &mut point[1]);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Point name");
                        changed |= ui.text_edit_singleline(name).on_hover_text("Named Point channel in the incoming packet. Empty = use manual coordinates.").changed();
                    });
                }
                changed |= ui.checkbox(source_left, "Use sector on left of axis (otherwise right)").changed();
                if *mode == composition_core::SymmetryMode::Central {
                    changed |= ui.add(egui::Slider::new(sides, 2..=128).text("Sides")).changed();
                    if *sides % 2 == 0 { changed |= ui.checkbox(sway, "Sway — alternate reflected sectors").changed(); }
                }

            }
            NodeOp::Line { first, first_name, second, second_name, segments, width, rgba, operation, cap, opacity } => {

                for (label, point, name) in [("First", first, first_name), ("Second", second, second_name)] {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        changed |= Self::number_field(ui, (node.id, label, "x"), &mut point[0]);
                        changed |= Self::number_field(ui, (node.id, label, "y"), &mut point[1]);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Point name");
                        changed |= ui.text_edit_singleline(name).on_hover_text("Named Point channel in the incoming packet. Empty = use manual coordinates.").changed();
                    });
                }
                ui.horizontal(|ui| {
                    changed |= ui.checkbox(&mut segments[0], "Before").changed();
                    changed |= ui.checkbox(&mut segments[1], "Between").changed();
                    changed |= ui.checkbox(&mut segments[2], "After").changed();
                });
                changed |= Self::scalar_parameter_row(ui, node.id, "Width (px)", width, 0.01, 512.0, true);
                ui.horizontal(|ui| { ui.label("Color"); changed |= ui.color_edit_button_rgba_unmultiplied(rgba).changed(); });
                changed |= Self::enum_dropdown(ui, (node.id, "line-blend"), operation, &[("Over", MergeOperation::Over), ("On Top", MergeOperation::OnTop), ("Behind", MergeOperation::Behind), ("Plus", MergeOperation::Plus), ("Multiply", MergeOperation::Multiply), ("Screen", MergeOperation::Screen), ("Difference", MergeOperation::Difference)]);
                ui.horizontal(|ui| { ui.label("Cap"); changed |= Self::enum_dropdown(ui, (node.id, "line-cap"), cap, &[("Butt", composition_core::StrokeCap::Butt), ("Round", composition_core::StrokeCap::Round), ("Square", composition_core::StrokeCap::Square)]); });

                ui.collapsing("Width Opacity", |ui| {

                    changed |= Self::spline_widget(ui, (node.id, "line-width-opacity"), opacity, 0.0, 1.0);
                });

            }
            NodeOp::RasterMix { mix, mask_channel, mask_invert } => {

                changed |= Self::scalar_parameter_row(ui, node.id, "Mix", mix, 0.0, 1.0, false);

                changed |= Self::mask_controls(ui, node.id, mask_channel, mask_invert, 3);
            }
            NodeOp::ChannelMath { modes, mask_channel, mask_invert } => {

                for (index, label) in ["R", "G", "B", "A"].into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        changed |= Self::enum_dropdown(ui, (node.id, "channel-math", index), &mut modes[index], &[("A", ChannelMathMode::A), ("B", ChannelMathMode::B), ("A+B", ChannelMathMode::Add), ("A*B", ChannelMathMode::Multiply)]);
                    });
                }

                changed |= Self::mask_controls(ui, node.id, mask_channel, mask_invert, 3);
            }
            NodeOp::Merge { operation: mode, mix, format_source, swap } => {
                changed |= ui.add_enabled(*mode != MergeOperation::Transient, egui::Checkbox::new(swap, "Swap A/B")).changed();
                ui.horizontal(|ui| {
                    ui.label("Operation");
                    changed |= Self::enum_dropdown(ui, (node.id, "merge-op"), mode, &[("Over", MergeOperation::Over), ("On Top", MergeOperation::OnTop), ("Transient", MergeOperation::Transient), ("Behind", MergeOperation::Behind), ("Plus", MergeOperation::Plus), ("Multiply", MergeOperation::Multiply), ("Screen", MergeOperation::Screen), ("Difference", MergeOperation::Difference)]);
                });
                ui.add_enabled_ui(*mode != MergeOperation::Transient, |ui| { ui.horizontal(|ui| {
                    ui.label("Output Format From");
                    let choices = if *mode == MergeOperation::OnTop {
                        [("A (Matte/Base)", MergeFormatSource::A), ("B (Overlay)", MergeFormatSource::B)]
                    } else {
                        [("A (Foreground)", MergeFormatSource::A), ("B (Background)", MergeFormatSource::B)]
                    };
                    changed |= Self::enum_dropdown(ui, (node.id, "merge-format"), format_source, &choices);
                }); });
                ui.add_enabled_ui(*mode != MergeOperation::Transient, |ui| { ui.horizontal(|ui| { ui.label("Mix"); changed |= ui.add(egui::Slider::new(mix, 0.0..=1.0)).changed(); }); });
            }
            NodeOp::Viewer | NodeOp::Output => {
                if matches!(&node.op, NodeOp::Viewer) {
                    self.bind_node_timeline(node.id);
                }
                if ui.button("Show in Viewer").clicked() { self.viewer_node = Some(node.id); self.dirty = true; }
            }
            NodeOp::ImageInput => {}
            NodeOp::DataFilter { excluded } => {

                // The AniCraft FX host may publish new named points while the
                // timeline frame stays unchanged. Invalidate the channel list
                // on a new host snapshot as well as on graph edits.
                let host_revision = self.effect_session.as_ref().map_or(0, |session| session.host_context_revision());
                let graph_revision = self.controller.lock().expect("controller lock").graph_render_revision();
                let key = egui::Id::new(("data-filter-preview", node.id, self.timeline_channel.frame(), graph_revision, host_revision));
                let mut cached = ui.ctx().data(|data| data.get_temp::<Result<Vec<(String, String)>, String>>(key));
                let refresh = ui.small_button("Refresh input channels").clicked();
                if let Some(missing) = self.effect_session.as_ref()
                    .and_then(|session| session.resolved_geometry_preview(graph.context_fields(), self.timeline_channel.frame()))
                    .and_then(|context| context.get("geometry:missing").cloned()) {
                    ui.colored_label(Color32::LIGHT_RED, format!("AniCraft geometry not found: {missing}"));
                }
                if (refresh || cached.is_none()) && node.inputs[0].is_some() {
                    let source = node.inputs[0].expect("connected data filter");
                    let settings = self.controller.lock().expect("controller lock").settings().clone();
                    let mut inspected = graph.clone();
                    let external: std::sync::Arc<dyn composition_node_api::ExternalSource> = if let Some(session) = &self.effect_session {
                        if let Ok(context) = session.context_node(inspected.context_fields(), self.timeline_channel.frame(), self.timeline_channel.time()) {
                            inspected.set_context_override(context);
                        }
                        if let Some(reader) = inspected.nodes().iter().find(|candidate| candidate.name == composecraft_runtime::INPUT_NAME).map(|candidate| candidate.id) {
                            let raster = session.float_raster().map(|(width, height, _, pixels)| (*width, *height, pixels.clone()));
                            std::sync::Arc::new(transient_diagnostics::HostFileSource::new(std::sync::Arc::new(inspected.clone()), reader, raster))
                        } else { transient_diagnostics::file_source(std::sync::Arc::new(inspected.clone())) }
                    } else { transient_diagnostics::file_source(std::sync::Arc::new(inspected.clone())) };
                    let result = transient_diagnostics::inspect_channels(inspected, settings, (source, node.input_outputs.first().copied().unwrap_or(0)), self.timeline_channel.frame(), external);
                    ui.ctx().data_mut(|data| data.insert_temp(key, result.clone()));
                    cached = Some(result);
                }
                match cached {
                    Some(Ok(channels)) => {
                        for (name, kind) in channels {
                            let mut enabled = !excluded.contains(&name);
                            if ui.checkbox(&mut enabled, format!("{name}  [{kind}]")).changed() {
                                if enabled { excluded.retain(|entry| entry != &name); }
                                else if !excluded.contains(&name) { excluded.push(name); }
                                changed = true;
                            }
                        }
                    }
                    Some(Err(error)) => { ui.weak(format!("Input inspection unavailable: {error}")); }
                    None => {}
                }

            }
            NodeOp::DataMerge { inputs } => {

                ui.horizontal(|ui| {
                    ui.label("Input count");
                    if Self::number_field(ui, (node.id, "data-merge-count"), inputs) { *inputs = (*inputs).clamp(2, 32); changed = true; }
                });

            }
            NodeOp::Point { points } => {

                let mut remove = None;
                for (index, point) in points.iter_mut().enumerate() {
                    egui::CollapsingHeader::new(format!("{} ({})", point.name, index + 1)).id_salt((node.id, "point", index)).default_open(true).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Name"); changed |= ui.text_edit_singleline(&mut point.name).changed();
                            if ui.small_button("×").clicked() { remove = Some(index); }
                        });
                        ui.horizontal(|ui| {
                            ui.label("X"); changed |= Self::number_field(ui, (node.id, "point-x", index), &mut point.position[0]);
                            ui.label("Y"); changed |= Self::number_field(ui, (node.id, "point-y", index), &mut point.position[1]);
                        });
                        ui.horizontal(|ui| { ui.label("RGBA"); changed |= ui.color_edit_button_rgba_unmultiplied(&mut point.rgba).changed(); });
                    });
                }
                if let Some(index) = remove { points.remove(index); changed = true; }
                if ui.button("+ Point").clicked() {
                    let name = (1..).map(|index| format!("point{index}")).find(|name| !points.iter().any(|point| &point.name == name)).unwrap_or_else(|| "point_new".into());
                    points.push(composition_core::NamedPoint { name, position: [0.0, 0.0], rgba: [1.0; 4] });
                    changed = true;
                }
            }
            NodeOp::ParticleEmit { source, source_name, system_name, rate, seed, speed, direction, spread, lifetime, size, acceleration, color, transform, region, density } => {

                ui.horizontal(|ui| { ui.label("New system name"); changed |= ui.text_edit_singleline(system_name).changed(); });

                changed |= Self::enum_dropdown(ui, (node.id, "particle-source"), source, &[("Point", ParticleEmitterSource::Point), ("Curve normal", ParticleEmitterSource::Curve), ("Raster region", ParticleEmitterSource::Raster)]);
                if *source != ParticleEmitterSource::Raster {
                    ui.horizontal(|ui| { ui.label("Source name"); changed |= ui.text_edit_singleline(source_name).changed(); });

                } else {
                    changed |= Self::enum_dropdown(ui, (node.id, "particle-density"), density, &[("Alpha", ParticleDensity::Alpha), ("Luminance", ParticleDensity::Luminance)]);
                    ui.horizontal(|ui| {
                        ui.label("Region X/Y");
                        changed |= Self::number_field(ui, (node.id, "particle-rx"), &mut region[0]);
                        changed |= Self::number_field(ui, (node.id, "particle-ry"), &mut region[1]);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Region W/H");
                        changed |= Self::number_field(ui, (node.id, "particle-rw"), &mut region[2]);
                        changed |= Self::number_field(ui, (node.id, "particle-rh"), &mut region[3]);
                        region[2] = region[2].clamp(1, 256);
                        region[3] = region[3].clamp(1, 256);
                    });
                }
                ui.horizontal(|ui| {
                    ui.label("Particles / frame");
                    if Self::number_field(ui, (node.id, "particle-rate"), rate) { *rate = (*rate).min(100_000); changed = true; }
                    ui.label("Seed");
                    changed |= Self::number_field(ui, (node.id, "particle-seed"), seed);
                });
                changed |= Self::scalar_parameter_row(ui, node.id, "Speed (px/frame)", speed, -10000.0, 10000.0, false);
                changed |= Self::angle_parameter_row(ui, node.id, "Direction (deg)", direction, -360.0, 360.0);
                changed |= Self::angle_parameter_row(ui, node.id, "Spread (deg)", spread, 0.0, 360.0);
                changed |= Self::scalar_parameter_row(ui, node.id, "Lifetime (frames)", lifetime, 0.001, 100000.0, false);
                changed |= Self::scalar_parameter_row(ui, node.id, "Size (px)", size, 0.0, 10000.0, false);
                ui.horizontal(|ui| {
                    ui.label("Acceleration X/Y");
                    changed |= Self::number_field(ui, (node.id, "particle-ax"), &mut acceleration[0]);
                    changed |= Self::number_field(ui, (node.id, "particle-ay"), &mut acceleration[1]);
                });
                ui.horizontal(|ui| { ui.label("Particle color"); changed |= ui.color_edit_button_rgba_unmultiplied(color).changed(); });
                ui.collapsing("Particle system matrix (3×3)", |ui| {
                    for row in 0..3 {
                        ui.horizontal(|ui| {
                            for column in 0..3 { changed |= Self::number_field(ui, (node.id, "particle-matrix", row, column), &mut transform[row][column]); }
                        });
                    }
                });

            }
            NodeOp::ParticleSimulate { time_step, substeps, acceleration } => {

                changed |= Self::scalar_parameter_row(ui, node.id, "Time step (frames)", time_step, 0.0, 1000.0, false);
                ui.horizontal(|ui| {
                    ui.label("Substeps");
                    if Self::number_field(ui, (node.id, "particle-substeps"), substeps) { *substeps = (*substeps).clamp(1, 128); changed = true; }
                });
                ui.horizontal(|ui| {
                    ui.label("Force X/Y");
                    changed |= Self::number_field(ui, (node.id, "particle-force-x"), &mut acceleration[0]);
                    changed |= Self::number_field(ui, (node.id, "particle-force-y"), &mut acceleration[1]);
                });

            }
            NodeOp::ParticleModify { activate, attribute, channel, scale, operation } => {
                changed |= ui.checkbox(activate, "Activate").changed();
                ui.horizontal(|ui| {
                    ui.label("Attribute");
                    changed |= Self::enum_dropdown(ui, (node.id, "particle-modify-attribute"), attribute, &[("Position", ParticleAttribute::Position), ("Velocity", ParticleAttribute::Velocity), ("Acceleration", ParticleAttribute::Acceleration), ("Color", ParticleAttribute::Color), ("Mass", ParticleAttribute::Mass), ("Size", ParticleAttribute::Size), ("Lifetime", ParticleAttribute::Lifetime)]);
                });
                ui.horizontal(|ui| {
                    ui.label("Sample channel");
                    changed |= Self::enum_dropdown(ui, (node.id, "particle-modify-channel"), channel, &[("RGBA", ParticleSampleChannel::Rgba), ("Red", ParticleSampleChannel::Red), ("Green", ParticleSampleChannel::Green), ("Blue", ParticleSampleChannel::Blue), ("Alpha", ParticleSampleChannel::Alpha), ("Luminance", ParticleSampleChannel::Luminance)]);
                });
                changed |= Self::scalar_parameter_row(ui, node.id, "Scale", scale, -1000000.0, 1000000.0, false);
                ui.horizontal(|ui| {
                    ui.label("Operation");
                    changed |= Self::enum_dropdown(ui, (node.id, "particle-modify-operation"), operation, &[("Add", ParticleModifyOperation::Add), ("Subtract", ParticleModifyOperation::Subtract), ("Multiply", ParticleModifyOperation::Multiply), ("Divide", ParticleModifyOperation::Divide), ("Replace", ParticleModifyOperation::Replace)]);
                });
            }
            NodeOp::ParticleRender { mode, size_scale, velocity_scale, circle_falloff, streak_falloff, streak_center, operation, apply_to_input, fallback_width, fallback_height, .. } => {

                changed |= ui.checkbox(apply_to_input, "Apply to input").changed();
                ui.horizontal(|ui| {
                    ui.label("Fallback size");
                    if Self::number_field(ui, (node.id, "particle-fallback-width"), fallback_width) { *fallback_width = (*fallback_width).clamp(1, 32768); changed = true; }
                    if Self::number_field(ui, (node.id, "particle-fallback-height"), fallback_height) { *fallback_height = (*fallback_height).clamp(1, 32768); changed = true; }
                });
                changed |= Self::enum_dropdown(ui, (node.id, "particle-render-mode"), mode, &[("Points", ParticleRenderMode::Points), ("Circles", ParticleRenderMode::Circles), ("Velocity strokes", ParticleRenderMode::Streaks)]);
                ui.horizontal(|ui| {
                    ui.label("Blend with raster");
                    changed |= Self::enum_dropdown(ui, (node.id, "particle-blend"), operation, &[("Over", MergeOperation::Over), ("On Top", MergeOperation::OnTop), ("Behind", MergeOperation::Behind), ("Plus", MergeOperation::Plus), ("Multiply", MergeOperation::Multiply), ("Screen", MergeOperation::Screen), ("Difference", MergeOperation::Difference)]);
                });
                changed |= Self::scalar_parameter_row(ui, node.id, "Size scale", size_scale, 0.0, 1000.0, false);
                changed |= Self::scalar_parameter_row(ui, node.id, "Velocity stroke scale", velocity_scale, 0.0, 1000.0, false);
                if *mode == ParticleRenderMode::Circles {
                    changed |= Self::scalar_parameter_row(ui, node.id, "Circle falloff", circle_falloff, 0.0, 1.0, false);

                }
                if *mode == ParticleRenderMode::Streaks {
                    if *streak_falloff > 1.0 { *streak_falloff = 1.0; changed = true; }
                    changed |= Self::scalar_parameter_row(ui, node.id, "Stroke center position", streak_center, 0.0, 1.0, false);
                    changed |= Self::scalar_parameter_row(ui, node.id, "Stroke falloff", streak_falloff, 0.0, 1.0, false);

                }

            }
            NodeOp::Push { max_frames, fallback_frame } => {

                ui.horizontal(|ui| {
                    ui.label("Max frames");
                    if Self::number_field(ui, (node.id, "push-frames"), max_frames) { *max_frames = (*max_frames).clamp(1, 512); changed = true; }
                });
                let mut enabled = fallback_frame.is_some();
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut enabled, "Force fallback on frame").changed() {
                        *fallback_frame = if enabled { Some(self.timeline_channel.frame()) } else { None };
                        changed = true;
                    }
                    if let Some(frame) = fallback_frame {
                        changed |= Self::number_field(ui, (node.id, "push-fallback-frame"), frame);
                    }
                });

            }
            NodeOp::Pull { source, offset } => {

                let names: Vec<_> = self.snapshot().nodes().iter().filter(|candidate| matches!(candidate.op, NodeOp::Push { .. })).map(|candidate| candidate.name.clone()).collect();
                ui.horizontal(|ui| {
                    ui.label("Push name");
                    changed |= ui.text_edit_singleline(source).changed();
                });
                egui::ComboBox::from_id_salt((node.id, "pull-push-choice")).selected_text(if source.is_empty() { "Choose Push...".to_owned() } else { source.clone() }).show_ui(ui, |ui| {
                    for name in &names { changed |= ui.selectable_value(source, name.clone(), name.as_str()).changed(); }
                });
                ui.horizontal(|ui| {
                    ui.label("Frames back");
                    if Self::number_field(ui, (node.id, "pull-offset"), offset) { *offset = (*offset).min(1_000_000); changed = true; }
                });

            }
            NodeOp::CurveSelect { excluded } => {

                let names = self.incoming_native_curve_names(node.inputs.first().copied().flatten());
                changed |= Self::curve_selection_editor(ui, node.id, &names, excluded);

            }
            NodeOp::ExternalSource { excluded } => {

                let names = self.available_native_curve_names();
                changed |= Self::curve_selection_editor(ui, node.id, &names, excluded);

            }
            NodeOp::Placeholder { .. } => {
                ui.colored_label(Color32::from_rgb(210, 115, 115), "Reference target is missing. Output is opaque black.");

            }
            NodeOp::Ofx { plugin_identifier, plugin_path, input_names, parameter_layout, parameters, controls_description, .. } => {

                let description_id = ui.make_persistent_id(("ofx-controls-description", node.id));
                let mut draft = ui.ctx().data_mut(|data| data.get_temp::<String>(description_id)).unwrap_or_else(|| controls_description.clone());
                if ui.button("Load Controls").clicked() {
                    if let Some(description) = self.command("ofx.describe", json!({"identifier": plugin_identifier, "path": plugin_path})) {
                        if let Some(definitions) = description.get("parameters").and_then(Value::as_array) {
                            let current_layout: Vec<composition_core::OfxParameterLayout> = definitions.iter().filter_map(|definition| Some(composition_core::OfxParameterLayout {
                                name: definition.get("name")?.as_str()?.to_owned(),
                                parameter_type: definition.get("parameter_type")?.as_str()?.to_owned(),
                                choice_options: definition.get("choice_options").and_then(Value::as_array).map(|values| values.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default(),
                                choice_order: definition.get("choice_order").and_then(Value::as_array).map(|values| values.iter().filter_map(Value::as_i64).map(|value| value as i32).collect()).unwrap_or_default(),
                                parent: definition.get("parent").and_then(Value::as_str).unwrap_or("").to_owned(),
                                page_children: definition.get("page_children").and_then(Value::as_array).map(|values| values.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default(),
                            })).collect();
                            if *parameter_layout != current_layout { *parameter_layout = current_layout; changed = true; }
                            if let Some(names) = description.get("inputs").and_then(Value::as_array) {
                                let current_names: Vec<String> = names.iter().filter_map(|name| name.as_str().map(str::to_owned)).collect();
                                if *input_names != current_names { *input_names = current_names; changed = true; }
                            }
                            if let Ok(Value::Object(mut layout)) = serde_json::from_str::<Value>(if draft.trim().is_empty() { "{}" } else { &draft }) {
                                for definition in definitions {
                                    let Some(name) = definition.get("name").and_then(Value::as_str) else { continue; };
                                    let kind = definition.get("parameter_type").and_then(Value::as_str).unwrap_or("");
                                    if matches!(kind, "OfxParamTypePage" | "OfxParamTypeGroup") { if parameters.remove(name).is_some() { changed = true; } layout.remove(name); continue; }
                                    let value = definition.get("default_value").cloned().unwrap_or(Value::Null);
                                    let control_hint = Self::ofx_control_hint(kind, &value).to_owned();
                                    if !value.is_null() && !parameters.contains_key(name) { parameters.insert(name.to_owned(), value); changed = true; }
                                    layout.entry(name.to_owned()).or_insert_with(|| Value::String(control_hint));
                                }
                                draft = serde_json::to_string_pretty(&Value::Object(layout)).unwrap_or(draft);
                                if *controls_description != draft { *controls_description = draft.clone(); changed = true; }
                            }
                        }
                    }
                }
                ui.label("Onscreen controls (JSON)");
                let edit = ui.add(egui::TextEdit::multiline(&mut draft).id_salt(description_id).desired_width(ui.available_width()).desired_rows(6));
                let validation = parse_ofx_controls(&draft, parameters);
                if let Err(message) = &validation { ui.colored_label(Color32::from_rgb(240, 130, 110), message.as_str()); }
                let apply = ui.button("Apply controls description").on_hover_text("Also saves when this editor loses focus").clicked();
                if apply || edit.changed() || edit.lost_focus() {
                    if *controls_description != draft { *controls_description = draft.clone(); changed = true; }
                    ui.ctx().data_mut(|data| data.remove::<String>(description_id));
                } else {
                    ui.ctx().data_mut(|data| data.insert_temp(description_id, draft));
                }
                let described = parse_ofx_controls(controls_description, parameters).unwrap_or_default();
                let hidden_parameters = composition_core::ofx_hidden_parameters(controls_description);
                for page in ofx_layout::pages(parameter_layout, parameters) {
                    if page.name.is_empty() {
                        changed |= Self::ofx_group_rows(ui, node.id, &page, parameters, &hidden_parameters, &described, parameter_layout);
                    } else {
                        egui::CollapsingHeader::new(&page.name).id_salt((node.id, "ofx-page", &page.name)).default_open(true).show(ui, |ui| {
                            changed |= Self::ofx_group_rows(ui, node.id, &page, parameters, &hidden_parameters, &described, parameter_layout);
                        });
                    }
                }
            }
            NodeOp::Container { inputs, outputs, .. } => {
                let mut next_inputs = *inputs;
                let mut next_outputs = *outputs;
                ui.horizontal(|ui| { ui.label("Inputs"); ui.add(egui::DragValue::new(&mut next_inputs).range(0..=64)); });
                ui.horizontal(|ui| { ui.label("Outputs"); ui.add(egui::DragValue::new(&mut next_outputs).range(1..=64)); });
                if next_inputs != *inputs || next_outputs != *outputs { resize_container = Some((next_inputs, next_outputs)); }

                if ui.button("Open Container").clicked() { self.enter_container(node.id); }
            }
            NodeOp::ContainerInput { .. } => {}
            NodeOp::ContainerOutput { .. } => {}
            NodeOp::Invert | NodeOp::Over => {}
        }
        if let Some((inputs, outputs)) = resize_container {
            self.command("graph.container.resize", json!({"id":node.id,"inputs":inputs,"outputs":outputs}));
        }
        if changed { self.command("graph.set_op", json!({"id":node.id,"op":operation})); }
        let frame = self.timeline_channel.frame();
        let context_frame = frame;
        let time = self.timeline_channel.time();
        let frame = self.render_frame_for_timeline(frame);
        let root_fields = self.controller.lock().expect("controller lock").graph().context_fields().clone();
        let context = composition_core::ContextNode::new(context_frame, time, root_fields).ok();
        let clipboard_id = egui::Id::unique("parameter-clipboard");
        let clipboard = ui.ctx().data_mut(|data| data.get_temp::<(String, Value, String)>(clipboard_id));
        let scope = self.container_scope_key();
        egui::CollapsingHeader::new("Bindings").id_salt((node.id,"bindings")).default_open(false).show(ui, |ui| {
            let mut parameters = node.parameter_values_at(frame);
            if let NodeOp::AnimCurve { splines, .. } = &node.op { for spline in splines { parameters.insert(spline.name.clone(), json!(0.0)); } }
            let mut groups: std::collections::BTreeMap<usize, Vec<(String, Value)>> = std::collections::BTreeMap::new();
            for (name, value) in parameters {
                if !composition_core::bindable(&value) { continue; }
                if matches!(&node.op, NodeOp::PolyCurve { .. }) && matches!(name.as_str(), "fill" | "stroke" | "stroke_width" | "primary_enabled") { continue; }
                let group = match &node.op {
                    NodeOp::Ramp { .. } => name.rsplit_once('_').filter(|(prefix, _)| *prefix == "point" || *prefix == "rgba").and_then(|(_, n)| n.parse::<usize>().ok()).unwrap_or(0),
                    NodeOp::PolyCurve { .. } => {
                        let parts: Vec<_> = name.split('_').collect();
                        match parts.as_slice() {
                            ["stroke", "width", n] => n.parse::<usize>().unwrap_or(0),
                            ["fill", n] | ["stroke", n] | ["enabled", n] => n.parse::<usize>().unwrap_or(0),
                            ["point", n, _] | ["rgba", n, _] | ["weight", n, _] => n.parse::<usize>().unwrap_or(0),
                            _ => 0,
                        }
                    },
                    _ => 0,
                };
                groups.entry(group).or_default().push((name, value));
            }
            let mut draw_binding = |ui: &mut egui::Ui, name: String, value: Value| {
                let output = matches!(&node.op, NodeOp::AnimCurve { splines, .. } if splines.iter().any(|s| s.name == name));
                let evaluated = context.as_ref().and_then(|ctx| graph.resolved_parameter(node.id, &name, frame, ctx)).unwrap_or_else(||value.clone());
                let mut binding = node.bindings.get(&name).cloned().unwrap_or_default();
                let row = ui.horizontal(|ui| {
                    ui.label(&name);
                    if output { ui.label(evaluated.to_string()); } else {
                        if ui.text_edit_singleline(&mut binding).changed() {
                            self.command("graph.binding.set", json!({"id":node.id,"name":name,"binding":binding}));
                        }
                    }
                }).response;
                row.interact(Sense::click()).context_menu(|ui| {
                    if ui.button("Copy parameter").clicked() {
                        ui.ctx().data_mut(|data| data.insert_temp(clipboard_id,(format!("{}.{}",node.name,name), evaluated.clone(),scope.clone())));
                        ui.close();
                    }
                    let pasted = clipboard.as_ref().and_then(|(_,v,_)|composition_core::coerce_parameter(v,&value));
                    if ui.add_enabled(!output && pasted.is_some(), egui::Button::new("Paste value")).clicked() {
                        if let Some(value) = pasted { self.command("node.parameter.set",json!({"id":node.id,"name":name,"value":value,"frame":frame,"clear_binding":true})); }
                        ui.close();
                    }
                    let provider = clipboard.as_ref().filter(|(path,_,source_scope)| path.starts_with('$') || source_scope == &scope);
                    if ui.add_enabled(!output && provider.is_some(),egui::Button::new("Paste binding")).clicked() {
                        if let Some((path,_,_)) = provider { self.command("graph.binding.set",json!({"id":node.id,"name":name,"binding":path})); }
                        ui.close();
                    }
                    if ui.add_enabled(!output && !binding.is_empty(),egui::Button::new("Remove binding")).clicked() {
                        self.command("graph.binding.set",json!({"id":node.id,"name":name,"binding":""})); ui.close();
                    }
                });
            };
            for (index, entries) in groups {
                if index == 0 {
                    for (name, value) in entries { draw_binding(ui, name, value); }
                } else {
                    let title = match &node.op { NodeOp::Ramp { .. } => format!("Point {index} bindings"), NodeOp::PolyCurve { .. } => format!("Curve {index} bindings"), _ => format!("Bindings {index}") };
                    egui::CollapsingHeader::new(title).id_salt((node.id, "binding-group", index)).default_open(true).show(ui, |ui| {
                        for (name, value) in entries { draw_binding(ui, name, value); }
                    });
                }
            }

        });
        if !node.inputs.is_empty() {
            ui.separator();
            ui.heading("Connections");
            for (index, source) in node.inputs.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("{}: {}", node.op.input_name(index), source.map(|id| format!("#{id}")).unwrap_or_else(|| "None".into())));
                    if source.is_some() && ui.small_button("×").clicked() { self.command("graph.disconnect", json!({"to":node.id,"input":index})); }
                });
            }
        }
    }

    fn paint_onscreen_gizmo(painter: &egui::Painter, point: Pos2, color: Color32, gizmo: OnscreenGizmo) {
        match gizmo.shape {
            OnscreenGizmoShape::Crosshair => {
                painter.circle_stroke(point, 7.0, Stroke::new(2.0, color));
                painter.line_segment([point - Vec2::new(12.0, 0.0), point + Vec2::new(12.0, 0.0)], Stroke::new(1.0, color));
                painter.line_segment([point - Vec2::new(0.0, 12.0), point + Vec2::new(0.0, 12.0)], Stroke::new(1.0, color));
            }
            OnscreenGizmoShape::Circle => {
                painter.circle_stroke(point, 11.0, Stroke::new(1.5, color));
            }
            OnscreenGizmoShape::Rectangle => {
                painter.rect_stroke(Rect::from_center_size(point, Vec2::splat(20.0)), egui::CornerRadius::ZERO, Stroke::new(1.5, color), egui::StrokeKind::Outside);
            }
        }
    }

    fn spatial_control_id(node_id: NodeId, parameter: &str) -> egui::Id {
        egui::Id::unique(("onscreen-point", node_id, parameter))
    }

    fn spatial_control_screen_point(destination: Rect, scale: f32, coordinates: [f32; 2], normalized: bool) -> Pos2 {
        if normalized {
            Pos2::new(destination.left() + coordinates[0] * destination.width(), destination.top() + coordinates[1] * destination.height())
        } else {
            Pos2::new(destination.left() + coordinates[0] * scale, destination.top() + coordinates[1] * scale)
        }
    }

    fn spatial_control_image_point(destination: Rect, scale: f32, pointer: Pos2, normalized: bool) -> Vec2 {
        if normalized {
            Vec2::new((pointer.x - destination.left()) / destination.width().max(1.0), (pointer.y - destination.top()) / destination.height().max(1.0))
        } else {
            (pointer - destination.min) / scale.max(1e-8)
        }
    }

    fn onscreen_control_drag_position(position: [f32; 2], delta: Vec2, viewport: Rect) -> [f32; 2] {
        [(position[0] + delta.x / viewport.width().max(1.0)).clamp(0.0, 1.0), (position[1] + delta.y / viewport.height().max(1.0)).clamp(0.0, 1.0)]
    }

    fn crop_bounds(op: &NodeOp, dimensions: [u32; 2]) -> Option<[u32; 4]> {
        let NodeOp::Crop { x, y, width, height } = op else { return None; };
        let x0 = (*x).min(dimensions[0]);
        let y0 = (*y).min(dimensions[1]);
        let x1 = if *width == 0 { dimensions[0] } else { x.saturating_add(*width).min(dimensions[0]) };
        let y1 = if *height == 0 { dimensions[1] } else { y.saturating_add(*height).min(dimensions[1]) };
        Some([x0, y0, x1.max(x0), y1.max(y0)])
    }

    fn remote_result_bounds(graph: &Graph, dimensions: [u32; 2]) -> Option<[u32; 4]> {
        if dimensions.contains(&0) { return None; }
        let output = graph.nodes().iter().find(|node| node.name == composecraft_runtime::OUTPUT_NAME && matches!(node.op, NodeOp::Write { .. } | NodeOp::Output))?;
        let mut source = output.inputs.first().copied().flatten();
        let mut visited = HashSet::new();
        let mut bounds = [0, 0, dimensions[0], dimensions[1]];
        while let Some(id) = source {
            if !visited.insert(id) { return None; }
            let node = graph.node(id)?;
            if !node.disabled {
                if matches!(&node.op, NodeOp::Crop { .. }) {
                    let [left, top, right, bottom] = Self::crop_bounds(&node.op, dimensions)?;
                    bounds = [bounds[0].max(left), bounds[1].max(top), bounds[2].min(right), bounds[3].min(bottom)];
                    if bounds[0] >= bounds[2] || bounds[1] >= bounds[3] { return None; }
                }
            }
            let index = match &node.op {
                NodeOp::Merge { operation: MergeOperation::Transient, .. } if !node.disabled => 0,
                NodeOp::Merge { format_source, swap, .. } if !node.disabled => format_source.input_index() ^ (*swap as usize),
                NodeOp::ChannelMath { .. } | NodeOp::RasterMix { .. } if !node.disabled => 0,
                NodeOp::Over if !node.disabled => 1,
                NodeOp::Fit { .. } | NodeOp::Container { .. } | NodeOp::ContainerInput { .. } if !node.disabled => break,
                _ => 0,
            };
            source = node.inputs.get(index).copied().flatten();
        }
        Some(bounds)
    }

    fn viewer_source_destination(destination: Rect, crop_area: Option<[u32; 4]>, scale: f32) -> Rect {
        let origin = crop_area.map(|area| Vec2::new(area[0] as f32, area[1] as f32)).unwrap_or(Vec2::ZERO);
        destination.translate(-origin * scale)
    }

    fn viewer_space_action(held: bool, space_pressed: bool, space_down: bool, eligible: bool) -> ViewerSpaceAction {
        if held {
            if space_down { ViewerSpaceAction::None } else { ViewerSpaceAction::Stop }
        } else if eligible && space_pressed && space_down {
            ViewerSpaceAction::Start
        } else {
            ViewerSpaceAction::None
        }
    }

    fn viewer_shortcut_target(graph: &Graph, index: usize) -> Option<NodeId> {
        graph.nodes().iter().filter(|node| matches!(node.op, NodeOp::Viewer)).nth(index).map(|node| node.id)
    }

    fn paint_dashed_raster_boundary(painter: &egui::Painter, boundary: Rect, line_width: f32) {
        let clip = painter.clip_rect();
        let vertices = [boundary.left_top(), boundary.right_top(), boundary.right_bottom(), boundary.left_bottom()];
        for index in 0..4 {
            let start = vertices[index];
            let vector = vertices[(index + 1) % 4] - start;
            let length = vector.length();
            if length < 0.5 { continue; }
            let direction = vector / length;
            let visible = if vector.x.abs() > vector.y.abs() {
                if start.y < clip.top() || start.y > clip.bottom() { continue; }
                if vector.x > 0.0 { (clip.left() - start.x, clip.right() - start.x) }
                else { (start.x - clip.right(), start.x - clip.left()) }
            } else {
                if start.x < clip.left() || start.x > clip.right() { continue; }
                if vector.y > 0.0 { (clip.top() - start.y, clip.bottom() - start.y) }
                else { (start.y - clip.bottom(), start.y - clip.top()) }
            };
            let from = visible.0.max(0.0);
            let to = visible.1.min(length);
            if from >= to { continue; }
            let mut segment = (from / 5.0).floor() as usize;
            while (segment as f32) * 5.0 < to {
                let begin = (segment as f32 * 5.0).max(from);
                let end = ((segment + 1) as f32 * 5.0).min(to);
                let color = if segment % 2 == 0 { Color32::WHITE } else { Color32::BLACK };
                painter.line_segment([start + direction * begin, start + direction * end], Stroke::new(line_width, color));
                segment += 1;
            }
        }
    }

    fn crop_from_corners(pointer: [u32; 2], opposite: [u32; 2]) -> NodeOp {
        let left = pointer[0].min(opposite[0]);
        let top = pointer[1].min(opposite[1]);
        let right = pointer[0].max(opposite[0]);
        let bottom = pointer[1].max(opposite[1]);
        NodeOp::Crop { x: left, y: top, width: right.saturating_sub(left).max(1), height: bottom.saturating_sub(top).max(1) }
    }

    fn onscreen_parameter_value(op: &NodeOp, parameter: &str) -> Option<Value> {
        if let NodeOp::Ofx { parameters, .. } = op { return parameters.get(parameter).cloned(); }
        if let NodeOp::Transform { basis, .. } = op {
            if let Some(index) = parameter.strip_prefix("point_").and_then(|value| value.parse::<usize>().ok()) { return basis.get(index).map(|point| json!(point)); }
        }
        if let NodeOp::FourPoints { corners, .. } = op {
            if let Some(index) = parameter.strip_prefix("corner_").and_then(|value| value.parse::<usize>().ok()) {
                return corners.get(index).map(|point| json!(point));
            }
        }
        serde_json::to_value(op).ok()?.get(parameter).cloned()
    }

    fn apply_onscreen_change(&mut self, node_id: NodeId, parameter: &str, value: Value, dragged: bool) {
        let Some(node) = self.snapshot().node(node_id).cloned() else { return; };
        let current = {
            let frame = self.timeline_channel.frame();
            self.controller.lock().ok().and_then(|controller| controller.preview_graph(frame).ok()).and_then(|graph| {
                let graph = if self.container_path.is_empty() { graph } else { graph.scoped(&self.container_path).ok()? };
                let context = composition_core::ContextNode::new(frame, self.timeline_channel.time(), graph.context_fields().clone()).ok()?;
                graph.resolved_operation(node_id, frame, &context).ok().and_then(|op| Self::onscreen_parameter_value(&op, parameter))
            }).or_else(|| Self::onscreen_parameter_value(&node.op, parameter))
        };
        let Some(current) = current else { return; };
        if dragged {
            let same = self.onscreen_drag.as_ref().is_some_and(|state| state.node == node_id && state.parameter == parameter);
            if !same { self.onscreen_drag = Some(OnscreenDrag { node: node_id, parameter: parameter.to_owned(), expected: current.clone(), rejected: false }); }
            if let Some(state) = &mut self.onscreen_drag {
                if state.expected != current { state.rejected = true; }
                if state.rejected { return; }
            }
        }
        if current == value { return; }
        let Ok(mut operation) = serde_json::to_value(&node.op) else { return; };
        let Some(fields) = operation.as_object_mut() else { return; };
        if matches!(node.op, NodeOp::Ofx { .. }) {
            let Some(parameters) = fields.get_mut("parameters").and_then(Value::as_object_mut) else { return; };
            parameters.insert(parameter.to_owned(), value.clone());
        } else if matches!(node.op, NodeOp::Transform { .. }) && parameter.starts_with("point_") {
            let Some(index) = parameter.strip_prefix("point_").and_then(|value| value.parse::<usize>().ok()) else { return; };
            let Some(points) = fields.get_mut("basis").and_then(Value::as_array_mut) else { return; };
            let Some(point) = points.get_mut(index) else { return; };
            *point = value.clone();
        } else if matches!(node.op, NodeOp::FourPoints { .. }) && parameter.starts_with("corner_") {
            let Some(index) = parameter.strip_prefix("corner_").and_then(|value| value.parse::<usize>().ok()) else { return; };
            let Some(corners) = fields.get_mut("corners").and_then(Value::as_array_mut) else { return; };
            let Some(corner) = corners.get_mut(index) else { return; };
            *corner = value.clone();
        } else {
            fields.insert(parameter.to_owned(), value.clone());
        }
        if self.command("graph.set_op", json!({ "id": node_id, "op": operation })).is_some() {
            self.dirty = true;
            if let Some(state) = &mut self.onscreen_drag {
                if state.node == node_id && state.parameter == parameter { state.expected = value; }
            }
        }
    }

    fn pan_input_dimensions(&mut self, source: NodeId) -> Option<[u32; 2]> {
        let frame = self.timeline_channel.frame();
        let dependency_key = self.controller.lock().ok()?.output_dependency_key(source);
        if let Some((cached_source, cached_frame, cached_key, dimensions)) = &self.pan_extent_cache {
            if *cached_source == source && *cached_frame == frame && *cached_key == dependency_key { return Some(*dimensions); }
        }
        let dimensions = if let Some(session) = &self.effect_session {
            let path = session.raster_path()?;
            let graph = Self::remote_preview_graph(&self.snapshot(), path).ok()?;
            self.controller.lock().ok()?.transient_raster_dimensions(&graph, source, frame).ok()?
        } else {
            self.controller.lock().ok()?.raster_dimensions(source, frame).ok()?
        };
        if dimensions.contains(&0) { return None; }
        self.pan_extent_cache = Some((source, frame, dependency_key, dimensions));
        Some(dimensions)
    }

    fn pan_move_anchor(dimensions: [u32; 2], zoom_origin: [f32; 2], zoom: f32, zoom_neutral: f32) -> Vec2 {
        let origin = Vec2::new(zoom_origin[0], zoom_origin[1]);
        let center = Vec2::new(dimensions[0] as f32 * 0.5, dimensions[1] as f32 * 0.5);
        origin + (center - origin) * 2.0_f32.powf(zoom - zoom_neutral)
    }

    fn pan_move_screen_point(destination: Rect, scale: f32, anchor: Vec2, move_by: [f32; 2]) -> Pos2 {
        destination.min + (anchor + Vec2::new(move_by[0], move_by[1])) * scale
    }

    fn pan_move_from_screen(destination: Rect, scale: f32, anchor: Vec2, pointer: Pos2) -> Vec2 {
        (pointer - destination.min) / scale - anchor
    }

    fn input_curve(&self, node: &Node) -> Result<PolyData, String> {
        let source = node.inputs.first().copied().flatten().ok_or("PolyCurve has no connected input")?;
        let mut port = node.input_outputs.first().copied().unwrap_or(0);
        let frame = self.timeline_channel.frame();
        let mut graph = self.snapshot();
        if port == 0 && graph.node(source).is_some_and(|n| !n.disabled && matches!(&n.op, NodeOp::PolyCurve { .. })) { port = 1; }
        let packet = if let Some(session) = &self.effect_session {
            if let Some((width,height,_,pixels)) = session.float_raster() {
                composecraft_runtime::request_layer_data_with_native_curves(&graph, source, port, *width, *height, frame, pixels, session.native_curves())?
            } else {
                graph = Self::remote_preview_graph(&graph, session.raster_path().ok_or("No remote raster; fetch it with Q")?)?;
                self.controller.lock().map_err(|e| e.to_string())?.transient_data(&graph, source, port, frame)?
            }
        } else { self.controller.lock().map_err(|e| e.to_string())?.transient_data(&graph, source, port, frame)? };
        match packet.channel(composition_node_api::CURVE_CHANNEL) {
            Some(composition_node_api::Channel::Curve(curve)) => Ok(curve.as_ref().clone()),
            _ => Err("Connected input does not provide a curve channel".into()),
        }
    }

    fn drawing_input_crop(&mut self, source: NodeId) -> Option<[u32; 4]> {
        let frame = self.timeline_channel.frame();
        let key = self.controller.lock().ok()?.output_dependency_key(source);
        if let Some((cached_source, cached_frame, cached_key, crop)) = &self.drawing_crop_cache {
            if *cached_source == source && *cached_frame == frame && cached_key == &key { return *crop; }
        }
        let mut graph = self.snapshot();
        if let Some(session) = &self.effect_session { graph = Self::remote_preview_graph(&graph, session.raster_path()?).ok()?; }
        let result = self.controller.lock().ok()?.transient_crop_bounds(&graph, source, frame).ok()?;
        self.drawing_crop_cache = Some((source, frame, key, result));
        result
    }

    fn drawing_point(ui: &mut egui::Ui, viewport: Rect, destination: Rect, scale: f32, id: NodeId, index: usize, coords: &mut [f32; 2], color: Color32) -> (bool, bool, bool) {
        let screen = destination.min + Vec2::new(coords[0], coords[1]) * scale;
        if !viewport.expand(12.0).contains(screen) { return (false, false, false); }
        let response = ui.interact(Rect::from_center_size(screen, Vec2::splat(22.0)), egui::Id::unique(("drawing-point", id, index)), Sense::click_and_drag());
        Self::paint_onscreen_gizmo(&ui.painter_at(viewport), screen, color, OnscreenGizmo { shape: OnscreenGizmoShape::Crosshair, layer: OnscreenGizmoLayer::Above });
        let mut moved = false;
        if response.dragged() {
            if let Some(pointer) = ui.ctx().pointer_hover_pos() {
                let p = (pointer - destination.min) / scale;
                let next = [p.x.clamp(-32768.0, 32768.0), p.y.clamp(-32768.0, 32768.0)];
                moved = *coords != next;
                *coords = next;
            }
        }
        (moved, response.double_clicked(), response.secondary_clicked())
    }

    fn drawing_add_button(&mut self, ui: &mut egui::Ui, viewport: Rect, destination: Rect, scale: f32, id: NodeId, initial: [f32; 2]) -> Option<[f32; 2]> {
        let position = self.drawing_add_positions.entry(id).or_insert(initial.map(|v| v.clamp(-32768.0, 32768.0)));
        let screen = destination.min + Vec2::new(position[0], position[1]) * scale;
        if !viewport.expand(12.0).contains(screen) { return None; }
        let rect = Rect::from_center_size(screen, Vec2::splat(20.0));
        let response = ui.interact(rect, egui::Id::unique(("drawing-add", id)), Sense::click_and_drag());
        let painter = ui.painter_at(viewport);
        painter.rect_filled(rect, egui::CornerRadius::same(4), Color32::from_gray(45));
        painter.text(screen, egui::Align2::CENTER_CENTER, "+", FontId::proportional(18.0), Color32::WHITE);
        if response.dragged() { if let Some(pointer) = ui.ctx().pointer_hover_pos() { let p = (pointer - destination.min) / scale; *position = [p.x.clamp(-32768.0, 32768.0), p.y.clamp(-32768.0, 32768.0)]; } }
        if response.clicked() { let result = *position; position[1] = (position[1] + 28.0 / scale).min(32768.0); Some(result) } else { None }
    }

    fn drawing_color_swatch(&mut self, ui: &mut egui::Ui, viewport: Rect, node: NodeId, label: &str, anchor: Pos2, rgba: &mut [f32; 4]) -> bool {
        let key = (node, format!("drawing:{label}"));
        let size = Vec2::new(83.0, 24.0);
        let span = Vec2::new((viewport.width()-size.x).max(1.0), (viewport.height()-size.y).max(1.0));
        let initial = [((anchor.x-viewport.left())/span.x).clamp(0.0, 1.0), ((anchor.y-viewport.top())/span.y).clamp(0.0, 1.0)];
        let position = self.onscreen_ofx_slider_positions.get(&key).copied().unwrap_or(initial);
        let rect = Rect::from_min_size(viewport.min + Vec2::new(position[0]*span.x, position[1]*span.y), size);
        let painter = ui.painter_at(viewport);
        painter.rect_filled(rect, egui::CornerRadius::same(3), Color32::from_black_alpha(175));
        painter.text(Pos2::new(rect.left()+5.0, rect.center().y), egui::Align2::LEFT_CENTER, label, FontId::proportional(11.0), Color32::WHITE);
        let swatch = Rect::from_min_size(Pos2::new(rect.right()-33.0, rect.top()+1.0), Vec2::new(32.0, 23.0));
        let shifting = ui.ctx().input(|input| input.modifiers.shift);
        if shifting {
            let response = ui.interact(rect, egui::Id::unique(("drawing-color-shift", node, label)), Sense::click_and_drag());
            if response.dragged() {
                let delta = ui.ctx().input(|input| input.pointer.delta());
                self.onscreen_ofx_slider_positions.insert(key, [(position[0]+delta.x/span.x).clamp(0.0, 1.0), (position[1]+delta.y/span.y).clamp(0.0, 1.0)]);
            }
            painter.rect_filled(swatch.shrink(3.0), egui::CornerRadius::same(3), Color32::from_rgba_unmultiplied((Self::display_srgb(rgba[0])*255.0) as u8, (Self::display_srgb(rgba[1])*255.0) as u8, (Self::display_srgb(rgba[2])*255.0) as u8, (rgba[3].clamp(0.0,1.0)*255.0) as u8));
            false
        } else {
            ui.push_id(("drawing-swatch", node, label), |ui| ui.scope_builder(egui::UiBuilder::new().max_rect(swatch), |ui| ui.color_edit_button_rgba_unmultiplied(rgba).on_hover_text("Shift + drag to move color control").changed()).inner).inner
        }
    }

    fn curve_drag_weight(weight: f64, vertical_delta: f32) -> f64 {
        (weight * 2.0_f64.powf(-f64::from(vertical_delta) / 80.0)).clamp(1e-100, 1e100)
    }

    fn curve_picker_position(viewport: Rect, requested: Pos2, count: usize) -> Pos2 {
        let width = 178.0_f32.min(viewport.width().max(0.0));
        let height = (41.0 + 23.0 * count.min(9) as f32).min(viewport.height().max(0.0));
        Pos2::new(
            requested.x.clamp(viewport.left(), (viewport.right() - width).max(viewport.left())),
            requested.y.clamp(viewport.top(), (viewport.bottom() - height).max(viewport.top())),
        )
    }

    fn viewer_polycurve_picker(&mut self, ui: &mut egui::Ui, viewport: Rect) {
        let Some(id) = self.selected else { return; };
        let graph = self.snapshot();
        let Some(node) = graph.node(id) else { return; };
        if node.disabled { return; }
        let NodeOp::PolyCurve { primary_enabled, primary_file_path, extra_curves, .. } = &node.op else { return; };
        let mut entries = Vec::with_capacity(extra_curves.len() + 1);
        let title = |index: usize, path: &str| {
            let filename = std::path::Path::new(path).file_stem().and_then(|name| name.to_str()).filter(|name| !name.is_empty());
            match filename { Some(name) => format!("{} · {}", index + 1, name), None => format!("Curve {}", index + 1) }
        };
        entries.push((*primary_enabled, title(0, primary_file_path)));
        for (i, block) in extra_curves.iter().enumerate() { entries.push((block.enabled, title(i + 1, &block.file_path))); }
        let selected = self.active_polycurve.get(&id).copied().unwrap_or(0).min(entries.len() - 1);
        let default = Pos2::new(viewport.right() - 196.0, viewport.top() + 12.0);
        let current = self.viewer_curve_picker_positions.get(&id).copied().unwrap_or(default);
        let position = Self::curve_picker_position(viewport, current, entries.len());
        let mut clicked = None;
        let mut shift_drag = Vec2::ZERO;
        let content_width = (viewport.width() - 12.0).clamp(1.0, 166.0);
        let list_height = (viewport.height() - 41.0).clamp(1.0, 207.0);
        let ctx = ui.ctx().clone();
        egui::Area::new(egui::Id::unique(("viewer-polycurve-picker", id)))
            .order(egui::Order::Foreground)
            .fixed_pos(position)
            .movable(false)
            .show(&ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(33, 35, 38, 242))
                    .stroke(Stroke::new(1.0, Color32::from_gray(95)))
                    .corner_radius(egui::CornerRadius::same(5))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.set_width(content_width);
                        let (header, response) = ui.allocate_exact_size(Vec2::new(content_width, 21.0), Sense::click_and_drag());
                        ui.painter().text(header.left_center() + Vec2::new(4.0, 0.0), egui::Align2::LEFT_CENTER, format!("Curves ({})", entries.len()), FontId::proportional(12.0), Color32::WHITE);
                        if response.dragged() && ctx.input(|input| input.modifiers.shift) { shift_drag = ctx.input(|input| input.pointer.delta()); }
                        response.on_hover_text("Shift + drag to move the curve list");
                        ui.separator();
                        egui::ScrollArea::vertical().max_height(list_height).show(ui, |ui| {
                            for (index, (enabled, label)) in entries.iter().enumerate() {
                                let (rect, response) = ui.allocate_exact_size(Vec2::new(content_width, 22.0), Sense::click_and_drag());
                                if index == selected { ui.painter().rect_filled(rect, egui::CornerRadius::same(3), Color32::from_rgb(55, 88, 109)); }
                                ui.painter().circle_filled(rect.left_center() + Vec2::new(9.0, 0.0), 3.5, if *enabled { Color32::from_rgb(137, 216, 158) } else { Color32::from_gray(115) });
                                let label_color = if *enabled { Color32::WHITE } else { Color32::from_gray(156) };
                                let label = if *enabled { label.clone() } else { format!("{label} (off)") };
                                ui.painter().text(rect.left_center() + Vec2::new(19.0, 0.0), egui::Align2::LEFT_CENTER, label, FontId::proportional(12.0), label_color);
                                if response.clicked() { clicked = Some(index); }
                                if response.dragged() && ctx.input(|input| input.modifiers.shift) { shift_drag = ctx.input(|input| input.pointer.delta()); }
                                response.on_hover_text("Click: edit this curve · Shift + drag: move the list");
                            }
                        });
                    });
            });
        if let Some(index) = clicked.filter(|index| *index != selected) {
            self.active_polycurve.insert(id, index);
            self.drawing_color_target = None;
            self.drawing_weight_drag = None;
            self.drawing_add_positions.remove(&id);
            ctx.request_repaint();
        }
        if shift_drag != Vec2::ZERO {
            let moved = Self::curve_picker_position(viewport, position + shift_drag, entries.len());
            self.viewer_curve_picker_positions.insert(id, moved);
            ctx.request_repaint();
        }
    }

    fn drawing_onscreen(&mut self, ui: &mut egui::Ui, viewport: Rect, destination: Rect, scale: f32, node: &Node) {
        if !ui.ctx().input(|input| input.pointer.primary_down()) { self.drawing_weight_drag = None; }
        let mut operation = node.op.clone();
        let mut changed = false;
        let yellow = Color32::from_rgb(255, 215, 80);
        let to_screen = |p: [f32; 2]| destination.min + Vec2::new(p[0], p[1]) * scale;
        let painter = ui.painter_at(viewport);
        match &mut operation {
            NodeOp::Shape { corner_one, corner_two, rgba, options, .. } => {
                let inherited_crop = if options.use_crop { node.inputs.first().copied().flatten().and_then(|source| self.drawing_input_crop(source)) } else { None };
                if inherited_crop.is_some() { return; }
                Self::paint_dashed_raster_boundary(&painter, Rect::from_two_pos(to_screen(*corner_one), to_screen(*corner_two)), 0.625);
                changed |= Self::drawing_point(ui, viewport, destination, scale, node.id, 0, corner_one, yellow).0;
                changed |= Self::drawing_point(ui, viewport, destination, scale, node.id, 1, corner_two, yellow).0;
                let first = to_screen(*corner_one); let second = to_screen(*corner_two); let anchor = Pos2::new(first.x.min(second.x), first.y.min(second.y));
                changed |= self.drawing_color_swatch(ui, viewport, node.id, "Fill", anchor + Vec2::new(12.0, -28.0), rgba);
            }
            NodeOp::Ramp { gradient, mode, .. } => {
                painter.line_segment([to_screen(gradient.start.point), to_screen(gradient.end.point)], Stroke::new(0.8, yellow));
                if *mode == composition_core::RampMode::Conical {
                    for vertex in &gradient.vertices { painter.line_segment([to_screen(gradient.start.point), to_screen(vertex.point)], Stroke::new(0.6, Color32::from_gray(155))); }
                }
                let mut remove = None;
                for (index, vertex) in std::iter::once(&mut gradient.start).chain(std::iter::once(&mut gradient.end)).chain(gradient.vertices.iter_mut()).enumerate() {
                    let color = Color32::from_rgb((Self::display_srgb(vertex.rgba[0])*255.0) as u8, (Self::display_srgb(vertex.rgba[1])*255.0) as u8, (Self::display_srgb(vertex.rgba[2])*255.0) as u8);
                    if *mode != composition_core::RampMode::Conical || index >= 2 { painter.circle_filled(to_screen(vertex.point), 5.0, color); }
                    else { painter.circle_filled(to_screen(vertex.point), 3.0, Color32::WHITE); }
                    let (moved, double, secondary) = Self::drawing_point(ui, viewport, destination, scale, node.id, index, &mut vertex.point, yellow);
                    changed |= moved;
                    if double && (*mode != composition_core::RampMode::Conical || index >= 2) { self.drawing_color_target = Some((node.id, 0, index)); self.drawing_color_anchor = Some(to_screen(vertex.point) + Vec2::new(18.0, 12.0)); }
                    if secondary && index >= 2 { remove = Some(index - 2); }
                }
                if let Some(index) = remove {
                    if *mode != composition_core::RampMode::Conical || gradient.vertices.len() > 1 { gradient.vertices.remove(index); self.drawing_color_target = None; changed = true; }
                }
                if gradient.vertices.len() < 256 {
                    let middle = [(gradient.start.point[0]+gradient.end.point[0])*0.5, (gradient.start.point[1]+gradient.end.point[1])*0.5 + 30.0/scale];
                    if let Some(point) = self.drawing_add_button(ui, viewport, destination, scale, node.id, middle) {
                        let a = gradient.start.point; let b = gradient.end.point; let d = [b[0]-a[0], b[1]-a[1]]; let t = ((point[0]-a[0])*d[0]+(point[1]-a[1])*d[1])/(d[0]*d[0]+d[1]*d[1]).max(f32::EPSILON);
                        let t = if *mode == composition_core::RampMode::Conical { composition_core::conical_position(gradient, point) } else { t };
                        let rgba = composition_core::ramp_color(&composition_core::ramp_stops(gradient, *mode), *mode, t);
                        if *mode == composition_core::RampMode::Conical { composition_core::seed_conical_vertices(gradient); }
                        gradient.vertices.push(composition_core::RampVertex { point, rgba }); changed = true;
                    }
                }
            }
            NodeOp::PolyCurve { curve, curve_source, extra_curves, fill_enabled, stroke_enabled, fill, stroke, .. } => {
                let active = self.active_polycurve.get(&node.id).copied().unwrap_or(0).min(extra_curves.len());
                let (curve, fill_enabled, stroke_enabled, fill, stroke) = if active == 0 {
                    (curve, fill_enabled, stroke_enabled, fill, stroke)
                } else {
                    let block = &mut extra_curves[active - 1];
                    (&mut block.curve, &mut block.fill_enabled, &mut block.stroke_enabled, &mut block.fill, &mut block.stroke)
                };
                let input_only = active == 0 && *curve_source == CurveSource::Input;
                let anchor = curve.vertices.iter().map(|v| to_screen(v.point)).fold(Pos2::new(f32::INFINITY, f32::INFINITY), |a,b| Pos2::new(a.x.min(b.x), a.y.min(b.y)));
                let pair = *fill_enabled && *stroke_enabled;
                let horizontal = viewport.width() >= 174.0;
                let width = if pair && horizontal { 171.0 } else { 83.0 };
                let height = if pair && !horizontal { 52.0 } else { 24.0 };
                let anchor = Pos2::new((anchor.x+12.0).clamp(viewport.left(), (viewport.right()-width).max(viewport.left())), (anchor.y-30.0).clamp(viewport.top(), (viewport.bottom()-height).max(viewport.top())));
                if *fill_enabled { changed |= self.drawing_color_swatch(ui, viewport, node.id, "Fill", anchor, fill); }
                if *stroke_enabled { let offset = if !pair { Vec2::ZERO } else if horizontal { Vec2::new(88.0,0.0) } else { Vec2::new(0.0,28.0) }; changed |= self.drawing_color_swatch(ui, viewport, node.id, "Stroke", anchor+offset, stroke); }
                if input_only {
                    if changed && self.command("graph.set_op", json!({"id":node.id,"op":operation.clone()})).is_some() { self.dirty = true; }
                    return;
                }
                if let Ok(outline) = curve.sampled_outline(*stroke) {
                    for pair in outline.windows(2) { painter.line_segment([to_screen(pair[0]), to_screen(pair[1])], Stroke::new(0.8, yellow)); }
                }
                if curve.mode == CurveMode::Nurbs {
                    for pair in curve.vertices.windows(2) { painter.line_segment([to_screen(pair[0].point), to_screen(pair[1].point)], Stroke::new(0.5, Color32::from_gray(145))); }
                    if curve.closed { if let (Some(first),Some(last)) = (curve.vertices.first(),curve.vertices.last()) { painter.line_segment([to_screen(last.point),to_screen(first.point)], Stroke::new(0.5,Color32::from_gray(145))); } }
                }
                let mut remove = None;
                let mut topology_changed = false;
                let nurbs = curve.mode == CurveMode::Nurbs;
                let ctrl = ui.ctx().input(|input| input.modifiers.ctrl);
                for (index, vertex) in curve.vertices.iter_mut().enumerate() {
                    let color = if vertex.corner { Color32::from_rgb(255, 128, 70) } else { yellow };
                    let screen = to_screen(vertex.point);
                    if !viewport.expand(12.0).contains(screen) { continue; }
                    let response = ui.interact(Rect::from_center_size(screen, Vec2::splat(22.0)), egui::Id::unique(("drawing-point", node.id, index)), Sense::click_and_drag());
                    Self::paint_onscreen_gizmo(&painter, screen, color, OnscreenGizmo { shape: OnscreenGizmoShape::Crosshair, layer: OnscreenGizmoLayer::Above });
                    if response.drag_started() && ctrl && nurbs { self.drawing_weight_drag = Some((node.id,index)); }
                    if response.dragged() {
                        if self.drawing_weight_drag == Some((node.id,index)) {
                            let next = Self::curve_drag_weight(vertex.weight, ui.ctx().input(|input| input.pointer.delta().y));
                            if vertex.weight != next { vertex.weight = next; changed = true; }
                        } else if !ctrl { if let Some(pointer) = ui.ctx().pointer_hover_pos() {
                            let p = (pointer-destination.min)/scale;
                            let next = [p.x.clamp(-32768.0,32768.0),p.y.clamp(-32768.0,32768.0)];
                            if vertex.point != next { vertex.point = next; changed = true; }
                        } }
                    }
                    if curve.colored.is_some() || vertex.rgba.is_some() { painter.circle_filled(to_screen(vertex.point), 3.0, { let rgba = vertex.rgba.unwrap_or(*stroke); Color32::from_rgb((Self::display_srgb(rgba[0])*255.0) as u8,(Self::display_srgb(rgba[1])*255.0) as u8,(Self::display_srgb(rgba[2])*255.0) as u8) }); }
                    if response.double_clicked() {
                        if ctrl && nurbs { vertex.corner = !vertex.corner; topology_changed = true; changed = true; }
                        else if !ctrl { self.drawing_color_target = Some((node.id,active,index)); self.drawing_color_anchor = Some(screen + Vec2::new(18.0,12.0)); }
                    }
                    if response.secondary_clicked() { remove = Some(index); }
                    response.on_hover_text(format!("Vertex {} · weight {:.4}\nDouble click: color · Ctrl+double click: corner · Ctrl+drag: weight",index+1,vertex.weight));
                }
                if topology_changed { curve.native = None; }
                if let Some(index) = remove { if curve.vertices.len() > 2 { curve.vertices.remove(index); curve.native = None; self.drawing_color_target = None; changed = true; } }
                if curve.vertices.len() < 512 {
                    let last = curve.vertices.last().map(|v| v.point).unwrap_or([100.0,100.0]);
                    let clicked = self.drawing_add_button(ui, viewport, destination, scale, node.id, [last[0]+25.0/scale,last[1]+25.0/scale]);
                    if let Some(point) = clicked.or_else(|| self.drawing_add_positions.get(&node.id).copied()) {
                        let threshold = 12.0/scale.max(f32::EPSILON);
                        if let Ok(placement) = curve.insertion_preview(point, threshold, *stroke) {
                            if placement.snapped {
                                let center = to_screen(placement.point);
                                painter.circle_filled(center, 4.0, Color32::from_rgb(120, 220, 255));
                                painter.circle_stroke(center, 6.0, Stroke::new(1.0, Color32::WHITE));
                            }
                        }
                        if clicked.is_some() { match curve.insert_at(point, threshold, *stroke) { Ok(inserted) => { changed |= inserted; if inserted { self.drawing_color_target = None; } }, Err(error) => self.status = error } }
                    }
                }
            }
            NodeOp::CurveRegion { rgba, .. } => { changed |= self.drawing_color_swatch(ui, viewport, node.id, "Fill", viewport.min + Vec2::new(12.0,12.0), rgba); }
            _ => {}
        }
        if changed && self.command("graph.set_op", json!({"id":node.id,"op":operation})).is_some() { self.dirty = true; }
    }

    // PolyCurve/Ramp vertex colors are authored as straight linear RGBA.
    // Editing an alpha channel must never rederive RGB from premultiplied pixels:
    // at alpha = 0 that would irreversibly discard the control's hidden color.
    fn apply_straight_rgba_edit(rgba: &mut [f32; 4], rgb: Option<[f32; 3]>, alpha: Option<f32>) -> bool {
        let previous = *rgba;
        if let Some(rgb) = rgb { rgba[..3].copy_from_slice(&rgb); }
        if let Some(alpha) = alpha { rgba[3] = alpha.clamp(0.0, 1.0); }
        *rgba != previous
    }

    fn straight_vertex_color_button(ui: &mut egui::Ui, rgba: &mut [f32; 4], show_alpha: bool) -> bool {
        // Always present an opaque color swatch. Its appearance and editable RGB
        // must not become black when the independent alpha slider reaches zero.
        let mut rgb = [rgba[0], rgba[1], rgba[2]];
        let mut changed = false;
        if ui.color_edit_button_rgb(&mut rgb).changed() {
            changed |= Self::apply_straight_rgba_edit(rgba, Some(rgb), None);
        }
        if show_alpha {
            let mut alpha = rgba[3];
            if ui.add(egui::DragValue::new(&mut alpha).speed(0.01).range(0.0..=1.0).prefix("A ")).changed() {
                changed |= Self::apply_straight_rgba_edit(rgba, None, Some(alpha));
            }
        }
        changed
    }

    fn drawing_color_window(&mut self, ctx: &egui::Context) {
        let Some((id, layer, index)) = self.drawing_color_target else { return; };
        let Some(node) = self.snapshot().node(id).cloned() else { self.drawing_color_target = None; return; };
        let mut op = node.op;
        let mut rgba = match &op {
            NodeOp::Ramp { gradient, .. } => match index { 0 => Some(gradient.start.rgba), 1 => Some(gradient.end.rgba), _ => gradient.vertices.get(index-2).map(|v| v.rgba) },
            NodeOp::PolyCurve { curve, curve_source, extra_curves, stroke, .. } if layer > 0 || *curve_source != CurveSource::Input => {
                if layer == 0 { curve.vertices.get(index).map(|v| v.rgba.unwrap_or(*stroke)) }
                else { extra_curves.get(layer-1).and_then(|block| block.curve.vertices.get(index).map(|v| v.rgba.unwrap_or(block.stroke))) }
            },
            _ => None,
        };
        let Some(ref mut rgba) = rgba else { self.drawing_color_target = None; return; };
        let mut open = true;
        let mut changed = false;
        let mut window = egui::Window::new(format!("Color {}", index+1)).id(egui::Id::unique(("drawing-vertex-color",id,layer,index))).open(&mut open).title_bar(false).resizable(false).default_width(102.0).min_width(102.0);
        if let Some(position) = self.drawing_color_anchor.take() { window = window.current_pos(position); }
        window.show(ctx, |ui| {
            ui.horizontal(|ui| {
                changed |= Self::straight_vertex_color_button(ui, rgba, true);
                if ui.small_button("×").clicked() { ui.close(); }
            });
        });
        if changed { match &mut op {
            NodeOp::Ramp { gradient, .. } => { let vertex = match index { 0 => &mut gradient.start, 1 => &mut gradient.end, _ => &mut gradient.vertices[index-2] }; vertex.rgba = *rgba; }
            NodeOp::PolyCurve { curve, extra_curves, .. } => {
                let curve = if layer == 0 { curve } else { &mut extra_curves[layer-1].curve };
                curve.vertices[index].rgba = Some(*rgba);
                if curve.mode == CurveMode::Nurbs && curve.colored.is_none() { curve.colored = Some(Default::default()); }
            }
            _ => {}
        } }
        if changed && self.command("graph.set_op", json!({"id":id,"op":op})).is_some() { self.dirty = true; }
        if !open { self.drawing_color_target = None; }
    }

    fn onscreen_controls(&mut self, ui: &mut egui::Ui, image_viewport: Rect, destination: Rect, scale: f32) {
        let Some(node_id) = self.selected else { return; };
        let graph = self.snapshot();
        let Some(mut node) = graph.node(node_id).cloned() else { return; };
        if node.disabled { return; }
        if scale <= 0.0 { return; }
        if !node.bindings.is_empty() {
            let frame = self.timeline_channel.frame();
            if let Ok(controller) = self.controller.lock() {
                if let Ok(graph) = controller.preview_graph(frame).and_then(|graph| if self.container_path.is_empty() { Ok(graph) } else { graph.scoped(&self.container_path).map_err(|error| error.to_string()) }) {
                    if let Ok(context) = composition_core::ContextNode::new(frame, self.timeline_channel.time(), graph.context_fields().clone()) {
                        if let Ok(resolved) = graph.resolved_operation(node.id, frame, &context) { node.op = resolved; }
                    }
                }
            }
        }
        if node.op.generator_options().is_some() {
            self.drawing_onscreen(ui, image_viewport, destination, scale, &node);
            return;
        }
        let controls = node.op.onscreen_controls();
        if controls.is_empty() { return; }
        let current = node.op.clone();
        let pan_move_anchor = match (&current, node.inputs.first().copied().flatten()) {
            (NodeOp::Pan { zoom_origin, zoom, zoom_neutral, .. }, Some(source)) => self.pan_input_dimensions(source).map(|dimensions| Self::pan_move_anchor(dimensions, *zoom_origin, *zoom, *zoom_neutral)),
            _ => None,
        };
        let primary_down = ui.ctx().input(|input| input.pointer.primary_down());
        if !primary_down { self.onscreen_drag = None; self.crop_corner_drag = None; self.transform_drag_start = None; }
        let transform_dimensions = if matches!(&current, NodeOp::Transform { .. }) {
            node.inputs.first().and_then(|input| *input).and_then(|source| self.pan_input_dimensions(source))
                .or_else(|| self.controller.lock().ok().map(|controller| [controller.settings().width, controller.settings().height]))
                .unwrap_or([1920, 1080])
        } else { [0,0] };
        let destination = if matches!(&current, NodeOp::Transform { .. }) { Rect::from_min_size(destination.min, Vec2::new(transform_dimensions[0] as f32, transform_dimensions[1] as f32) * scale) } else { destination };
        let crop_dimensions = if matches!(&current, NodeOp::Crop { .. }) {
            node.inputs.first().and_then(|input| *input).and_then(|input| self.pan_input_dimensions(input))
                .or_else(|| (self.effect_session.is_some() && !self.remote_source_size.contains(&0)).then_some(self.remote_source_size))
                .or_else(|| (!self.viewer_dimensions.contains(&0)).then_some(self.viewer_dimensions))
        } else { None };
        let crop_bounds = crop_dimensions.and_then(|dimensions| Self::crop_bounds(&current, dimensions));
        if let Some(bounds) = crop_bounds {
            let state = self.crop_corner_positions.entry(node_id).or_insert_with(|| CropCornerState::from_bounds(bounds));
            if state.bounds != bounds { *state = CropCornerState::from_bounds(bounds); }
            let first = state.corners[0];
            let second = state.corners[1];
            let crop_area = Rect::from_two_pos(destination.min + Vec2::new(first[0], first[1]) * scale, destination.min + Vec2::new(second[0], second[1]) * scale);
            Self::paint_dashed_raster_boundary(&ui.painter_at(image_viewport), crop_area, 1.25 / 2.0);
        }
        let guide_stroke = Stroke::new(1.2, Color32::from_rgb(255, 215, 80));
        let normalized_screen = |value: [f32; 2]| Pos2::new(destination.left() + value[0] * destination.width(), destination.top() + value[1] * destination.height());
        let pixel_screen = |value: [f32; 2]| Pos2::new(destination.left() + value[0] * scale, destination.top() + value[1] * scale);
        match &current {
            NodeOp::FourPoints { corners, .. } => {
                let positions = corners.map(normalized_screen);
                for index in 0..4 { ui.painter().line_segment([positions[index], positions[(index + 1) % 4]], guide_stroke); }
            }
            NodeOp::Symmetry { center, axis, .. } => { ui.painter().line_segment([normalized_screen(*center), normalized_screen(*axis)], guide_stroke); }
            NodeOp::Line { first, second, .. } => { ui.painter().line_segment([pixel_screen(*first), pixel_screen(*second)], guide_stroke); }
            NodeOp::Transform { basis, .. } => {
                let positions = basis.map(normalized_screen);
                let fourth = Pos2::new(positions[1].x + positions[2].x - positions[0].x, positions[1].y + positions[2].y - positions[0].y);
                for pair in [[positions[0],positions[1]],[positions[1],fourth],[fourth,positions[2]],[positions[2],positions[0]]] { ui.painter().line_segment(pair,guide_stroke); }
            }
            _ => {},
        }
        for control in controls {
            match control.kind {
                OnscreenControlKind::Point => {
                    let coordinates = match (&current, control.parameter.as_str()) {
                        (NodeOp::Crop { .. }, "corner_one" | "corner_two") => {
                            let Some([left, top, right, bottom]) = crop_bounds else { continue; };
                            let state = self.crop_corner_positions.get(&node_id).copied().unwrap_or_else(|| CropCornerState::from_bounds([left, top, right, bottom]));
                            state.corners[if control.parameter == "corner_one" { 0 } else { 1 }]
                        }
                        (NodeOp::Pan { zoom_origin, .. }, "zoom_origin") => *zoom_origin,
                        (NodeOp::Pan { move_by, .. }, "move") => *move_by,
                        (_, parameter) => {
                            let Some(pair) = Self::onscreen_parameter_value(&current, parameter).and_then(|value| value.as_array().cloned()) else { continue; };
                            if pair.len() != 2 { continue; }
                            let Some(x) = pair[0].as_f64() else { continue; };
                            let Some(y) = pair[1].as_f64() else { continue; };
                            [x as f32, y as f32]
                        }
                    };
                    let normalized = matches!(&current, NodeOp::FourPoints { .. } | NodeOp::Symmetry { .. } | NodeOp::Transform { .. });
                    let point = if matches!(&current, NodeOp::Pan { .. }) && control.parameter == "move" {
                        let Some(anchor) = pan_move_anchor else { continue; };
                        Self::pan_move_screen_point(destination, scale, anchor, coordinates)
                    } else {
                        Self::spatial_control_screen_point(destination, scale, coordinates, normalized)
                    };
                    let pivot_offset = if matches!(&current, NodeOp::Transform { .. }) { match control.parameter.as_str() { "rotate_pivot" => Vec2::new(-14.0, 0.0), "scale_pivot" => Vec2::new(14.0, 0.0), _ => Vec2::ZERO } } else { Vec2::ZERO };
                    let anchor = point;
                    let point = point + pivot_offset;
                    if !image_viewport.expand(18.0).contains(point) { continue; }
                    let color = if control.parameter == "rotate_pivot" { Color32::from_rgb(96, 223, 255) } else if control.parameter == "scale_pivot" { Color32::from_rgb(125, 237, 150) } else if matches!(&current, NodeOp::Pan { .. }) && control.parameter == "move" { Color32::from_rgb(96, 223, 255) } else { Color32::from_rgb(255, 215, 80) };
                    if pivot_offset != Vec2::ZERO { ui.painter().line_segment([anchor, point], Stroke::new(1.0, color)); }
                    if let Some(gizmo) = control.gizmo.filter(|gizmo| gizmo.layer == OnscreenGizmoLayer::Below) {
                        Self::paint_onscreen_gizmo(ui.painter(), point, color, gizmo);
                    }
                    let response = ui.interact(Rect::from_center_size(point, Vec2::splat(22.0)), Self::spatial_control_id(node_id, control.parameter.as_str()), Sense::click_and_drag());
                    if let Some(gizmo) = control.gizmo.filter(|gizmo| gizmo.layer == OnscreenGizmoLayer::Above) {
                        Self::paint_onscreen_gizmo(ui.painter(), point, color, gizmo);
                    }
                    if !matches!(&current, NodeOp::Crop { .. }) {
                        ui.painter().text(point + Vec2::new(-14.0, -13.0), egui::Align2::RIGHT_BOTTOM, &control.label, FontId::proportional(12.0), Color32::WHITE);
                        let display = if matches!(&current, NodeOp::Transform { .. }) { [coordinates[0]*transform_dimensions[0] as f32, coordinates[1]*transform_dimensions[1] as f32] } else { coordinates };
                        ui.painter().text(point + Vec2::new(14.0, -13.0), egui::Align2::LEFT_BOTTOM, format!("{:.1}, {:.1}", display[0], display[1]), FontId::proportional(12.0), Color32::WHITE);
                    }
                    if response.drag_started() {
                        if matches!(&current, NodeOp::Transform { .. }) && control.parameter.starts_with("point_") {
                            let pointer = ui.ctx().pointer_hover_pos().unwrap_or(point);
                            let offset = pointer - point;
                            self.transform_drag_start = Some((node_id, control.parameter.clone(), current.clone(), [offset.x, offset.y]));
                        }
                        if crop_bounds.is_some() {
                            self.crop_corner_drag = Some(CropCornerDrag { node: node_id, parameter: control.parameter.clone() });
                        } else {
                            self.onscreen_drag = Self::onscreen_parameter_value(&current, &control.parameter).map(|expected| OnscreenDrag { node: node_id, parameter: control.parameter.clone(), expected, rejected: false });
                        }
                    }
                    if response.dragged() {
                        if let Some(pointer) = ui.ctx().pointer_hover_pos() {
                            if let Some(dimensions) = crop_dimensions {
                                if let Some(drag) = &mut self.crop_corner_drag {
                                    if drag.node == node_id && drag.parameter == control.parameter {
                                        let x = ((pointer.x - destination.left()) / scale).round().clamp(0.0, dimensions[0].min(32768) as f32);
                                        let y = ((pointer.y - destination.top()) / scale).round().clamp(0.0, dimensions[1].min(32768) as f32);
                                        let index = if drag.parameter == "corner_one" { 0 } else { 1 };
                                        let state = self.crop_corner_positions.entry(node_id).or_insert_with(|| CropCornerState::from_bounds(crop_bounds.unwrap_or([0, 0, dimensions[0], dimensions[1]])));
                                        let op = state.moved(index, [x as u32, y as u32], dimensions);
                                        self.command("graph.set_op", json!({ "id": node_id, "op": op }));
                                    }
                                }
                                continue;
                            }
                            let coordinates = if matches!(&current, NodeOp::Pan { .. }) && control.parameter == "move" {
                                let Some(anchor) = pan_move_anchor else { continue; };
                                Self::pan_move_from_screen(destination, scale, anchor, pointer)
                            } else {
                                let offset = self.transform_drag_start.as_ref().filter(|(id, parameter, _, _)| *id == node_id && parameter == &control.parameter).map(|(_, _, _, offset)| Vec2::new(offset[0], offset[1])).unwrap_or(Vec2::ZERO);
                                Self::spatial_control_image_point(destination, scale, pointer - pivot_offset - offset, normalized)
                            };
                            let limit = if normalized { 64.0 } else { 32768.0 };
                            let precision = if normalized { 1_000_000.0 } else { 100.0 };
                            let values = [((coordinates.x * precision).round() / precision).clamp(-limit, limit), ((coordinates.y * precision).round() / precision).clamp(-limit, limit)];
                            if let NodeOp::Transform { .. } = &current {
                                if let Some(index) = control.parameter.strip_prefix("point_").and_then(|value| value.parse::<usize>().ok()) {
                                    let modifiers = ui.ctx().input(|input| input.modifiers);
                                    let mode = if modifiers.alt { composition_core::TransformDragMode::Skew }
                                        else if modifiers.ctrl && index == 0 { composition_core::TransformDragMode::Rotate }
                                        else if modifiers.ctrl { composition_core::TransformDragMode::ScaleAxis }
                                        else if modifiers.shift && index != 0 { composition_core::TransformDragMode::ScaleUniform }
                                        else { composition_core::TransformDragMode::Move };
                                    if let Some(mut op) = self.transform_drag_start.as_ref().filter(|(id, parameter, _, _)| *id == node_id && parameter == &control.parameter).map(|(_, _, op, _)| op.clone()).or_else(|| self.snapshot().node(node_id).map(|node| node.op.clone())) {
                                        if let NodeOp::Transform { basis, rotate_pivot, scale_pivot, .. } = &mut op {
                                            let w=transform_dimensions[0].max(1) as f32; let h=transform_dimensions[1].max(1) as f32;
                                            let mut pixel_basis=basis.map(|point| [point[0]*w,point[1]*h]);
                                            let mut rp=[rotate_pivot[0]*w,rotate_pivot[1]*h];
                                            let mut sp=[scale_pivot[0]*w,scale_pivot[1]*h];
                                            composition_core::transform_drag(&mut pixel_basis, &mut rp, &mut sp, index, [values[0]*w,values[1]*h], mode);
                                            *basis=pixel_basis.map(|point| [point[0]/w,point[1]/h]);
                                            *rotate_pivot=[rp[0]/w,rp[1]/h]; *scale_pivot=[sp[0]/w,sp[1]/h];
                                            if self.command("graph.set_op", json!({"id":node_id,"op":op})).is_some() { self.dirty=true; }
                                        }
                                    }
                                } else { self.apply_onscreen_change(node_id, &control.parameter, json!(values), true); }
                            } else { self.apply_onscreen_change(node_id, &control.parameter, json!(values), true); }
                        }
                    }
                }
                OnscreenControlKind::Slider { min, max } => {
                    let Some(value) = Self::onscreen_parameter_value(&current, &control.parameter).and_then(|value| value.as_f64()) else { continue; };
                    let initial = control.default_position.unwrap_or([0.15, 0.1]);
                    let dynamic_key = (node_id, control.parameter.clone());
                    let position = if matches!(&current, NodeOp::Ofx { .. }) { self.onscreen_ofx_slider_positions.get(&dynamic_key).copied() } else { self.onscreen_slider_positions.get(&node_id).copied() }.unwrap_or(initial);
                    let size = Vec2::new(248.0, 28.0);
                    let left = (image_viewport.left() + image_viewport.width() * position[0]).clamp(image_viewport.left(), (image_viewport.right() - size.x).max(image_viewport.left()));
                    let top = (image_viewport.top() + image_viewport.height() * position[1]).clamp(image_viewport.top(), (image_viewport.bottom() - size.y).max(image_viewport.top()));
                    let rect = Rect::from_min_size(Pos2::new(left, top), size);
                    let track_left = rect.left() + 66.0;
                    let track_right = rect.right() - 54.0;
                    let track_y = rect.center().y;
                    let fraction = ((value as f32 - min) / (max - min).max(f32::EPSILON)).clamp(0.0, 1.0);
                    let marker_x = track_left + (track_right - track_left) * fraction;
                    let painter = ui.painter();
                    painter.text(Pos2::new(rect.left(), track_y), egui::Align2::LEFT_CENTER, &control.label, FontId::proportional(12.0), Color32::WHITE);
                    painter.text(Pos2::new(rect.right(), track_y), egui::Align2::RIGHT_CENTER, format!("{value:.2}"), FontId::proportional(12.0), Color32::WHITE);
                    painter.line_segment([Pos2::new(track_left, track_y), Pos2::new(track_right, track_y)], Stroke::new(2.0, Color32::from_gray(155)));
                    painter.line_segment([Pos2::new(marker_x, track_y - 7.0), Pos2::new(marker_x, track_y + 7.0)], Stroke::new(2.0, Color32::WHITE));
                    let shift = ui.ctx().input(|input| input.modifiers.shift);
                    if shift {
                        let response = ui.interact(rect, egui::Id::unique(("onscreen-slider-shift", node_id, control.parameter.as_str())), Sense::click_and_drag());
                        if response.dragged() {
                            let delta = ui.ctx().input(|input| input.pointer.delta());
                            let next = Self::onscreen_control_drag_position(position, delta, image_viewport);
                            if next != position {
                                if matches!(&current, NodeOp::Ofx { .. }) { self.onscreen_ofx_slider_positions.insert(dynamic_key.clone(), next); }
                                else { self.onscreen_slider_positions.insert(node_id, next); }
                            }
                        }
                    } else {
                        let response = ui.interact(Rect::from_min_max(Pos2::new(track_left - 6.0, rect.top()), Pos2::new(track_right + 6.0, rect.bottom())), egui::Id::unique(("onscreen-slider-value", node_id, control.parameter.as_str())), Sense::click_and_drag());
                        if response.drag_started() {
                            self.onscreen_drag = Self::onscreen_parameter_value(&current, &control.parameter).map(|expected| OnscreenDrag { node: node_id, parameter: control.parameter.clone(), expected, rejected: false });
                        }
                        if response.dragged() || response.clicked() {
                            if let Some(pointer) = ui.ctx().pointer_hover_pos() {
                                let fraction = ((pointer.x - track_left) / (track_right - track_left)).clamp(0.0, 1.0);
                                let value = (((min + fraction * (max - min)) * 1000.0).round() / 1000.0).clamp(min, max);
                                let next = match Self::onscreen_parameter_value(&current, &control.parameter) {
                                    Some(Value::Number(number)) if number.is_i64() => json!(value.round() as i64),
                                    Some(Value::Number(number)) if number.is_u64() => json!(value.max(0.0).round() as u64),
                                    _ => json!(value),
                                };
                                self.apply_onscreen_change(node_id, &control.parameter, next, response.dragged());
                            }
                        }
                    }
                }
                OnscreenControlKind::Color => {
                    let Some(mut value) = Self::onscreen_parameter_value(&current, &control.parameter) else { continue; };
                    let Some((channels, length)) = Self::ofx_color_channels(&value) else { continue; };
                    let initial = control.default_position.unwrap_or([0.12, 0.12]);
                    let dynamic_key = (node_id, control.parameter.clone());
                    let position = self.onscreen_ofx_slider_positions.get(&dynamic_key).copied().unwrap_or(initial);
                    let size = Vec2::new(248.0, 28.0);
                    let left = (image_viewport.left() + image_viewport.width() * position[0]).clamp(image_viewport.left(), (image_viewport.right() - size.x).max(image_viewport.left()));
                    let top = (image_viewport.top() + image_viewport.height() * position[1]).clamp(image_viewport.top(), (image_viewport.bottom() - size.y).max(image_viewport.top()));
                    let rect = Rect::from_min_size(Pos2::new(left, top), size);
                    let center_y = rect.center().y;
                    let component = |index: usize| (channels[index].clamp(0.0, 1.0) * 255.0).round() as u8;
                    let label = channels.iter().map(|channel| format!("{channel:.2}")).collect::<Vec<_>>().join(" ");
                    ui.painter().text(Pos2::new(rect.left(), center_y), egui::Align2::LEFT_CENTER, &control.label, FontId::proportional(12.0), Color32::WHITE);
                    ui.painter().text(Pos2::new(rect.right(), center_y), egui::Align2::RIGHT_CENTER, label, FontId::proportional(if length == 3 { 11.0 } else { 10.0 }), Color32::WHITE);
                    let swatch = Rect::from_min_size(Pos2::new(rect.left() + 80.0, rect.top() + 1.0), Vec2::new(30.0, 24.0));
                    if ui.ctx().input(|input| input.modifiers.shift) {
                        let response = ui.interact(rect, egui::Id::unique(("onscreen-color-shift", node_id, control.parameter.as_str())), Sense::click_and_drag());
                        if response.dragged() {
                            let delta = ui.ctx().input(|input| input.pointer.delta());
                            let next = Self::onscreen_control_drag_position(position, delta, image_viewport);
                            if next != position { self.onscreen_ofx_slider_positions.insert(dynamic_key, next); }
                        }
                        ui.painter().rect_filled(swatch.shrink(3.0), egui::CornerRadius::same(3), Color32::from_rgb(component(0), component(1), component(2)));
                    } else {
                        let changed = ui.scope_builder(egui::UiBuilder::new().max_rect(swatch), |ui| Self::ofx_color_field(ui, &mut value)).inner;
                        if changed { self.apply_onscreen_change(node_id, &control.parameter, value, false); }
                    }
                }
                OnscreenControlKind::Checkbox => {
                    let Some(value) = Self::onscreen_parameter_value(&current, &control.parameter).and_then(|value| value.as_bool()) else { continue; };
                    let initial = control.default_position.unwrap_or([0.12, 0.12]);
                    let dynamic_key = (node_id, control.parameter.clone());
                    let position = if matches!(&current, NodeOp::Ofx { .. }) { self.onscreen_ofx_slider_positions.get(&dynamic_key).copied() } else { self.onscreen_slider_positions.get(&node_id).copied() }.unwrap_or(initial);
                    let size = Vec2::new(248.0, 28.0);
                    let left = (image_viewport.left() + image_viewport.width() * position[0]).clamp(image_viewport.left(), (image_viewport.right() - size.x).max(image_viewport.left()));
                    let top = (image_viewport.top() + image_viewport.height() * position[1]).clamp(image_viewport.top(), (image_viewport.bottom() - size.y).max(image_viewport.top()));
                    let rect = Rect::from_min_size(Pos2::new(left, top), size);
                    let center_y = rect.center().y;
                    let painter = ui.painter();
                    painter.text(Pos2::new(rect.left(), center_y), egui::Align2::LEFT_CENTER, &control.label, FontId::proportional(12.0), Color32::WHITE);
                    painter.text(Pos2::new(rect.right(), center_y), egui::Align2::RIGHT_CENTER, if value { "On" } else { "Off" }, FontId::proportional(12.0), Color32::WHITE);
                    let check_rect = Rect::from_center_size(Pos2::new(rect.right() - 50.0, center_y), Vec2::splat(14.0));
                    painter.rect_stroke(check_rect, egui::CornerRadius::same(3), Stroke::new(1.0, Color32::from_gray(220)), egui::StrokeKind::Outside);
                    if value {
                        painter.line_segment([check_rect.left_top() + Vec2::new(3.0, 7.0), check_rect.left_top() + Vec2::new(6.0, 10.0)], Stroke::new(2.0, Color32::from_rgb(128, 220, 128)));
                        painter.line_segment([check_rect.left_top() + Vec2::new(6.0, 10.0), check_rect.left_top() + Vec2::new(12.0, 3.0)], Stroke::new(2.0, Color32::from_rgb(128, 220, 128)));
                    }
                    if ui.ctx().input(|input| input.modifiers.shift) {
                        let response = ui.interact(rect, egui::Id::unique(("onscreen-checkbox-shift", node_id, control.parameter.as_str())), Sense::click_and_drag());
                        if response.dragged() {
                            let delta = ui.ctx().input(|input| input.pointer.delta());
                            let next = Self::onscreen_control_drag_position(position, delta, image_viewport);
                            if next != position {
                                if matches!(&current, NodeOp::Ofx { .. }) { self.onscreen_ofx_slider_positions.insert(dynamic_key, next); }
                                else { self.onscreen_slider_positions.insert(node_id, next); }
                            }
                        }
                    } else {
                        let response = ui.interact(rect, egui::Id::unique(("onscreen-checkbox", node_id, control.parameter.as_str())), Sense::click());
                        if response.clicked() { self.apply_onscreen_change(node_id, &control.parameter, json!(!value), false); }
                    }
                }
                OnscreenControlKind::Dropdown { options } => {
                    let Some(value) = Self::onscreen_parameter_value(&current, &control.parameter).and_then(|value| value.as_str().map(str::to_owned)) else { continue; };
                    let position = control.default_position.unwrap_or([0.12, 0.12]);
                    let top = image_viewport.top() + image_viewport.height() * position[1];
                    let left = image_viewport.left() + image_viewport.width() * position[0];
                    let rect = Rect::from_min_size(Pos2::new(left, top), Vec2::new(230.0, 28.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(control.label.as_str());
                            egui::ComboBox::from_id_salt(("onscreen-dropdown", node_id, control.parameter.as_str())).selected_text(value.as_str()).show_ui(ui, |ui| {
                                for option in &options {
                                    if ui.selectable_label(option.as_str() == value.as_str(), option.as_str()).clicked() { self.apply_onscreen_change(node_id, &control.parameter, json!(option), false); ui.close(); }
                                }
                            });
                        });
                    });
                }
                OnscreenControlKind::Area => {
                    let Some(values) = Self::onscreen_parameter_value(&current, &control.parameter).and_then(|value| value.as_array().cloned()) else { continue; };
                    if values.len() != 4 { continue; }
                    let Some(numbers) = values.iter().map(Value::as_f64).collect::<Option<Vec<_>>>() else { continue; };
                    let start = destination.min + Vec2::new(numbers[0] as f32, numbers[1] as f32) * scale;
                    let end = destination.min + Vec2::new(numbers[2] as f32, numbers[3] as f32) * scale;
                    let rect = Rect::from_two_pos(start, end);
                    ui.painter().rect_stroke(rect, egui::CornerRadius::ZERO, Stroke::new(1.5, Color32::from_rgb(96, 223, 255)), egui::StrokeKind::Outside);
                    ui.painter().text(rect.left_top() + Vec2::new(0.0, -8.0), egui::Align2::LEFT_BOTTOM, &control.label, FontId::proportional(12.0), Color32::WHITE);
                    let response = ui.interact(rect.expand(5.0), egui::Id::unique(("onscreen-area", node_id, control.parameter.as_str())), Sense::click_and_drag());
                    if response.drag_started() {
                        self.onscreen_drag = Self::onscreen_parameter_value(&current, &control.parameter).map(|expected| OnscreenDrag { node: node_id, parameter: control.parameter.clone(), expected, rejected: false });
                    }
                    if response.dragged() {
                        let delta = ui.ctx().input(|input| input.pointer.delta()) / scale;
                        let next = [numbers[0] + f64::from(delta.x), numbers[1] + f64::from(delta.y), numbers[2] + f64::from(delta.x), numbers[3] + f64::from(delta.y)];
                        self.apply_onscreen_change(node_id, &control.parameter, json!(next), true);
                    }
                }
            }
        }
    }

    fn set_viewer_divisor(&mut self, ctx: &egui::Context, divisor: u32) {
        if !matches!(divisor, 1 | 2 | 4) || self.viewer_divisor == divisor { return; }
        self.viewer_divisor = divisor;
        self.save_preference("viewer_divisor", json!(divisor));
        self.cancel_viewer_render();
        self.viewer_aborted = None;
        self.viewer_failure_gate.clear();
        if let Some(session) = &mut self.effect_session { session.invalidate_raster_preview(); }
        if let Some(session) = &mut self.composition { session.invalidate_preview(); }
        self.dirty = true;
        ctx.request_repaint();
    }

    fn viewer(&mut self, ui: &mut egui::Ui) {
        if let Some(node) = self.viewer_node { self.bind_node_timeline(node); }
        ui.horizontal(|ui| {
            let graph = self.snapshot();
            let active_viewer = graph.nodes().iter().filter(|node| matches!(node.op, NodeOp::Viewer)).position(|node| self.viewer_node == Some(node.id)).map(|index| index + 1).unwrap_or(1);
            if let Some(temporary) = self.temporary_viewer.as_ref() {
                if let Some(id) = self.diagnostic_viewer { ui.strong(format!("Diagnostics #{id}: {}", temporary.source_name)); }
                else { ui.strong(format!("V Preview: {} #{}", temporary.source_name, temporary.source)); }
            } else if let Some((id, name)) = Self::selected_spatial_source(&graph, self.selected)
                .and_then(|id| graph.node(id).map(|node| (id, node.name.clone()))) {
                ui.strong(format!("Spatial Preview: {name} #{id}"));
            } else if self.effect_session.is_some() {
                if ui.selectable_label(self.remote_selected_viewer.is_none(), "Img").clicked() {
                    self.remote_selected_viewer = None;
                    self.cancel_viewer_render();
                    self.preview = self.remote_source_preview.clone();
                    self.viewer_dimensions = self.remote_source_size;
                    self.viewer_source_area = None;
                    self.dirty = false;
                }
            } else {
                ui.strong(format!("Viewer{active_viewer}"));
            }
            ui.separator();
            let mut viewer_index = 0;
            for node in graph.nodes().iter().filter(|node| matches!(node.op, NodeOp::Viewer) || (self.effect_session.is_none() && matches!(node.op, NodeOp::Output | NodeOp::Write { .. }))) {
                let label = if matches!(node.op, NodeOp::Viewer) {
                    viewer_index += 1;
                    format!("{} {}", if viewer_index == 10 { 0 } else { viewer_index }, node.name)
                } else { node.name.clone() };
                let active = if self.effect_session.is_some() { self.remote_selected_viewer == Some(node.id) } else { self.viewer_node == Some(node.id) };
                if ui.selectable_label(active, label).clicked() {
                    if self.effect_session.is_some() { self.remote_selected_viewer = Some(node.id); }
                    else { self.viewer_node = Some(node.id); self.diagnostic_viewer = None; self.temporary_viewer = None; }
                    self.dirty = true;
                }
            }
            ui.separator();
            ui.menu_button(self.viewer_channels, |ui| {
                for channel in ["RGB", "R", "G", "B", "A", "Y"] {
                    if ui.selectable_label(self.viewer_channels == channel, channel).clicked() {
                        self.viewer_channels = channel;
                        self.save_preference("viewer_channels", json!(channel));
                        self.dirty = self.effect_session.is_none() || self.remote_selected_viewer.is_some() || self.temporary_viewer.is_some();
                        ui.close();
                    }
                }
            });
            ui.menu_button(if self.viewer_fit { "Fit".to_owned() } else { format!("{:.0}%", self.viewer_zoom * 100.0) }, |ui| {
                if ui.selectable_label(self.viewer_fit, "Fit").clicked() {
                    self.viewer_fit = true;
                    self.viewer_pan = Vec2::ZERO;
                    ui.close();
                }
                for (label, zoom) in [("25%", 0.25_f32), ("50%", 0.5), ("100%", 1.0), ("200%", 2.0)] {
                    if ui.selectable_label(!self.viewer_fit && (self.viewer_zoom - zoom).abs() < 0.001, label).clicked() {
                        self.viewer_fit = false;
                        self.viewer_zoom = zoom;
                        self.viewer_pan = Vec2::ZERO;
                        ui.close();
                    }
                }
            });
            ui.menu_button(match self.viewer_divisor { 2 => "1/2", 4 => "1/4", _ => "Full" }, |ui| {
                for (label, divisor) in [("Full    Ctrl+1", 1), ("1/2    Ctrl+2", 2), ("1/4    Ctrl+3", 4)] {
                    if ui.selectable_label(self.viewer_divisor == divisor, label).clicked() {
                        self.set_viewer_divisor(ui.ctx(), divisor);
                        ui.close();
                    }
                }
            });
            if self.viewer_dimensions != [0, 0] {
                let [w, h] = self.viewer_dimensions;
                if self.viewer_divisor == 1 { ui.weak(format!("{w} × {h}")); }
                else if let Some(texture) = &self.preview { let [pw, ph] = texture.size(); ui.weak(format!("{w} × {h}  ({pw} × {ph})")); }
                else { ui.weak(format!("{w} × {h}")); }
            }
            if ui.small_button("Refresh").clicked() {
                if let Some(session) = &self.effect_session {
                    match session.request_raster() {
                        Ok(()) => self.status = "AniCraft source raster refresh requested".into(),
                        Err(error) => self.status = error,
                    }
                }
                self.viewer_aborted = None; self.viewer_failure_gate.clear(); self.dirty = true;
            }
        });
        ui.separator();
        let (viewport, response) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        if response.hovered() && self.viewer_server.has_work() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Progress);
            if !ui.ctx().egui_wants_keyboard_input() && ui.ctx().input(|input| input.key_pressed(egui::Key::Escape)) {
                self.playing = false;
                self.viewer_space_held = false;
                self.viewer_aborted = Some((self.timeline_channel.frame(), self.last_output_key.clone()));
                self.cancel_viewer_render();
                self.dirty = false;
                ui.ctx().request_repaint();
            }
        }
        let space_start_allowed = Self::canvas_owns_pointer(ui, viewport) && !ui.ctx().egui_wants_keyboard_input();
        let (space_pressed, space_down, no_modifiers) = ui.ctx().input(|input| (
            input.key_pressed(egui::Key::Space),
            input.key_down(egui::Key::Space),
            !input.modifiers.ctrl && !input.modifiers.alt && !input.modifiers.shift && !input.modifiers.command,
        ));
        if Self::viewer_space_action(self.viewer_space_held, space_pressed, space_down, space_start_allowed && no_modifiers) == ViewerSpaceAction::Start {
            self.viewer_space_held = true;
            self.playing = true;
            self.viewer_aborted = None;
            self.play_direction = 1;
            self.last_playback_step = Instant::now();
            ui.ctx().request_repaint();
        }
        if Self::canvas_owns_pointer(ui, viewport) && !ui.ctx().egui_wants_keyboard_input() {
            let divisor = ui.ctx().input(|input| {
                if !input.modifiers.ctrl || input.modifiers.shift || input.modifiers.alt { return None; }
                [(egui::Key::Num1, 1), (egui::Key::Num2, 2), (egui::Key::Num3, 4)].into_iter().find_map(|(key, divisor)| input.key_pressed(key).then_some(divisor))
            });
            if let Some(divisor) = divisor { self.set_viewer_divisor(ui.ctx(), divisor); }
        }
        if response.hovered() && !ui.ctx().egui_wants_keyboard_input() {
            let keys = [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5, egui::Key::Num6, egui::Key::Num7, egui::Key::Num8, egui::Key::Num9, egui::Key::Num0];
            let pressed_index = ui.ctx().input(|input| {
                if input.modifiers.ctrl || input.modifiers.alt || input.modifiers.shift || input.modifiers.command { return None; }
                keys.iter().position(|key| input.key_pressed(*key))
            });
            if let Some(index) = pressed_index {
                if let Some(id) = Self::viewer_shortcut_target(&self.snapshot(), index) {
                    if self.effect_session.is_some() { self.remote_selected_viewer = Some(id); }
                    else { self.viewer_node = Some(id); }
                    self.dirty = true;
                    ui.ctx().request_repaint();
                }
            }
        }
        if self.effect_session.is_some() && response.hovered() && !ui.ctx().egui_wants_keyboard_input() && ui.ctx().input(|input| input.key_pressed(egui::Key::Backtick) && !input.modifiers.ctrl && !input.modifiers.alt && !input.modifiers.shift && !input.modifiers.command) {
            self.remote_selected_viewer = None;
            self.temporary_viewer = None;
            self.preview = self.remote_source_preview.clone();
            self.viewer_dimensions = self.remote_source_size;
            self.viewer_source_area = None;
            self.viewer_fit = true;
            self.viewer_pan = Vec2::ZERO;
            self.dirty = false;
            ui.ctx().request_repaint();
        }
        if self.effect_session.is_some() && Self::canvas_owns_pointer(ui, viewport) && !ui.ctx().egui_wants_keyboard_input() && ui.ctx().input(|input| input.key_pressed(egui::Key::C) && !input.modifiers.ctrl && !input.modifiers.alt && !input.modifiers.shift && !input.modifiers.command) {
            self.viewer_background_picker_position = ui.ctx().pointer_hover_pos().unwrap_or(viewport.center());
            self.show_viewer_background_picker = true;
        }
        let painter = ui.painter_at(viewport);
        let color = self.viewer_background_rgb.map(|component| (component.clamp(0.0, 1.0) * 255.0).round() as u8);
        let background = if self.effect_session.is_some() { Color32::from_rgb(color[0], color[1], color[2]) } else { Color32::BLACK };
        painter.rect_filled(viewport, egui::CornerRadius::ZERO, background);
        let Some(texture) = self.preview.as_ref() else {
            painter.text(viewport.center(), egui::Align2::CENTER_CENTER, if self.effect_session.is_some() { "Waiting for source raster from AniCraft" } else { "Connect a Read or Background to Viewer" }, FontId::proportional(14.0), Color32::LIGHT_GRAY);
            self.timeline_overlay(ui, viewport);
            return;
        };
        let image_viewport = if self.timeline_pinned {
            let timeline_height = Self::timeline_height(viewport);
            if self.timeline_at_top { Rect::from_min_max(Pos2::new(viewport.left(), viewport.top() + timeline_height), viewport.right_bottom()) }
            else { Rect::from_min_max(viewport.min, Pos2::new(viewport.right(), viewport.bottom() - timeline_height)) }
        } else { viewport };
        let physical_size = Vec2::new(self.viewer_dimensions[0].max(1) as f32, self.viewer_dimensions[1].max(1) as f32);
        let fit_factor = (image_viewport.width() / physical_size.x).min(image_viewport.height() / physical_size.y).max(0.01);
        let pointer = ui.ctx().pointer_hover_pos();
        let hovered = Self::canvas_owns_pointer(ui, image_viewport);
        let (scroll, middle_down, middle_pressed, delta) = ui.ctx().input(|input| (input.smooth_scroll_delta.y, input.pointer.middle_down(), input.pointer.button_pressed(egui::PointerButton::Middle), input.pointer.delta()));
        if hovered && scroll.abs() > f32::EPSILON {
            let previous = if self.viewer_fit { fit_factor } else { self.viewer_zoom };
            let next = (previous * (scroll * 0.002).exp()).clamp(0.05, 16.0);
            if let Some(pointer) = pointer {
                self.viewer_pan += (pointer - image_viewport.center() - self.viewer_pan) * (1.0 - next / previous);
            }
            self.viewer_zoom = next;
            self.viewer_fit = false;
        }
        self.viewer_middle_pan = Self::middle_drag_allowed(self.viewer_middle_pan, hovered, middle_pressed, middle_down);
        if self.viewer_middle_pan {
            if self.viewer_fit { self.viewer_fit = false; self.viewer_zoom = fit_factor; }
            self.viewer_pan += delta;
        }
        let display_scale = if self.viewer_fit { fit_factor } else { self.viewer_zoom };
        let displayed = physical_size * display_scale;
        let destination = Rect::from_center_size(image_viewport.center() + self.viewer_pan, displayed);
        painter.image(texture.id(), destination, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        let full_destination = Self::viewer_source_destination(destination, self.viewer_source_area, display_scale);
        if let Some(session) = &self.effect_session {
            let fallback_dimensions = if self.remote_source_size.contains(&0) { self.viewer_dimensions } else { self.remote_source_size };
            let region = session.layer_bounds().map(|bounds| (bounds, 1.0 / 3.0)).or_else(|| Self::remote_result_bounds(&self.snapshot(), fallback_dimensions).map(|bounds| (bounds, 1.5 / 2.0)));
            if let Some(([left, top, right, bottom], line_width)) = region {
                if left < right && top < bottom {
                    let boundary = Rect::from_min_max(full_destination.min + Vec2::new(left as f32, top as f32) * display_scale, full_destination.min + Vec2::new(right as f32, bottom as f32) * display_scale);
                    Self::paint_dashed_raster_boundary(&painter, boundary, line_width);
                }
            }
        }
        self.viewer_polycurve_picker(ui, image_viewport);
        self.onscreen_controls(ui, image_viewport, full_destination, display_scale);
        self.timeline_overlay(ui, viewport);
    }

    fn timeline_height(viewport: Rect) -> f32 {
        62.0_f32.min(viewport.height() * 0.45)
    }

    fn timeline_overlay(&mut self, ui: &mut egui::Ui, viewport: Rect) {
        let height = Self::timeline_height(viewport);
        let top = if self.timeline_at_top { viewport.top() } else { viewport.bottom() - height };
        let timeline_rect = Rect::from_min_size(Pos2::new(viewport.left(), top), Vec2::new(viewport.width(), height));
        let pointer = ui.ctx().pointer_hover_pos();
        let edge = if self.timeline_at_top { viewport.top() + 18.0 } else { viewport.bottom() - 18.0 };
        let near_edge = pointer.is_some_and(|point| viewport.contains(point) && if self.timeline_at_top { point.y <= edge } else { point.y >= edge });
        if near_edge { self.timeline_visible = true; }
        if !self.timeline_pinned && !near_edge && !pointer.is_some_and(|point| self.timeline_visible && timeline_rect.contains(point)) { self.timeline_visible = false; }
        if !self.timeline_visible && !self.timeline_pinned { return; }
        ui.scope_builder(egui::UiBuilder::new().max_rect(timeline_rect), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::Frame::NONE.fill(Color32::from_rgba_unmultiplied(39, 39, 41, 247)).inner_margin(0.0).show(ui, |ui| {
                ui.set_width(timeline_rect.width().max(80.0));
                ui.set_min_height(timeline_rect.height());
                self.timeline(ui);
            });
        });
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let settings = self.controller.lock().expect("controller lock").settings().clone();
        let first = settings.first_frame;
        let last = settings.last_frame.max(first + 1);
        let initial_frame = self.timeline_channel.frame();
        let width = ui.available_width().max(80.0);
        let (ruler, response) = ui.allocate_exact_size(Vec2::new(width, 37.0), Sense::click_and_drag());
        let painter = ui.painter_at(ruler);
        painter.rect_filled(ruler, egui::CornerRadius::ZERO, Color32::from_rgb(46, 47, 49));
        let inner = ruler.shrink2(Vec2::new(10.0, 1.0));
        let frames = (last - first) as f32;
        let x_at = |frame: i32| inner.left() + (frame - first) as f32 / frames * inner.width();
        let available_ticks = (inner.width() / 65.0).max(2.0);
        let rough_step = (frames / available_ticks).ceil().max(1.0) as i32;
        let step = [1, 2, 5, 10, 20, 25, 50, 100, 200, 500, 1000, 2000, 5000, 10000].into_iter().find(|candidate| *candidate >= rough_step).unwrap_or(10000);
        let baseline = ruler.top() + 23.0;
        painter.line_segment([Pos2::new(inner.left(), baseline), Pos2::new(inner.right(), baseline)], Stroke::new(1.0, Color32::from_gray(145)));
        let mut tick = first;
        while tick <= last {
            let x = x_at(tick);
            painter.line_segment([Pos2::new(x, baseline), Pos2::new(x, baseline + 6.0)], Stroke::new(1.0, Color32::from_gray(170)));
            painter.text(Pos2::new(x, baseline - 2.0), egui::Align2::CENTER_BOTTOM, tick.to_string(), FontId::monospace(9.0), Color32::LIGHT_GRAY);
            let next = tick.saturating_add(step);
            if next <= tick { break; }
            tick = next;
        }
        let time = self.timeline_channel.time();
        let marker = inner.left() + ((time.clamp(f64::from(first), f64::from(last))-f64::from(first))/f64::from(last-first)) as f32 * inner.width();
        painter.text(Pos2::new(marker + 7.0, ruler.top() + 4.0), egui::Align2::LEFT_TOP, if time.fract()==0.0 {format!("{time:.0}")} else {format!("{time:.3}")}, FontId::monospace(9.0), Color32::from_rgb(255, 190, 84));
        if let Some(pointer) = ui.ctx().pointer_hover_pos().filter(|pointer| ruler.contains(*pointer)) {
            let candidate = (first as f32 + (pointer.x - inner.left()).clamp(0.0, inner.width()) / inner.width() * frames).round() as i32;
            let x = x_at(candidate);
            painter.rect_filled(Rect::from_min_max(Pos2::new(x - 2.0, ruler.top() + 15.0), Pos2::new(x + 2.0, ruler.bottom())), egui::CornerRadius::ZERO, Color32::from_rgba_unmultiplied(255, 191, 55, 92));
            painter.text(Pos2::new(x, ruler.top() + 1.0), egui::Align2::CENTER_TOP, candidate.to_string(), FontId::monospace(9.0), Color32::YELLOW);
        }
        painter.line_segment([Pos2::new(marker, ruler.top() + 2.0), Pos2::new(marker, ruler.bottom() - 2.0)], Stroke::new(1.6, Color32::from_rgb(255, 167, 53)));
        painter.circle_filled(Pos2::new(marker, baseline + 6.0), 4.0, Color32::from_rgb(255, 167, 53));
        if response.clicked() || response.dragged() {
            if let Some(pointer) = response.interact_pointer_pos() {
                self.set_timeline_frame((first as f32 + (pointer.x - inner.left()).clamp(0.0, inner.width()) / inner.width() * frames).round() as i32);
                self.playing = false;
            }
        }
        ui.horizontal(|ui| {
            let pin_icon = if self.timeline_pinned { "pin-fill" } else { "pin" };
            if self.icon_assets.button(ui, pin_icon, 14.0).on_hover_text(if self.timeline_pinned { "Unpin timeline" } else { "Pin timeline" }).clicked() {
                self.timeline_pinned = !self.timeline_pinned;
            }
            let controls_width = 312.0;
            if ui.available_width() > controls_width { ui.add_space((ui.available_width() - controls_width) * 0.5); }
            if ui.small_button("|<").clicked() { self.set_timeline_frame(first); self.playing = false; }
            if ui.small_button("<").clicked() { self.set_timeline_frame((self.timeline_channel.frame() - 1).max(first)); self.playing = false; }
            if self.icon_assets.button(ui, "play-reverse", 14.0).on_hover_text(if self.playing && self.play_direction < 0 { "Stop reverse playback" } else { "Play backwards" }).clicked() {
                if self.playing && self.play_direction < 0 { self.playing = false; } else { self.playing = true; self.viewer_aborted = None; self.play_direction = -1; }
                self.last_playback_step = Instant::now();
            }
            let mut current_frame = self.timeline_channel.frame();
            let frame_control = ui.add(egui::DragValue::new(&mut current_frame).range(first..=last).speed(1.0));
            if self.playing && (frame_control.clicked() || frame_control.drag_started() || (frame_control.hovered() && ui.ctx().input(|input| input.pointer.primary_pressed()))) {
                self.playing = false;
                self.viewer_space_held = false;
            }
            if frame_control.changed() { self.set_timeline_frame(current_frame); }
            if self.icon_assets.button(ui, "play", 14.0).on_hover_text(if self.playing && self.play_direction > 0 { "Stop playback" } else { "Play forwards" }).clicked() {
                if self.playing && self.play_direction > 0 { self.playing = false; } else { self.playing = true; self.viewer_aborted = None; self.play_direction = 1; }
                self.last_playback_step = Instant::now();
            }
            if ui.small_button(">").clicked() { self.set_timeline_frame((self.timeline_channel.frame() + 1).min(last)); self.playing = false; }
            if ui.small_button(">|").clicked() { self.set_timeline_frame(last); self.playing = false; }
            ui.weak(format!("{first}–{last} · {:.0} fps", settings.frame_rate));
        });
        if initial_frame != self.timeline_channel.frame() { self.dirty = true; }
    }

    fn timeline_position_changed(&mut self) {
        self.viewer_aborted = None;
        if let Ok(mut controller) = self.controller.lock() { controller.execute("tweak.clear", &Value::Null).ok(); }
        self.cancel_viewer_render();
        self.viewer_failure_gate.clear();
        self.dirty = true;
    }

    fn set_timeline_frame(&mut self, frame: i32) {
        if self.timeline_channel.set_frame(frame) { self.timeline_position_changed(); }
    }

    fn set_timeline_time(&mut self, time: f64) {
        if self.timeline_channel.set_time(time) { self.timeline_position_changed(); }
    }

    fn bind_node_timeline(&mut self, node: NodeId) -> FrameChanged {
        if !self.node_timeline_subscriptions.contains_key(&node) {
            let subscription = self.timeline_channel.subscribe();
            self.node_timeline_subscriptions.insert(node, subscription);
        }
        let subscription = self.node_timeline_subscriptions.get(&node).expect("timeline subscription");
        while let Ok(event) = subscription.receiver.try_recv() {
            self.node_timeline_events.insert(node, event);
        }
        self.node_timeline_events.get(&node).copied().unwrap_or_else(|| self.timeline_channel.current())
    }

    fn release_inactive_timeline_subscriptions(&mut self) {
        let selected = self.selected;
        let viewer = self.viewer_node;
        let obsolete: Vec<NodeId> = self.node_timeline_subscriptions.keys().copied().filter(|node| Some(*node) != selected && Some(*node) != viewer && !self.pinned_inspectors.contains(node)).collect();
        for node in obsolete {
            if let Some(subscription) = self.node_timeline_subscriptions.remove(&node) { self.timeline_channel.unsubscribe(subscription.id); }
            self.node_timeline_events.remove(&node);
        }
    }

    fn advance_playback(&mut self, ctx: &egui::Context) {
        if !self.playing { return; }
        if self.viewer_server.has_work() { ctx.request_repaint_after(Duration::from_millis(16)); return; }
        let settings = self.controller.lock().expect("controller lock").settings().clone();
        let interval = Duration::from_secs_f32(1.0 / settings.frame_rate);
        if self.last_playback_step.elapsed() >= interval {
            let current = self.timeline_channel.frame();
            let next = if self.play_direction < 0 { if current > settings.first_frame { current - 1 } else { settings.last_frame } } else if current < settings.last_frame { current + 1 } else { settings.first_frame };
            self.set_timeline_frame(next);
            self.last_playback_step = Instant::now();
            self.dirty = true;
        }
        ctx.request_repaint_after(interval);
    }

    fn console(&mut self, ui: &mut egui::Ui) {
        let source = self.python_editor.show(ui, &mut self.console_log);
        if let Some(source) = source {
            if source.trim().is_empty() { return; }
            self.console_log.push_str("\n>>> ");
            self.console_log.push_str(&source);
            self.console_log.push('\n');
            #[cfg(feature = "python")]
            if let Some(host) = self.python.as_ref() {
                match host.eval(&source) {
                    Ok(output) => self.console_log.push_str(&output),
                    Err(error) => self.console_log.push_str(&format!("{error}\n")),
                }
            } else {
                self.console_log.push_str("Python unavailable; check COMPOSECRAFT_PYTHON_HOME\n");
            }
            #[cfg(not(feature = "python"))]
            self.console_log.push_str("Python feature disabled at build time\n");
            if self.console_log.len() > 1024 * 1024 {
                let mut at = self.console_log.len() - 512 * 1024;
                while !self.console_log.is_char_boundary(at) { at += 1; }
                self.console_log.drain(..at);
            }
            ui.ctx().request_repaint();
        }
    }

    fn merge_operation_label(operation: MergeOperation) -> &'static str {
        match operation {
            MergeOperation::Over => "Over",
            MergeOperation::OnTop => "On Top",
            MergeOperation::Transient => "Transient",
            MergeOperation::Behind => "Behind",
            MergeOperation::Plus => "Plus",
            MergeOperation::Multiply => "Multiply",
            MergeOperation::Screen => "Screen",
            MergeOperation::Difference => "Difference",
        }
    }

    fn node_kind(op: &NodeOp) -> &'static str {
        match op {
            NodeOp::Solid { .. } => "Solid",
            NodeOp::Blur { .. } => "Blur",
            NodeOp::Background { .. } => "Background",
            NodeOp::Checkerboard { .. } => "Checkerboard",
            NodeOp::Pattern { .. } => "Pattern",
            NodeOp::VectorField { .. } => "Vector Field",
            NodeOp::Displace { .. } => "Displace",
            NodeOp::Fit { .. } => "Fit",
            NodeOp::ImageInput => "Image Input",
            NodeOp::ExternalSource { .. } => "ExternalSource",
            NodeOp::CurveSelect { .. } => "CurveSelect",
            NodeOp::DataFilter { .. } => "DataFilter",
            NodeOp::DataMerge { .. } => "DataMerge",
            NodeOp::Point { .. } => "Point",
            NodeOp::ParticleEmit { .. } => "Particle Emit",
            NodeOp::ParticleSimulate { .. } => "Particle Simulate",
            NodeOp::ParticleModify { .. } => "Particle Modify",
            NodeOp::ParticleRender { .. } => "Particle Render",
            NodeOp::Push { .. } => "Push",
            NodeOp::Pull { .. } => "Pull",
            NodeOp::Read { .. } => "Read",
            NodeOp::Exposure { .. } => "Exposure",
            NodeOp::AnimCurve { .. } => "AnimCurve",
            NodeOp::Invert => "Invert",
            NodeOp::Pan { .. } => "Pan",
            NodeOp::Transform { .. } => "Transform",
            NodeOp::Crop { .. } => "Crop",
            NodeOp::Shape { .. } => "Shape",
            NodeOp::Ramp { .. } => "Gradient",
            NodeOp::PolyCurve { .. } => "PolyCurve",
            NodeOp::CurveRegion { .. } => "Region",
            NodeOp::SdfMeta { .. } => "SDF Meta",
            NodeOp::Grade { .. } => "Grade",
            NodeOp::ColorCorrect { .. } => "ColorCorrect",
            NodeOp::Over => "Over",
            NodeOp::Merge { .. } => "Merge",
            NodeOp::ChannelMath { .. } => "ChannelMath",
            NodeOp::RasterMix { .. } => "RasterMix",
            NodeOp::ChannelShuffle { .. } => "ChannelShuffle",
            NodeOp::AlphaMult { .. } => "AlphaMult",
            NodeOp::Flip { .. } => "Flip",
            NodeOp::FourPoints { .. } => "4Points",
            NodeOp::Symmetry { .. } => "Symmetry",
            NodeOp::Line { .. } => "Line",
            NodeOp::Viewer => "Viewer",
            NodeOp::Output => "Output",
            NodeOp::Write { .. } => "Write",
            NodeOp::Placeholder { .. } => "Placeholder",
            NodeOp::Container { .. } => "Container",
            NodeOp::ContainerInput { .. } => "Input",
            NodeOp::ContainerOutput { .. } => "Output",
            NodeOp::Ofx { .. } => "OpenFX",
        }
    }

    fn spline_widget(ui: &mut egui::Ui, id: (NodeId, &'static str), profile: &mut Profile, low: f64, high: f64) -> bool {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(32.0), 104.0), Sense::click());
        let plot = rect.shrink(8.0);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, egui::CornerRadius::same(4), Color32::from_gray(22));
        let pos = |x: f64, y: f64| Pos2::new(plot.left() + plot.width() * x as f32, plot.bottom() - plot.height() * ((y-low)/(high-low)) as f32);
        let unpos = |p: Pos2| [((p.x-plot.left())/plot.width()).clamp(0.0,1.0) as f64, low+(high-low)*((plot.bottom()-p.y)/plot.height()).clamp(0.0,1.0) as f64];
        for i in 0..=4 { let x = i as f64 / 4.0; painter.line_segment([pos(x,low),pos(x,high)],Stroke::new(0.5,Color32::from_gray(55))); let y = low+(high-low)*x; painter.line_segment([pos(0.0,y),pos(1.0,y)],Stroke::new(0.5,Color32::from_gray(55))); }
        for i in 0..128 { let a = i as f64/128.0; let b = (i+1) as f64/128.0; painter.line_segment([pos(a,profile.at(a)),pos(b,profile.at(b))], Stroke::new(1.5,Color32::from_rgb(105,210,165))); }
        let mut changed = false;
        let mut remove = None;
        let n = profile.points.len();
        for i in 0..n {
            let p = profile.points[i];
            let center = pos(p[0],p[1]);
            let handle = ui.interact(Rect::from_center_size(center,Vec2::splat(15.0)),egui::Id::unique((id,i)),Sense::click_and_drag());
            painter.circle_filled(center,4.0,Color32::WHITE);
            if handle.dragged() { if let Some(pointer) = ui.ctx().pointer_hover_pos() {
                let mut next = unpos(pointer);
                next[0] = if i == 0 || i+1 == n { p[0] } else { { let lo=profile.points[i-1][0]+0.000001; let hi=profile.points[i+1][0]-0.000001; if lo <= hi { next[0].clamp(lo,hi) } else { p[0] } } };
                if next != p { profile.points[i] = next; changed = true; }
            } }
            if handle.secondary_clicked() && i > 0 && i+1 < n { remove = Some(i); }
        }
        if let Some(i) = remove { profile.points.remove(i); changed = true; }
        let mut add = if response.double_clicked() { response.interact_pointer_pos().map(unpos) } else { None };
        ui.horizontal(|ui| {
            if ui.button("+ Point").clicked() { if let Some(pair) = profile.points.windows(2).max_by(|a,b| (a[1][0]-a[0][0]).total_cmp(&(b[1][0]-b[0][0]))) { let x = (pair[0][0]+pair[1][0])*0.5; add = Some([x,profile.at(x)]); } }

        });
        if let Some(p) = add { if profile.points.len() < 128 && p[0] > 0.00001 && p[0] < 0.99999 && profile.points.iter().all(|v| (v[0]-p[0]).abs() >= 0.00001) { let i=profile.points.partition_point(|v| v[0] < p[0]); profile.points.insert(i,p); changed = true; } }
        changed
    }

    fn curve_tune(&mut self, ui: &mut egui::Ui, id: NodeId) {
        let Some(node) = self.snapshot().node(id).cloned() else { return; };
        let mut op = node.op;
        let NodeOp::PolyCurve { curve, curve_source, extra_curves, .. } = &mut op else { return; };
        let active = self.active_polycurve.get(&id).copied().unwrap_or(0).min(extra_curves.len());
        if active == 0 && *curve_source == CurveSource::Input { return; }
        let curve = if active == 0 { curve } else { &mut extra_curves[active - 1].curve };
        let Some(style) = &mut curve.colored else { return; };
        let domains = [("Parameter", Domain::Parameter),("Arc length",Domain::Length)];
        let mut changed = false;
        ui.horizontal(|ui| { ui.label("Color interpolation"); changed |= Self::enum_dropdown(ui,(id,"color-mode"),&mut style.interpolation,&[("RGB",ColorMode::Rgb),("HSV",ColorMode::Hsv)]); });
        ui.horizontal(|ui| { ui.label("Color domain"); changed |= Self::enum_dropdown(ui,(id,"gradient-domain"),&mut style.gradient_domain,&domains); });
        ui.separator();
        ui.horizontal(|ui| { ui.label("Width ×"); changed |= Self::enum_dropdown(ui,(id,"width-domain"),&mut style.width_domain,&domains); });
        changed |= Self::spline_widget(ui,(id,"width-profile"),&mut style.width,0.0,2.0);
        ui.separator();
        ui.horizontal(|ui| { ui.label("Offset domain"); changed |= Self::enum_dropdown(ui,(id,"offset-domain"),&mut style.offset_domain,&domains); });
        ui.horizontal(|ui| { ui.label("Offset amount (px)"); if Self::number_field(ui,(id,"offset-amount"),&mut style.offset_amount) { style.offset_amount = style.offset_amount.clamp(-1e6,1e6); changed = true; } });
        changed |= Self::spline_widget(ui,(id,"offset-profile"),&mut style.offset,-1.0,1.0);
        ui.separator();
        ui.label("Opacity across stroke");
        changed |= Self::spline_widget(ui,(id,"opacity-profile"),&mut style.opacity,0.0,1.0);
        ui.separator();
        ui.label("Opacity along curve");
        changed |= Self::spline_widget(ui,(id,"length-opacity-profile"),&mut style.length_opacity,0.0,1.0);
        if changed && self.command("graph.set_op",json!({"id":id,"op":op})).is_some() { self.dirty = true; }
    }

    fn load_polycurve_bundle(path: &str) -> Result<(composition_core::PolyData, composition_core::CurveFile), String> {
        let contents = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        composition_core::parse_polycurve_bundle_json(&contents)
    }

    fn save_polycurve_bundle(path: &str, curve: &composition_core::PolyData, source: Option<&composition_core::CurveFile>, stroke: [f32; 4], width: f32) -> Result<(), String> {
        let payload = composition_core::encode_polycurve_bundle_json(curve, source, stroke, width)?;
        let destination = std::path::Path::new(path);
        let parent = destination.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
        let filename = destination.file_name().ok_or("Curve JSON path must name a file")?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|error| error.to_string())?.as_nanos();
        let temporary = parent.join(format!(".{}.{}-{}.tmp", filename.to_string_lossy(), std::process::id(), stamp));
        let mut handle = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary).map_err(|error| error.to_string())?;
        use std::io::Write;
        if let Err(error) = handle.write_all(payload.as_bytes()).and_then(|_| handle.sync_all()) {
            drop(handle);
            let _ = std::fs::remove_file(&temporary);
            return Err(error.to_string());
        }
        drop(handle);
        if let Err(error) = std::fs::rename(&temporary, destination) {
            let _ = std::fs::remove_file(&temporary);
            return Err(format!("Curve JSON file was not replaced: {error}"));
        }
        Ok(())
    }

    fn generator_properties(ui: &mut egui::Ui, id: NodeId, options: &mut composition_core::GeneratorOptions, show_input_crop: bool) -> bool {
        let mut changed = if show_input_crop { ui.checkbox(&mut options.use_crop, "Use input Crop").changed() } else { false };
        changed |= ui.checkbox(&mut options.apply, "Apply to input").changed();
        if options.apply { changed |= Self::enum_dropdown(ui, (id, "generator-merge"), &mut options.operation, &[("Over", MergeOperation::Over), ("On Top", MergeOperation::OnTop), ("Behind", MergeOperation::Behind), ("Plus", MergeOperation::Plus), ("Multiply", MergeOperation::Multiply), ("Screen", MergeOperation::Screen), ("Difference", MergeOperation::Difference)]); }
        ui.horizontal(|ui| { ui.label("Fallback size"); changed |= Self::number_field(ui, (id, "gen-width"), &mut options.width).then(|| options.width = options.width.clamp(1, 32768)).is_some(); changed |= Self::number_field(ui, (id, "gen-height"), &mut options.height).then(|| options.height = options.height.clamp(1, 32768)).is_some(); });
        changed
    }

    fn enum_dropdown<T: Copy + PartialEq>(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut T, options: &[(&str, T)]) -> bool {
        let label = options.iter().find(|(_, option)| *option == *value).map(|(name, _)| *name).unwrap_or("Choose");
        let mut changed = false;
        egui::ComboBox::from_id_salt(id).selected_text(label).show_ui(ui, |ui| {
            for (name, option) in options {
                changed |= ui.selectable_value(value, *option, *name).changed();
            }
        });
        changed
    }

    /// A single editor for all 25 external Craft Patterns presets. Stores stable
    /// enum variant IDs, never array indices or palette positions.
    fn pattern_settings_editor(ui: &mut egui::Ui, id: NodeId, settings: &mut PatternSettings) -> bool {
        let mut changed = false;
        let presets = composition_core::available_pattern_presets();
        let display = presets.iter().find(|(key, name)| key == &settings.pattern || *name == settings.pattern.as_str()).map(|(_, name)| *name).unwrap_or(settings.pattern.as_str()).to_owned();
        ui.horizontal(|ui| {
            ui.label("Pattern");
            egui::ComboBox::from_id_salt((id, "craft-pattern-preset")).selected_text(display).show_ui(ui, |ui| {
                for (key, label) in &presets {
                    changed |= ui.selectable_value(&mut settings.pattern, key.clone(), *label).changed();
                }
            });
        });
        let fractal = matches!(settings.pattern.as_str(), "Fbm" | "FBM" | "Billow" | "Ridged" | "Turbulence" | "Clouds" | "Marble" | "Wood" | "Bark" | "Grunge");
        ui.horizontal(|ui| {
            ui.label("Seed");
            changed |= Self::number_field(ui, (id, "pattern-seed"), &mut settings.seed);
            ui.label("Octaves");
            changed |= ui.add_enabled(fractal, egui::Slider::new(&mut settings.octaves, 1..=12).show_value(true)).changed();
        });
        changed |= Self::scalar_parameter_row(ui, id, "Frequency", &mut settings.frequency, 0.00001, 0.1, true);
        // Spatial pattern zoom is independent of both Pixel Scale and Displace strength.
        // A log slider makes the full 0.001..1000 range usable while retaining exact entry.
        ui.horizontal(|ui| {
            ui.label("Zoom");
            let mut typed = settings.zoom;
            if Self::number_field(ui, (id, "pattern-zoom"), &mut typed) && typed.is_finite() && (0.001..=1000.0).contains(&typed) {
                settings.zoom = typed;
                changed = true;
            }
            changed |= ui.add_sized([ui.available_width().max(72.0), 18.0],
                egui::Slider::new(&mut settings.zoom, 0.001..=1000.0).logarithmic(true).show_value(false))
                .on_hover_text("Pattern scale: 2.0 means twice as large details; 0.5 means half as large. Does not change Displace strength.")
                .changed();
        });
        // Coordinates: Zoom -> Rotate (degrees) -> Offset (field units).
        changed |= Self::scalar_parameter_row(ui, id, "Rotate (deg)", &mut settings.rotate, -180.0, 180.0, false);
        ui.horizontal(|ui| {
            ui.label("Offset X");
            let mut x = settings.offset[0];
            if Self::number_field(ui, (id, "pattern-offset-x"), &mut x) && x.is_finite() && (-1000000.0..=1000000.0).contains(&x) {
                settings.offset[0] = x;
                changed = true;
            }
            ui.label("Y");
            let mut y = settings.offset[1];
            if Self::number_field(ui, (id, "pattern-offset-y"), &mut y) && y.is_finite() && (-1000000.0..=1000000.0).contains(&y) {
                settings.offset[1] = y;
                changed = true;
            }
        });

        ui.add_enabled_ui(fractal, |ui| {
            changed |= Self::scalar_parameter_row(ui, id, "Lacunarity", &mut settings.lacunarity, 1.0, 4.0, true);
            changed |= Self::scalar_parameter_row(ui, id, "Gain", &mut settings.gain, 0.0, 0.99, false);
        });
        changed |= Self::scalar_parameter_row(ui, id, "Pixel Scale", &mut settings.pixel_scale, 0.01, 4.0, true);
        changed |= Self::scalar_parameter_row(ui, id, "Time (frames)", &mut settings.time, -64.0, 64.0, false);

        let mut periodic = settings.period.is_some();
        if ui.checkbox(&mut periodic, "Periodic X/Y").changed() {
            settings.period = periodic.then_some([256.0, 256.0]);
            changed = true;
        }
        if let Some(period) = &mut settings.period {
            ui.horizontal(|ui| {
                ui.label("Period X");
                if Self::number_field(ui, (id, "period-x"), &mut period[0]) { period[0] = period[0].clamp(0.000001, 1000000.0); changed = true; }
                ui.label("Y");
                if Self::number_field(ui, (id, "period-y"), &mut period[1]) { period[1] = period[1].clamp(0.000001, 1000000.0); changed = true; }
            });

        }
        ui.horizontal(|ui| {
            ui.label("Output Size");
            if Self::number_field(ui, (id, "pattern-width"), &mut settings.width) { settings.width = settings.width.clamp(1, 32768); changed = true; }
            ui.label("×");
            if Self::number_field(ui, (id, "pattern-height"), &mut settings.height) { settings.height = settings.height.clamp(1, 32768); changed = true; }
        });
        changed
    }

    fn boundary_picker(ui: &mut egui::Ui, id: (NodeId, &'static str), value: &mut BoundaryMode) -> bool {
        Self::enum_dropdown(ui, id, value, &[("Hold", BoundaryMode::Hold), ("Loop", BoundaryMode::Loop), ("Bounce", BoundaryMode::Bounce), ("Black", BoundaryMode::Black), ("Error", BoundaryMode::Error)])
    }

    fn node_template(&self, kind: &str) -> Option<(&'static str, Value)> {
        let settings = self.controller.lock().expect("controller lock").settings().clone();
        let op = match kind {
            "read" => json!({"kind":"read","filename":"","first_frame":settings.first_frame,"last_frame":settings.last_frame,"before":"hold","after":"hold"}),
            "external_source" => json!({"kind":"external_source"}),
            "curve_select" => serde_json::to_value(NodeOp::curve_select_default()).expect("CurveSelect defaults"),
            "data_filter" => serde_json::to_value(NodeOp::data_filter_default()).expect("DataFilter defaults"),
            "data_merge" => serde_json::to_value(NodeOp::data_merge_default()).expect("DataMerge defaults"),
            "point" => serde_json::to_value(NodeOp::point_default()).expect("Point defaults"),
            "particle_emit" => serde_json::to_value(NodeOp::particle_emit_default()).expect("Particle emitter defaults"),
            "particle_simulate" => serde_json::to_value(NodeOp::particle_simulate_default()).expect("Particle simulation defaults"),
            "particle_modify" => serde_json::to_value(NodeOp::particle_modify_default()).expect("Particle modification defaults"),
            "particle_render" => serde_json::to_value(NodeOp::particle_render_default()).expect("Particle render defaults"),
            "push" => serde_json::to_value(NodeOp::push_default()).expect("Push defaults"),
            "pull" => serde_json::to_value(NodeOp::pull_default()).expect("Pull defaults"),
            "write" => json!({"kind":"write","filename":"render.####.png","first_frame":settings.first_frame,"last_frame":settings.last_frame,"frame_increment":1,"format":composition_core::RasterFormat::rgba32f(Some([settings.width, settings.height])),"force_resolution":true,"roi_rows":16,"delay":0}),
            "solid" => json!({"kind":"solid","rgba":[0.0,0.0,0.0,1.0]}),
            "blur" => json!({"kind":"blur","radius":2.0}),
            "background" => json!({"kind":"background","rgba":[0.0,0.0,0.0,1.0],"width":1920,"height":1080}),
            "checkerboard" => json!({"kind":"checkerboard","color_a":[0.85,0.85,0.85,1.0],"color_b":[0.55,0.55,0.55,1.0],"cell_size":64.0,"width":1920,"height":1080}),
            "pattern" => serde_json::to_value(NodeOp::pattern_default()).expect("pattern defaults"),
            "vector_field" => serde_json::to_value(NodeOp::vector_field_default()).expect("vector field defaults"),
            "displace" => serde_json::to_value(NodeOp::displace_default()).expect("displace defaults"),
            "fit" => serde_json::to_value(NodeOp::fit_default()).expect("fit defaults"),
            "merge" => serde_json::to_value(NodeOp::merge_default()).expect("merge defaults"),
            "channel_math" => serde_json::to_value(NodeOp::channel_math_default()).expect("channel math defaults"),
            "raster_mix" => serde_json::to_value(NodeOp::raster_mix_default()).expect("raster mix defaults"),
            "channel_shuffle" => serde_json::to_value(NodeOp::channel_shuffle_default()).expect("channel shuffle defaults"),
            "alpha_mult" => serde_json::to_value(NodeOp::alpha_mult_default()).expect("alpha mult defaults"),
            "flip" => serde_json::to_value(NodeOp::flip_default()).expect("flip defaults"),
            "four_points" => serde_json::to_value(NodeOp::four_points_default()).expect("4Points defaults"),
            "symmetry" => serde_json::to_value(NodeOp::symmetry_default()).expect("symmetry defaults"),
            "line" => serde_json::to_value(NodeOp::line_default()).expect("line defaults"),
            "grade" => serde_json::to_value(NodeOp::grade_default()).expect("grade defaults"),
            "color_correct" => serde_json::to_value(NodeOp::color_correct_default()).expect("color defaults"),
            "exposure" => json!({"kind":"exposure","stops":0.0}),
            "anim_curve" => json!({"kind":"anim_curve","time":0.0,"splines":[composition_core::AnimSpline::default()]}),
            "invert" => json!({"kind":"invert"}),
            "pan" => serde_json::to_value(NodeOp::pan_default()).expect("pan defaults"),
            "transform" => serde_json::to_value(NodeOp::transform_default()).expect("transform defaults"),
            "crop" => serde_json::to_value(NodeOp::crop_default()).expect("crop defaults"),
            "shape" => serde_json::to_value(NodeOp::shape_default()).expect("shape defaults"),
            "ramp" => serde_json::to_value(NodeOp::ramp_default()).expect("ramp defaults"),
            "poly_curve" => serde_json::to_value(NodeOp::poly_curve_default()).expect("poly curve defaults"),
            "curve_region" => serde_json::to_value(NodeOp::curve_region_default()).expect("Region defaults"),
            "sdf_meta" => serde_json::to_value(NodeOp::sdf_meta_default()).expect("SDF Meta defaults"),
            "viewer" => json!({"kind":"viewer"}),
            "output" => json!({"kind":"output"}),
            "container" => serde_json::to_value(composition_core::new_container_operation()).expect("container defaults"),
            "container_input" if !self.container_path.is_empty() => {
                let index = self.snapshot().nodes().iter().filter(|node| matches!(node.op, NodeOp::ContainerInput { .. })).count();
                json!({"kind":"container_input","index":index})
            }
            "container_output" if !self.container_path.is_empty() => {
                let index = self.snapshot().nodes().iter().filter(|node| matches!(node.op, NodeOp::ContainerOutput { .. })).count();
                json!({"kind":"container_output","index":index})
            }
            _ => return None,
        };
        let label = match kind { "color_correct" => "ColorCorrect", "read" => "Read", "external_source" => "ExternalSource", "curve_select" => "CurveSelect", "push" => "Push", "pull" => "Pull", "data_filter" => "DataFilter", "data_merge" => "DataMerge", "point" => "Point", "particle_emit" => "Particle Emit", "particle_simulate" => "Particle Simulate", "particle_modify" => "Particle Modify", "particle_render" => "Particle Render", "write" => "Write", "solid" => "Solid", "blur" => "Blur", "background" => "Background", "checkerboard" => "Checkerboard", "pattern" => "Pattern", "vector_field" => "Vector Field", "displace" => "Displace", "fit" => "Fit", "merge" => "Merge", "channel_math" => "ChannelMath", "raster_mix" => "RasterMix", "channel_shuffle" => "ChannelShuffle", "alpha_mult" => "AlphaMult", "flip" => "Flip", "four_points" => "4Points", "symmetry" => "Symmetry", "line" => "Line", "grade" => "Grade", "exposure" => "Exposure", "anim_curve" => "AnimCurve", "invert" => "Invert", "pan" => "Pan", "transform" => "Transform", "crop" => "Crop", "shape" => "Shape", "ramp" => "Gradient", "poly_curve" => "PolyCurve", "curve_region" => "Region", "sdf_meta" => "SDF Meta", "viewer" => "Viewer", "output" => "Output", "container" => "Container", "container_input" => "Input", "container_output" => "Output", _ => "Node" };
        Some((label, op))
    }

    fn graph_history_shortcut_enabled(canvas: Option<Rect>, pointer: Option<Pos2>, modifiers: egui::Modifiers, keyboard_owned: bool, overlay_open: bool) -> bool {
        !keyboard_owned && !overlay_open && !modifiers.ctrl && !modifiers.shift && !modifiers.alt && !modifiers.command && pointer.zip(canvas).is_some_and(|(point, canvas)| canvas.contains(point))
    }

    fn graph_point_under_cursor(canvas: Rect, pan: Vec2, zoom: f32, pointer: Pos2) -> Option<Pos2> {
        if !canvas.contains(pointer) || zoom <= 0.0 { return None; }
        let location = (pointer - canvas.min - pan) / zoom;
        Some(Pos2::new(location.x - 84.0, location.y - 40.0))
    }

    fn add_node_kind_at(&mut self, kind: &str, pointer: Option<Pos2>) {
        if kind == "diagnostics" { self.create_diagnostic_tap(pointer, None); return; }
        if let Some((label, op)) = self.node_template(kind) {
            let position = pointer.and_then(|pointer| self.graph_canvas.and_then(|canvas| Self::graph_point_under_cursor(canvas, self.graph_pan, self.graph_zoom, pointer)));
            self.add_node(label, op);
            if let (Some(position), Some(id)) = (position, self.selected) { self.node_positions.insert(id, position); }
            if kind == "viewer" { self.viewer_node = self.selected; }
        }
    }

    fn viewer_shortcut_source(graph: &Graph, selected: NodeId) -> Option<(NodeId, usize)> {
        let node = graph.node(selected)?;
        let (source, original_output) = if matches!(&node.op, NodeOp::Viewer) {
            (node.inputs.first().copied().flatten()?, node.input_outputs.first().copied())
        } else { (selected, None) };
        let outputs = &graph.node(source)?.outputs;
        original_output.filter(|index| outputs.get(*index).is_some_and(|port| matches!(&port.kind, composition_core::OutputKind::RgbaImage | composition_core::OutputKind::Image)))
            .map(|index| (source, index))
            .or_else(|| outputs.iter().position(|port| matches!(&port.kind, composition_core::OutputKind::RgbaImage | composition_core::OutputKind::Image)).map(|index| (source, index)))
    }

    fn add_connected_viewer_under_cursor(&mut self, graph: &Graph, pointer: Pos2) {
        let Some(selected) = self.selected else { return; };
        let Some((source, output)) = Self::viewer_shortcut_source(graph, selected) else {
            self.status = "V: the selected node has no raster output".into();
            return;
        };
        let Some(position) = self.graph_canvas.and_then(|canvas| Self::graph_point_under_cursor(canvas, self.graph_pan, self.graph_zoom, pointer)) else { return; };
        let mut label = "Viewer".to_owned();
        for index in 1.. {
            if !graph.nodes().iter().any(|node| node.name == label) { break; }
            label = format!("Viewer{index}");
        }
        if let Some(result) = self.command("graph.add_connected_viewer", json!({ "source": source, "output": output, "name": label })) {
            if let Some(id) = result.get("id").and_then(Value::as_u64) {
                self.node_positions.insert(id, position);
                self.select_only(id);
                self.viewer_node = Some(id);
                self.dirty = true;
            }
        }
    }

    fn add_node_kind(&mut self, kind: &str) {
        self.add_node_kind_at(kind, None);
    }

    fn create_after_or_replace(&mut self, original: NodeId, kind: &str, replace: bool) {
        if kind == "diagnostics" { self.create_diagnostic_tap(None, Some((original, 0))); return; }
        let Some((label, op)) = self.node_template(kind) else { return };
        if kind == "anim_curve" { self.add_node(label,op); return; }
        if replace {
            if self.command("graph.replace", json!({"id":original,"op":op})).is_some() {
                self.select_only(original);
                self.node_ports.remove(&original);
            }
        } else {
            let before = self.snapshot();
            let operation = serde_json::from_value::<NodeOp>(op.clone()).ok();
            let has_input = operation.as_ref().is_some_and(|value| value.input_count() > 0);
            let height = operation.as_ref().map_or(graph_layout::NODE_HEIGHT, graph_layout::node_height);
            let method = if has_input { "graph.add_after" } else { "graph.add" };
            let args = if has_input { json!({"source":original,"name":label,"op":op}) } else { json!({"name":label,"op":op}) };
            if let Some(result) = self.command(method, args) {
                if let Some(id) = result["id"].as_u64() {
                    graph_layout::place_below(&before, &mut self.node_positions, original, id, height);
                    self.select_only(id);
                }
            }
        }
    }

    fn begin_rename(&mut self) {
        if let Some(node) = self.selected.and_then(|id| self.snapshot().node(id).cloned()) {
            self.rename_text = node.name;
            self.show_rename = true;
        }
    }

    fn rename_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_rename { return; }
        let mut open = self.show_rename;
        egui::Window::new("Rename Node").open(&mut open).collapsible(false).show(ctx, |ui| {
            ui.text_edit_singleline(&mut self.rename_text);
            let submit = ui.button("Rename").clicked() || ui.ctx().input(|input| input.key_pressed(egui::Key::Enter));
            if submit {
                if let Some(id) = self.selected {
                    if !self.rename_text.trim().is_empty() {
                        let name = self.rename_text.trim().to_owned();
                        if self.command("graph.rename", json!({"id":id,"name":name})).is_some() { self.show_rename = false; }
                    }
                }
            }
        });
        if self.show_rename { self.show_rename = open; }
    }

    fn queue_writes(&mut self, selected_only: bool) {
        let writes: Vec<_> = self.snapshot().nodes().iter()
            .filter(|node| matches!(node.op, NodeOp::Write { renderable: true, .. }) && (!selected_only || self.selected == Some(node.id)))
            .map(|node| node.id).collect();
        if writes.is_empty() {
            self.status = if selected_only { "Select a Write node to render".into() } else { "No Write nodes in graph".into() };
            return;
        }
        for id in writes { self.command("render.enqueue", json!({"write":id})); }
        self.command("render.start", Value::Null);
        self.open_render_queue_dock();
    }

    fn center_selected_node(&mut self) {
        if let Some(id) = self.selected {
            if let Some(index) = self.snapshot().nodes().iter().position(|node| node.id == id) {
                let position = self.position(id, index);
                let center = position.to_vec2() + Vec2::new(84.0, 40.0);
                self.graph_pan = self.graph_size * 0.5 - center * self.graph_zoom;
            }
        }
    }

    fn reset_layout(&mut self) {
        self.inspector_width = 420.0;
        self.viewer_height = 340.0;
        self.tool_dock_height = 245.0;
        self.show_console = false;
        self.console_active = false;
        self.show_render_queue = false;
        self.console_floating = false;
        self.render_queue_floating = false;
        self.viewer_collapsed = false;
        self.graph_collapsed = false;
        self.inspector_collapsed = false;
        self.workspace_collapsed = false;
        self.timeline_at_top = false;
        self.graph_pan = Vec2::ZERO;
        self.graph_zoom = 1.0;
        self.viewer_fit = true;
        self.viewer_zoom = 1.0;
        self.viewer_pan = Vec2::ZERO;
    }

    fn select_only(&mut self, id: NodeId) {
        self.selected_diagnostic = None;
        self.selected_nodes.clear();
        self.selected_nodes.insert(id);
        self.selected = Some(id);
    }

    fn clear_selection(&mut self) {
        self.selected_diagnostic = None;
        self.selected = None;
        self.selected_nodes.clear();
    }

    fn selection_with_modifiers(base: &HashSet<NodeId>, clicked: &HashSet<NodeId>, modifiers: egui::Modifiers) -> HashSet<NodeId> {
        if modifiers.ctrl || modifiers.command { return base.symmetric_difference(clicked).copied().collect(); }
        if modifiers.shift { return base.union(clicked).copied().collect(); }
        clicked.clone()
    }

    fn select_node_with_modifiers(&mut self, id: NodeId, modifiers: egui::Modifiers) {
        self.selected_nodes = Self::selection_with_modifiers(&self.selected_nodes, &HashSet::from([id]), modifiers);
        self.selected = if self.selected_nodes.contains(&id) { Some(id) } else { self.selected_nodes.iter().copied().min() };
    }

    fn frame_node_set(&mut self, target: Option<HashSet<NodeId>>) {
        if target.as_ref().is_some_and(HashSet::is_empty) { return; }
        let graph = self.snapshot();
        let mut bounds: Option<Rect> = None;
        for (index, node) in graph.nodes().iter().enumerate() {
            if target.as_ref().is_some_and(|ids| !ids.contains(&node.id)) { continue; }
            let position = self.position(node.id, index);
            let height = if matches!(node.op, NodeOp::Read { .. } | NodeOp::Ramp { .. }) { 144.0 } else { 80.0 };
            let width = if matches!(node.op, NodeOp::SdfMeta { .. }) { 168.0_f32.max(node.inputs.len() as f32 * 55.0) } else { 168.0 };
            let rectangle = Rect::from_min_size(position, Vec2::new(width, height));
            bounds = Some(bounds.map(|current| current.union(rectangle)).unwrap_or(rectangle));
        }
        if let Some(bounds) = bounds {
            let available = self.graph_size - Vec2::splat(70.0);
            self.graph_zoom = (available.x / bounds.width().max(1.0)).min(available.y / bounds.height().max(1.0)).clamp(0.15, 4.0);
            self.graph_pan = self.graph_size * 0.5 - bounds.center().to_vec2() * self.graph_zoom;
        }
    }

    fn frame_nodes(&mut self) { self.frame_node_set(Some(self.selected_nodes.clone())); }

    fn frame_all_nodes(&mut self) { self.frame_node_set(None); }

    fn copy_selected(&mut self, ctx: &egui::Context) {
        let graph = self.snapshot();
        let nodes: Vec<_> = graph.nodes().iter().enumerate().filter(|(_, node)| self.selected_nodes.contains(&node.id)).map(|(index, node)| {
            let position = self.node_positions.get(&node.id).copied().unwrap_or_else(|| Self::default_position(index));
            json!({"node":node,"position":[position.x,position.y],"ports":self.node_ports.get(&node.id)})
        }).collect();
        if nodes.is_empty() { return; }
        let content = json!({"format":"composecraft/nodes/v1","nodes":nodes});
        if let Ok(text) = serde_json::to_string(&content) { ctx.copy_text(text); }
        self.node_clipboard = Some(content);
        self.paste_generation = 0;
        self.status = format!("Copied {} node(s)", self.selected_nodes.len());
    }

    fn paste_selected(&mut self, clipboard_text: Option<&str>, pointer: Option<Pos2>) {
        let external = clipboard_text.and_then(|text| serde_json::from_str::<Value>(text).ok()).filter(|value| value["format"] == "composecraft/nodes/v1");
        let contents = if clipboard_text.is_some() { external } else { self.node_clipboard.clone() };
        let Some(clipboard) = contents else { return; };
        let Some(entries) = clipboard["nodes"].as_array().filter(|entries| !entries.is_empty()) else { return; };
        let originals: Vec<Value> = entries.iter().filter_map(|entry| entry.get("node").cloned()).collect();
        if originals.len() != entries.len() { self.status = "Invalid clipboard node data".into(); return; }
        let locations: Vec<Pos2> = entries.iter().map(|entry| entry.get("position").and_then(|point| serde_json::from_value::<[f32;2]>(point.clone()).ok()).map(|point| Pos2::new(point[0],point[1])).unwrap_or(Pos2::ZERO)).collect();
        let source_origin = Pos2::new(locations.iter().map(|point| point.x).fold(f32::INFINITY,f32::min), locations.iter().map(|point| point.y).fold(f32::INFINITY,f32::min));
        let cursor_origin = pointer.and_then(|pointer| self.graph_canvas.and_then(|canvas| Self::graph_point_under_cursor(canvas, self.graph_pan, self.graph_zoom, pointer)));
        let default_origin = source_origin + Vec2::new(36.0, 48.0) * (1.0 + self.paste_generation as f32);
        let target_origin = cursor_origin.unwrap_or(default_origin);
        self.save_ui_document();
        let Some(result) = self.command("graph.paste", json!({"nodes":originals})) else { return; };
        let Some(mapping) = result["mapping"].as_array() else { return; };
        self.clear_selection();
        for (entry, location) in entries.iter().zip(locations.iter()) {
            let Some(old_id) = entry["node"]["id"].as_u64() else { continue; };
            let Some(new_id) = mapping.iter().find(|pair| pair["old"].as_u64() == Some(old_id)).and_then(|pair| pair["new"].as_u64()) else { continue; };
            self.node_positions.insert(new_id, target_origin + (*location - source_origin));
            if let Some(ports) = entry.get("ports").and_then(|value| serde_json::from_value::<NodePorts>(value.clone()).ok()) { self.node_ports.insert(new_id, ports); }
            self.selected_nodes.insert(new_id);
            self.selected = Some(new_id);
        }
        self.paste_generation = self.paste_generation.saturating_add(1);
        self.history_ui_sync_pending = true;
        self.save_ui_document();
        self.status = format!("Pasted {} node(s)", self.selected_nodes.len());
    }

    fn delete_selected(&mut self) {
        if let Some(id) = self.selected_diagnostic.take() { self.diagnostic_taps.retain(|tap| tap.id != id); if self.diagnostic_viewer == Some(id) { self.diagnostic_viewer = None; self.temporary_viewer = None; self.dirty = true; } return; }
        let graph = self.snapshot();
        let ids: Vec<_> = graph.nodes().iter().filter(|node| self.selected_nodes.contains(&node.id)).map(|node| node.id).collect();
        if ids.is_empty() { return; }
        self.save_ui_document();
        if self.command("graph.remove_many", json!({"ids":ids})).is_none() { return; }
        self.history_ui_sync_pending = true;
        for id in ids {
            self.pinned_inspectors.remove(&id);
            self.inspector_tabs.remove(&id);
            self.inspector_blocks.retain(|node| *node != id);
            self.crop_corner_positions.remove(&id);
            self.drawing_add_positions.remove(&id);
            self.node_positions.remove(&id);
            self.onscreen_slider_positions.remove(&id);
            self.onscreen_ofx_slider_positions.retain(|(node, _), _| *node != id);
            self.viewer_curve_picker_positions.remove(&id);
            self.node_ports.remove(&id);
            self.thumbnail_textures.remove(&id);
            if self.viewer_node == Some(id) { self.viewer_node = None; }
            if self.remote_selected_viewer == Some(id) {
                self.remote_selected_viewer = None;
                self.preview = self.remote_source_preview.clone();
                self.viewer_dimensions = self.remote_source_size;
                self.viewer_source_area = None;
                self.dirty = false;
            } else if self.effect_session.is_some() && self.remote_selected_viewer.is_some() { self.dirty = true; }
        }
        self.clear_selection();
        self.pending_source = None;
        self.save_ui_document();
    }

    fn toggle_remoting(&mut self) {
        if let Some(mut service) = self.remote_server.take() {
            service.stop();
            self.remote_error = None;
            self.status = "Local control disabled".into();
            return;
        }
        match RemoteServer::start(Arc::clone(&self.controller), self.remote_port, self.remote_token.clone()) {
            Ok(service) => {
                self.remote_port = service.address().port();
                self.remote_token = Some(service.token().to_string());
                self.remote_error = None;
                self.status = format!("Local control enabled on {}", service.address());
                self.diagnostics.push(&self.status);
                self.remote_server = Some(service);
            }
            Err(error) => {
                // Keep the GUI running even if the listener cannot bind.
                // A Windows-subsystem GUI has no visible stderr, so retain a
                // dismissible error window and log the failure in Diagnostics.
                let message = format!("Cannot start local control at 127.0.0.1:{}: {error}", self.remote_port);
                self.status = message.clone();
                self.diagnostics.push(format!("ERROR: {message}"));
                eprintln!("ComposeCraft: {message}");
                self.remote_error = Some(message);
                self.show_diagnostics = true;
            }
        }
    }

    fn render_queue(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
            let graph = self.snapshot();
            let writes: Vec<_> = graph.nodes().iter().filter(|node| matches!(node.op, NodeOp::Write { .. })).collect();
            for node in writes {
                ui.horizontal(|ui| {
                    ui.label(&node.name);
                    if ui.add_enabled(matches!(node.op, NodeOp::Write { renderable: true, .. }), egui::Button::new("Queue")).clicked() { self.command("render.enqueue", json!({"write":node.id})); }
                });
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Start Rendering").clicked() { self.command("render.start", Value::Null); }
                if ui.button("Clear Completed").clicked() { self.command("render.clear_completed", Value::Null); }
            });
            let info = { self.controller.lock().expect("controller lock").execute("render.jobs", &Value::Null) };
            if let Ok(info) = info {
                if let Some(jobs) = info["jobs"].as_array() {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for job in jobs {
                        let id = job["id"].as_u64().unwrap_or(0);
                        let state = job["state"].as_str().unwrap_or("queued");
                        let tint = match state {
                            "completed" => Color32::from_rgb(59, 138, 72),
                            "queued" => Color32::from_rgb(204, 137, 37),
                            "paused" => Color32::from_rgb(163, 174, 52),
                            "failed" => Color32::from_rgb(113, 34, 40),
                            _ => Color32::from_rgb(80, 129, 190),
                        };
                        egui::Frame::NONE.stroke(Stroke::new(2.0, tint)).corner_radius(egui::CornerRadius::same(4)).inner_margin(6.0).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.strong(format!("#{}  {}", id, state));
                                ui.label(format!("{}/{}", job["completed_frames"], job["total_frames"]));
                                if state == "running" && ui.small_button("Pause").clicked() { self.command("render.pause", json!({"job":id})); }
                                if state == "paused" && ui.small_button("Resume").clicked() { self.command("render.resume", json!({"job":id})); }
                                if (state == "completed" || state == "failed") && ui.small_button("Retry").clicked() {
                                    if self.command("render.retry", json!({"job":id})).is_some() && !info["running"].as_bool().unwrap_or(false) {
                                        self.command("render.start", Value::Null);
                                    }
                                }
                                if state != "running" && ui.small_button("Remove").clicked() { self.command("render.remove", json!({"job":id})); }
                            });
                            ui.label(egui::RichText::new(job["filename"].as_str().unwrap_or("")).small());
                            if let Some(error) = job["error"].as_str() { ui.colored_label(Color32::LIGHT_RED, error); }
                        });
                    }
                    });
                }
                if info["running"].as_bool().unwrap_or(false) { ctx.request_repaint_after(Duration::from_millis(150)); }
            }
    }

    fn performance_diagnostics_enabled() -> bool {
        std::env::var("COMPOSECRAFT_NODE_DIAGNOSTICS").is_ok_and(|value| value.eq_ignore_ascii_case("ON"))
    }

    fn draw_performance_diagnostics(&mut self, ui: &mut egui::Ui) {
        let (graph, settings, workers) = {
            let controller = self.controller.lock().expect("controller lock");
            (controller.graph().clone(), controller.settings().clone(), controller.render_workers())
        };
        let nodes: Vec<_> = graph.nodes().iter().map(|node| {
            let color = if node.disabled { Color32::from_gray(100) }
                else { node.color.map(|rgb| Color32::from_rgb(rgb[0], rgb[1], rgb[2])).unwrap_or_else(|| Self::class_color(&node.op)) };
            performance_diagnostics::NodeLegend { id: node.id, name: node.name.clone(), color }
        }).collect();
        let action = self.performance_diagnostics.show(ui, &nodes, settings.first_frame, settings.last_frame);
        if action == performance_diagnostics::Action::Cancel { self.dirty = true; }
        if action == performance_diagnostics::Action::Calculate {
            let outputs: Vec<NodeId> = graph.nodes().iter().filter(|node| !node.disabled && matches!(node.op, NodeOp::Viewer)).map(|node| node.id).collect();
            if !outputs.is_empty() {
                self.playing = false;
                self.cancel_viewer_render();
                self.performance_diagnostics.start(graph, settings, outputs, workers, ui.ctx().clone());
            } else {
                self.performance_diagnostics.set_error("Add a Viewer node to calculate diagnostics".into());
            }
        }
    }

    fn open_console_dock(&mut self) {
        self.show_console = true;
        self.console_active = true;
        self.console_floating = false;
        self.curve_tab = false;
        self.performance_diagnostics_tab = false;
        self.graph_collapsed = false;
    }

    fn open_render_queue_dock(&mut self) {
        self.show_render_queue = true;
        self.render_queue_floating = false;
    }

    fn has_docked_tools(&self) -> bool {
        self.show_render_queue && !self.render_queue_floating
    }

    fn tool_dock(&mut self, ui: &mut egui::Ui) {
        if !self.has_docked_tools() { return; }
        ui.horizontal(|ui| {
            ui.label("Render Queue");
            if ui.small_button("Float").on_hover_text("Open Render Queue in a separate window").clicked() { self.render_queue_floating = true; }
            if ui.small_button("×").on_hover_text("Close Render Queue").clicked() { self.show_render_queue = false; }
        });
        ui.separator();
        if self.show_render_queue && !self.render_queue_floating { self.render_queue(ui); }
    }

    fn render_queue_window(&mut self, ctx: &egui::Context) {
        if !self.show_render_queue || !self.render_queue_floating { return; }
        let mut open = self.show_render_queue;
        egui::Window::new("Render Queue").open(&mut open).resizable(true).default_size([640.0, 400.0]).show(ctx, |ui| self.render_queue(ui));
        self.show_render_queue = open;
        if !open { self.render_queue_floating = false; }
    }

    fn node_find_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_find_node { return; }
        let mut open = self.show_find_node;
        egui::Window::new("Find Node    Ctrl+F").open(&mut open).show(ctx, |ui| {
            ui.text_edit_singleline(&mut self.find_text);
            let graph = self.snapshot();
            for node in graph.nodes() {
                if node.name.to_lowercase().contains(&self.find_text.to_lowercase()) && ui.button(&node.name).clicked() {
                    self.select_only(node.id);
                    self.frame_nodes();
                    self.show_find_node = false;
                }
            }
        });
        if self.show_find_node { self.show_find_node = open; }
    }

    fn node_search_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_node_search { return; }
        let mut open = self.show_node_search;
        egui::Window::new("Create Node   Tab").current_pos(self.search_anchor).open(&mut open).show(ctx, |ui| {
            ui.text_edit_singleline(&mut self.node_search);
            for &(label, kind, _) in CREATE_NODE_TYPES {
                if label.to_lowercase().contains(&self.node_search.to_lowercase()) && ui.button(label).clicked() {
                    if let Some(target) = self.search_context_target.take() {
                        self.create_after_or_replace(target, kind, ui.ctx().input(|input| input.modifiers.ctrl));
                    } else {
                        self.add_node_kind_at(kind, Some(self.search_anchor));
                    }
                    self.show_node_search = false;
                }
            }
        });
        if self.show_node_search { self.show_node_search = open; }
        if !self.show_node_search { self.search_context_target = None; }
    }

    fn select_graph_menu_target(&mut self, target: Option<NodeId>) {
        if let Some(id) = target {
            if !self.selected_nodes.contains(&id) { self.select_only(id); }
        }
    }

    fn graph_context_menu(&mut self, ui: &mut egui::Ui, target: Option<&Node>) {
        let target_id = target.map(|node| node.id);
        let anchor = self.graph_context_anchor.or_else(|| self.graph_canvas.map(|rect| rect.center()));
        if let Some(node) = target { ui.label(format!("{} · #{}", node.name, node.id)); }
        else { ui.label("Node Graph"); }
        if ui.button("Create Node...     Tab").clicked() {
            self.search_anchor = anchor.unwrap_or(Pos2::ZERO);
            self.search_context_target = target_id;
            self.show_node_search = true;
            ui.close();
        }
        ui.separator();
        for (group, heading) in [("Img", "Image"), ("Draw", "Draw"), ("Clr", "Color"), ("Oth", "Other")] {
            ui.menu_button(heading, |ui| {
                for &(name, kind, category) in CREATE_NODE_TYPES {
                    if category == group && ui.button(name).clicked() {
                        if let Some(id) = target_id {
                            let replace = ui.ctx().input(|input| input.modifiers.ctrl);
                            self.create_after_or_replace(id, kind, replace);
                        } else {
                            self.add_node_kind_at(kind, anchor);
                        }
                        ui.close();
                    }
                }
            });
        }
        if !self.ofx_browser.is_empty() {
            let mut chosen = None;
            ui.menu_button("OpenFX", |ui| { chosen = self.ofx_browser.menu(ui); });
            if let Some(BrowserAction::Add { identifier, binary }) = chosen {
                let replace = target_id.is_some() && ui.ctx().input(|input| input.modifiers.ctrl);
                self.invoke_openfx_at(&identifier, &binary, true, target_id, replace);
                ui.close();
            }
        } else {
            ui.add_enabled(false, egui::Button::new("OpenFX (scan plugins first)"));
        }
        if ui.button("Rescan OpenFX").clicked() { self.rescan_openfx(); ui.close(); }
        if ui.button("OpenFX Browser...").clicked() { self.show_ofx = true; ui.close(); }
        ui.separator();
        let has_selection = target_id.is_some() || !self.selected_nodes.is_empty();
        if ui.add_enabled(has_selection, egui::Button::new("Copy Selected     Ctrl+C")).clicked() {
            self.select_graph_menu_target(target_id);
            self.copy_selected(ui.ctx());
            ui.close();
        }
        if ui.add_enabled(self.node_clipboard.is_some(), egui::Button::new("Paste Nodes       Ctrl+V")).clicked() {
            self.paste_selected(None, anchor);
            ui.close();
        }
        if ui.add_enabled(has_selection, egui::Button::new("Delete Selected   Delete")).clicked() {
            self.select_graph_menu_target(target_id);
            self.delete_selected();
            ui.close();
        }
        if ui.add_enabled(has_selection, egui::Button::new("Duplicate Selected Ctrl+D")).clicked() {
            self.select_graph_menu_target(target_id);
            self.duplicate_selected();
            ui.close();
        }
        ui.separator();
        ui.add_enabled_ui(target.is_some_and(|node| matches!(node.op, NodeOp::PolyCurve { .. })), |ui| {
            ui.menu_button("Curve JSON", |ui| {
                if let Some(node) = target {
                    if ui.button("Import Curve JSON...").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("Craft NURBS", &["json"]).pick_file() {
                            let mut op = node.op.clone();
                            if let NodeOp::PolyCurve { curve, primary_file_path, primary_file, curve_source, .. } = &mut op {
                                match Self::load_polycurve_bundle(&path.to_string_lossy()) {
                                    Ok((imported, file)) => {
                                        *curve = imported;
                                        *primary_file = Some(file);
                                        *primary_file_path = path.to_string_lossy().into_owned();
                                        *curve_source = CurveSource::Local;
                                        self.command("graph.set_op", json!({"id":node.id,"op":op}));
                                    }
                                    Err(error) => self.status = format!("CurveFile: {error}"),
                                }
                            }
                        }
                        ui.close();
                    }
                    if ui.button("Reset Curve from JSON").clicked() {
                        let mut op = node.op.clone();
                        if let NodeOp::PolyCurve { curve, primary_file_path, primary_file, curve_source, .. } = &mut op {
                            match Self::load_polycurve_bundle(primary_file_path) {
                                Ok((imported, file)) => {
                                    *curve = imported;
                                    *primary_file = Some(file);
                                    *curve_source = CurveSource::Local;
                                    self.command("graph.set_op", json!({"id":node.id,"op":op}));
                                }
                                Err(error) => self.status = format!("CurveFile: {error}"),
                            }
                        }
                        ui.close();
                    }
                    if ui.button("Export Curve JSON...").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("Craft NURBS", &["json"]).save_file() {
                            if let NodeOp::PolyCurve { curve, primary_file, stroke, stroke_width, .. } = &node.op {
                                match Self::save_polycurve_bundle(&path.to_string_lossy(), curve, primary_file.as_ref(), *stroke, *stroke_width) {
                                    Ok(()) => self.status = format!("Saved: {}", path.display()),
                                    Err(error) => self.status = format!("CurveFile: {error}"),
                                }
                            }
                        }
                        ui.close();
                    }
                }
            });
        });
        if ui.button("Frame All         Home").clicked() { self.frame_all_nodes(); ui.close(); }
        if ui.add_enabled(has_selection, egui::Button::new("Frame Selected    F")).clicked() {
            self.select_graph_menu_target(target_id);
            self.frame_nodes();
            ui.close();
        }
    }

    fn draw_graph(&mut self, ui: &mut egui::Ui) {
        if !ui.ctx().egui_wants_keyboard_input() && ui.ctx().input(|input| input.key_pressed(egui::Key::Escape)) {
            self.pending_source = None;
            self.pending_input = None;
            self.rewire_original = None;
            self.wire_dragging = false;
            self.moving_port = None;
        }
        let graph = self.snapshot();
        let (rect, background_response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.graph_size = rect.size();
        self.graph_canvas = Some(rect);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, egui::CornerRadius::ZERO, Color32::from_rgb(32, 32, 32));
        let hovered = Self::canvas_owns_pointer(ui, rect);
        if hovered && !(self.show_console && self.console_floating) && !(self.show_render_queue && self.render_queue_floating) && !self.show_node_search && !self.show_find_node && !self.show_reference && !self.show_rename && self.pending_action.is_none() {
            let delta = ui.ctx().input(|input| input.smooth_scroll_delta.y);
            if delta != 0.0 {
                let factor = (delta * 0.002).exp().clamp(0.7, 1.4);
                let pointer = ui.ctx().pointer_hover_pos().unwrap_or(rect.center());
                let origin = pointer - rect.min;
                self.graph_pan = origin - (origin - self.graph_pan) * factor;
                self.graph_zoom = (self.graph_zoom * factor).clamp(0.15, 4.0);
            }
        }
        let (middle_down, middle_pressed, middle_delta) = ui.ctx().input(|input| (input.pointer.middle_down(), input.pointer.button_pressed(egui::PointerButton::Middle), input.pointer.delta()));
        let graph_can_pan = hovered && !(self.show_console && self.console_floating) && !(self.show_render_queue && self.render_queue_floating) && !self.show_node_search && !self.show_find_node && !self.show_reference && !self.show_rename && self.pending_action.is_none();
        self.graph_middle_pan = Self::middle_drag_allowed(self.graph_middle_pan, graph_can_pan, middle_pressed, middle_down);
        if self.graph_middle_pan { self.graph_pan += middle_delta; }
        let step = (30.0 * self.graph_zoom).max(8.0);
        for i in 0..=((rect.width() / step) as usize + 1) {
            let x = rect.left() + self.graph_pan.x.rem_euclid(step) + i as f32 * step;
            if x <= rect.right() { painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(0.5, Color32::from_gray(48))); }
        }
        for i in 0..=((rect.height() / step) as usize + 1) {
            let y = rect.top() + self.graph_pan.y.rem_euclid(step) + i as f32 * step;
            if y <= rect.bottom() { painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(0.5, Color32::from_gray(48))); }
        }
        let context_rect = self.container_path.is_empty().then(|| Rect::from_min_size(rect.right_top() + Vec2::new(-172.0, 8.0), Vec2::new(164.0, 64.0)));
        if let Some(context_rect) = context_rect {
            painter.rect_filled(context_rect, egui::CornerRadius::same(3), Color32::from_rgb(52,73,88));
            painter.text(context_rect.min + Vec2::new(8.0,7.0), egui::Align2::LEFT_TOP, "Context", FontId::proportional(14.0), Color32::WHITE);
            painter.text(context_rect.min + Vec2::new(8.0,31.0), egui::Align2::LEFT_TOP, format!("frame · time · +{}", graph.context_fields().len()), FontId::monospace(11.0), Color32::LIGHT_GRAY);
            if ui.interact(context_rect, ui.make_persistent_id("implicit-context"), Sense::click()).clicked() { self.context_editor_open = true; }
        }
        let mut positions = HashMap::new();
        for (index, node) in graph.nodes().iter().enumerate() { positions.insert(node.id, self.position(node.id, index)); }
        let zoom = self.graph_zoom;
        let pan = self.graph_pan;
        let size_for = |node: &Node| Vec2::new(if matches!(&node.op, NodeOp::SdfMeta { .. }) { 168.0_f32.max(node.inputs.len() as f32 * 55.0) } else { 168.0 }, if matches!(node.op, NodeOp::Read { .. } | NodeOp::Ramp { .. }) { 144.0 } else { 80.0 }) * zoom;
        let locate = |point: Pos2| rect.min + pan + point.to_vec2() * zoom;
        let rect_of = |node: &Node, pos: Pos2| Rect::from_min_size(locate(pos), size_for(node));
        self.binding_overlay_nodes.retain(|id| id.is_none_or(|id| graph.node(id).is_some()));
        if graph_can_pan && !self.context_editor_open && !ui.ctx().egui_wants_keyboard_input()
            && ui.ctx().input(|input| input.events.iter().any(|event| matches!(event,
                egui::Event::Key { key: egui::Key::K, pressed: true, repeat: false, modifiers, .. }
                    if !modifiers.ctrl && !modifiers.alt && !modifiers.shift && !modifiers.command))) {
            if let Some(pointer) = ui.ctx().pointer_hover_pos() {
                let target = graph.nodes().iter().rev().find(|node| positions.get(&node.id).is_some_and(|position| rect_of(node, *position).contains(pointer)))
                    .map(|node| Some(node.id)).or_else(|| context_rect.filter(|r| r.contains(pointer)).map(|_| None));
                if let Some(target) = target {
                    if !self.binding_overlay_nodes.remove(&target) { self.binding_overlay_nodes.insert(target); }
                    ui.ctx().request_repaint();
                }
            }
        }
        for node in graph.nodes() {
            let ports = self.node_ports.entry(node.id).or_insert_with(|| NodePorts::new(node.inputs.len()));
            if matches!(&node.op, NodeOp::SdfMeta { .. }) && ports.inputs.len() != node.inputs.len() { ports.inputs = NodePorts::new(node.inputs.len()).inputs; }
            else if matches!(&node.op, NodeOp::PolyCurve { .. } | NodeOp::Grade { .. } | NodeOp::ColorCorrect { .. }) && ports.inputs.len() == 1 && node.inputs.len() == 2 {
                if ports.inputs[0].side == Side::Top && (ports.inputs[0].t - 0.5).abs() < 0.001 { ports.inputs[0].t = 1.0 / 3.0; }
                ports.inputs.push(Port::new(Side::Top, 2.0 / 3.0));
            } else { ports.inputs.resize(node.inputs.len(), Port::new(Side::Top, 0.5)); }
            if ports.extra_outputs.len() != node.outputs.len().saturating_sub(1) { ports.ensure_outputs(node.outputs.len()); }
        }
        if let Some((node_id, selected)) = self.moving_port {
            if hovered && ui.ctx().input(|input| input.pointer.primary_down()) {
                if let (Some(node), Some(location), Some(pointer)) = (graph.node(node_id), positions.get(&node_id), ui.ctx().pointer_hover_pos()) {
                    let (side, t) = Self::port_nearest(rect_of(node, *location), pointer);
                    if let Some(ports) = self.node_ports.get_mut(&node_id) { ports.relocate(selected, node.outputs.len(), side, t); }
                }
            } else if !ui.ctx().input(|input| input.pointer.primary_down()) {
                self.moving_port = None;
            }
        }
        let mut routes: Vec<(NodeId, NodeId, usize, Vec<Pos2>)> = Vec::new();
        for node in graph.nodes() {
            let Some(to_position) = positions.get(&node.id) else { continue; };
            let to_rect = rect_of(node, *to_position);
            let Some(to_ports) = self.node_ports.get(&node.id) else { continue; };
            for (input, source) in node.inputs.iter().enumerate() {
                let Some(source_id) = source else { continue; };
                let (Some(source_node), Some(source_position), Some(source_ports)) = (graph.node(*source_id), positions.get(source_id), self.node_ports.get(source_id)) else { continue; };
                let source_output = node.input_outputs.get(input).copied().unwrap_or(0);
                let Some(source_port) = source_ports.output_port(source_output) else { continue };
                let from = Self::port_at(rect_of(source_node, *source_position), source_port);
                let to = Self::port_at(to_rect, to_ports.inputs[input]);
                let route = Self::wire_route(from, source_port.side, to, to_ports.inputs[input].side, zoom);
                for segment in route.windows(2) { painter.line_segment([segment[0], segment[1]], Stroke::new(2.0, Color32::from_rgb(145, 171, 189))); }
                Self::wire_arrow(&painter, from, to, zoom);
                routes.push((*source_id, node.id, input, route));
            }
        }
        // This is a read-only overlay: no graph commands, ports or routes are created.
        if !self.binding_overlay_nodes.is_empty() {
            let node_rect = |id: NodeId| graph.node(id).zip(positions.get(&id)).map(|(node, pos)| rect_of(node, *pos));
            for (provider, consumer) in Self::binding_overlay_edges(&graph, &self.binding_overlay_nodes) {
                let source = match provider { Some(id) => node_rect(id), None => context_rect };
                if let (Some(source), Some(destination)) = (source, node_rect(consumer)) {
                    Self::binding_arrow(&painter, source, destination, zoom);
                }
            }
        }
        let node_diagnostics = Self::displayed_node_diagnostics(&self.node_diagnostics_display, self.node_diagnostics_visible_frame).cloned();
        for (index, node) in graph.nodes().iter().enumerate() {
            let position = self.position(node.id, index);
            let box_rect = rect_of(node, position);
            let selected = self.selected_nodes.contains(&node.id);
            let heading = if node.disabled { Color32::from_gray(100) } else { node.color.map(|rgb| Color32::from_rgb(rgb[0], rgb[1], rgb[2])).unwrap_or_else(|| Self::class_color(&node.op)) };
            painter.rect_filled(box_rect, egui::CornerRadius::same(3), Color32::from_rgb(58, 58, 58));
            painter.rect_stroke(box_rect, egui::CornerRadius::same(3), Stroke::new(if selected { 2.0 } else { 1.0 }, Self::brighten(heading, if selected { 1.2 } else { 1.1 })), egui::StrokeKind::Outside);
            painter.rect_filled(Rect::from_min_size(box_rect.min, Vec2::new(box_rect.width(), 27.0 * zoom)), egui::CornerRadius::same(2), heading);
            painter.text(box_rect.min + Vec2::new(9.0, 5.0) * zoom, egui::Align2::LEFT_TOP, &node.name, FontId::proportional(14.0 * zoom), Color32::WHITE);
            let summary = if node.disabled { "BYPASS".to_owned() } else if let NodeOp::Merge { operation, .. } = &node.op { Self::merge_operation_label(*operation).to_owned() } else if node.description.is_empty() { Self::node_kind(&node.op).to_owned() } else { node.description.chars().take(30).collect::<String>() };
            painter.text(box_rect.min + Vec2::new(9.0, 34.0) * zoom, egui::Align2::LEFT_TOP, summary, FontId::monospace(11.0 * zoom), Color32::LIGHT_GRAY);
            if let Some(stats) = node_diagnostics.as_ref().and_then(|stats| stats.get(&node.id)) {
                let label = format!("{}×  {:.3} ms  cache {}", stats.executions, stats.inclusive_ns as f64 / 1_000_000.0, stats.cache_hits);
                painter.text(box_rect.min + Vec2::new(9.0, 53.0) * zoom, egui::Align2::LEFT_TOP, label, FontId::monospace(9.0 * zoom), Color32::from_rgb(189, 228, 181));
            }
            if matches!(node.op, NodeOp::Viewer) {
                let index = graph.nodes().iter().filter(|candidate| matches!(candidate.op, NodeOp::Viewer)).position(|candidate| candidate.id == node.id).unwrap_or(0);
                let number = if index == 9 { "0".to_owned() } else { (index + 1).to_string() };
                painter.text(box_rect.center() + Vec2::new(0.0, 10.0 * zoom), egui::Align2::CENTER_CENTER, number, FontId::proportional(29.0 * zoom), Color32::WHITE);
            }
            if node.reference.is_some() {
                painter.text(box_rect.right_top() - Vec2::new(8.0, -33.0 * zoom), egui::Align2::RIGHT_TOP, "REF", FontId::monospace(9.0 * zoom), Color32::YELLOW);
            }
            if matches!(node.op, NodeOp::Placeholder { .. }) {
                painter.text(box_rect.center(), egui::Align2::CENTER_CENTER, "MISSING REFERENCE", FontId::monospace(10.0 * zoom), Color32::from_rgb(255, 130, 130));
            }
            if let NodeOp::Solid { rgba } | NodeOp::Background { rgba, .. } = &node.op {
                let tile = Rect::from_min_size(box_rect.right_top() - Vec2::new(27.0 * zoom, -4.0 * zoom), Vec2::splat(19.0 * zoom));
                for y in 0..2 {
                    for x in 0..2 {
                        let check = Rect::from_min_size(tile.min + Vec2::new(x as f32 * tile.width() * 0.5, y as f32 * tile.height() * 0.5), tile.size() * 0.5);
                        let brightness = if (x + y) % 2 == 0 { 0.3 } else { 0.55 };
                        let blended = [rgba[0], rgba[1], rgba[2]].map(|color| (color * rgba[3] + brightness * (1.0 - rgba[3])).clamp(0.0, 1.0));
                        painter.rect_filled(check, egui::CornerRadius::ZERO, Color32::from_rgb((blended[0] * 255.0) as u8, (blended[1] * 255.0) as u8, (blended[2] * 255.0) as u8));
                    }
                }
            }
            if let NodeOp::Checkerboard { color_a, color_b, .. } = &node.op {
                let tile = Rect::from_min_size(box_rect.right_top() - Vec2::new(27.0 * zoom, -4.0 * zoom), Vec2::splat(19.0 * zoom));
                for y in 0..2 {
                    for x in 0..2 {
                        let check = Rect::from_min_size(tile.min + Vec2::new(x as f32 * tile.width() * 0.5, y as f32 * tile.height() * 0.5), tile.size() * 0.5);
                        let rgba = if (x + y) % 2 == 0 { color_a } else { color_b };
                        let brightness = if (x + y) % 2 == 0 { 0.3 } else { 0.55 };
                        let blended = [rgba[0], rgba[1], rgba[2]].map(|color| (color * rgba[3] + brightness * (1.0 - rgba[3])).clamp(0.0, 1.0));
                        painter.rect_filled(check, egui::CornerRadius::ZERO, Color32::from_rgb((blended[0] * 255.0) as u8, (blended[1] * 255.0) as u8, (blended[2] * 255.0) as u8));
                    }
                }
            }
            if matches!(&node.op, NodeOp::Read { .. } | NodeOp::Ramp { .. }) || (self.effect_session.is_some() && node.name == composecraft_runtime::INPUT_NAME && matches!(node.op, NodeOp::ImageInput)) {
                if let NodeOp::Read { filename, first_frame, .. } = &node.op {
                    if !filename.is_empty() { self.make_thumbnail(ui.ctx(), node.id, *first_frame); }
                }
                if matches!(node.op, NodeOp::Ramp { .. }) { self.make_thumbnail(ui.ctx(), node.id, self.timeline_channel.frame()); }
                let thumbnail_rect = Rect::from_min_size(box_rect.min + Vec2::new(10.0, 55.0) * zoom, Vec2::new(148.0, 75.0) * zoom);
                if let Some(thumbnail) = self.thumbnail_textures.get(&node.id) {
                    painter.image(thumbnail.id(), thumbnail_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                } else if let NodeOp::Ramp { mode, gradient, .. } = &node.op {
                    // The asynchronous raster preview may not be ready (or may fail).
                    // Always show the authored gradient stops rather than a blank node.
                    let stops = composition_core::ramp_stops(gradient, *mode);
                    for index in 0..96 {
                        let t = (index as f32 + 0.5) / 96.0;
                        let rgba = composition_core::ramp_color(&stops, *mode, t);
                        let background = if (index / 6) % 2 == 0 { 0.35 } else { 0.55 };
                        let channel = |component: f32| ((Self::display_srgb(component) * rgba[3] + background * (1.0 - rgba[3])) * 255.0).clamp(0.0, 255.0).round() as u8;
                        let left = thumbnail_rect.left() + thumbnail_rect.width() * index as f32 / 96.0;
                        let right = thumbnail_rect.left() + thumbnail_rect.width() * (index + 1) as f32 / 96.0;
                        painter.rect_filled(Rect::from_min_max(Pos2::new(left, thumbnail_rect.top()), Pos2::new(right, thumbnail_rect.bottom())), egui::CornerRadius::ZERO, Color32::from_rgb(channel(rgba[0]), channel(rgba[1]), channel(rgba[2])));
                    }
                } else {
                    painter.rect_filled(thumbnail_rect, egui::CornerRadius::ZERO, Color32::from_gray(27));
                }
            }
            let response = ui.interact(box_rect, egui::Id::unique(("graph-node", node.id)), Sense::click_and_drag());
            if response.secondary_clicked() { self.graph_context_anchor = ui.ctx().pointer_hover_pos().or(Some(box_rect.center())); }
            response.context_menu(|ui| self.graph_context_menu(ui, Some(node)));
            if response.double_clicked() && matches!(node.op, NodeOp::AnimCurve { .. }) { self.curve_tab = true; self.console_active = false; self.performance_diagnostics_tab = false; self.select_only(node.id); }
            else if response.double_clicked() && matches!(node.op, NodeOp::Container { .. }) { self.enter_container(node.id); }
            else if response.clicked() { self.select_node_with_modifiers(node.id, ui.ctx().input(|input| input.modifiers)); }
            if response.drag_started() {
                if !self.selected_nodes.contains(&node.id) { self.select_only(node.id); }
                self.node_shake = Some(NodeShake::new(node.id));
                self.group_drag_node = None;
            }
            if hovered && response.dragged() && !ui.ctx().input(|input| input.pointer.middle_down()) && self.moving_port.is_none() {
                let delta = ui.ctx().input(|input| input.pointer.delta());
                let (shift, alt) = ui.ctx().input(|input| (input.modifiers.shift, input.modifiers.alt));
                let mut moving = self.selected_nodes.clone();
                for id in self.selected_nodes.clone() { moving.extend(graph_layout::linked_nodes(&graph, id, alt, shift)); }
                if moving.is_empty() { moving.insert(node.id); }
                graph_layout::translate(&mut self.node_positions, &moving, delta / self.graph_zoom);
                self.dragged_node = Some(node.id);
                if alt || shift || moving.len() > 1 {
                    self.group_drag_node = Some(node.id);
                    self.node_shake = None;
                    self.splice_hover = None;
                } else if self.group_drag_node != Some(node.id) {
                    let shaken = self.node_shake.as_mut().is_some_and(|state| state.node == node.id && state.update(delta));
                    if shaken && self.shaken_drag != Some(node.id) {
                        let mode = ui.ctx().input(|input| if input.modifiers.ctrl { "outputs" } else { "all" });
                        if self.command("graph.detach", json!({"id":node.id,"mode":mode})).is_some() {
                            self.shaken_drag = Some(node.id);
                            self.splice_hover = None;
                        }
                    }
                }
            }
            let Some(ports) = self.node_ports.get(&node.id).cloned() else { continue; };
            for output_index in 0..node.outputs.len() {
                let Some(port) = ports.output_port(output_index) else { continue; };
                let point = Self::port_at(box_rect, port);
                let channels = Self::output_socket_channels(&graph, node, output_index, 0);
                painter.circle_filled(point, (5.0 * zoom).max(3.0), Self::output_socket_color(&channels));
                let response = ui.interact(Rect::from_center_size(point, Vec2::splat((19.0 * zoom).max(12.0))), egui::Id::unique(("graph-output-port", node.id, output_index)), Sense::click_and_drag()).on_hover_text(Self::output_socket_tooltip(node, output_index, &channels));
                let ctrl = ui.ctx().input(|input| input.modifiers.ctrl);
                if response.drag_started() && ctrl {
                    self.moving_port = Some((node.id, PortSlot::Output(output_index)));
                    self.pending_source = None;
                    self.pending_input = None;
                    self.wire_dragging = false;
                } else if response.clicked() || response.drag_started() {
                    self.pending_source = Some(node.id);
                    self.pending_source_output = output_index;
                    self.rewire_original = None;
                    self.wire_dragging = response.drag_started();
                }
            }
            for input in 0..node.inputs.len() {
                let point = Self::port_at(box_rect, ports.inputs[input]);
                painter.circle_filled(point, (5.0 * zoom).max(3.0), Color32::from_rgb(132, 189, 126));
                let input_label = node.op.input_name(input);
                if zoom >= 0.43 {
                    painter.text(point - Vec2::new(0.0, 7.0 * zoom), egui::Align2::CENTER_BOTTOM, &input_label, FontId::proportional((10.0 * zoom).max(7.0)), Color32::LIGHT_GRAY);
                }
                let response = ui.interact(Rect::from_center_size(point, Vec2::splat((19.0 * zoom).max(12.0))), egui::Id::unique(("graph-input-port", node.id, input)), Sense::click_and_drag()).on_hover_text(&input_label);
                let ctrl = ui.ctx().input(|input| input.modifiers.ctrl);
                if response.drag_started() && ctrl {
                    self.moving_port = Some((node.id, PortSlot::Input(input)));
                    self.pending_source = None;
                    self.pending_input = None;
                    self.wire_dragging = false;
                } else if response.drag_started() && !ctrl {
                    self.pending_input = Some((node.id, input));
                    self.rewire_original = node.inputs[input].map(|_| (node.id, input));
                    self.pending_source = None;
                    self.wire_dragging = false;
                } else if response.clicked() && !ctrl {
                    if let Some(from) = self.pending_source.take() {
                        if self.command("graph.connect", json!({"from":from,"output":self.pending_source_output,"to":node.id,"input":input})).is_some() { self.select_only(node.id); }
                        self.wire_dragging = false;
                    }
                }
            }
        }
        self.draw_diagnostic_taps(ui, &graph, rect);
        let hovering_diagnostic = ui.ctx().pointer_hover_pos().is_some_and(|pointer| self.diagnostic_taps.iter().filter(|tap| tap.scope == self.container_path).any(|tap| {
            Rect::from_min_size(rect.min + self.graph_pan + Vec2::new(tap.position[0], tap.position[1]) * zoom, Vec2::new(168.0, 80.0) * zoom).expand(12.0 * zoom).contains(pointer)
        }));
        if background_response.drag_started() && !hovering_diagnostic && self.moving_port.is_none() && self.dragged_node.is_none() {
            if let Some(pointer) = background_response.interact_pointer_pos() {
                let closest = routes.iter().filter_map(|(from, to, input, route)| {
                    if route.len() < 2 { return None; }
                    let from_point = route[0];
                    let to_point = route[route.len() - 1];
                    let distance = Self::distance_to_segment(pointer, from_point, to_point);
                    let vector = to_point - from_point;
                    let at_source = vector.length_sq() > 0.0 && (pointer - from_point).dot(vector) < vector.length_sq() * 0.5;
                    (distance < 10.0).then_some((distance, *from, *to, *input, at_source))
                }).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, from, to, input, at_source)) = closest {
                    self.rewire_original = Some((to, input));
                    if at_source {
                        self.pending_input = Some((to, input));
                        self.pending_source = None;
                        self.wire_dragging = false;
                    } else {
                        self.pending_source = Some(from);
                        self.pending_source_output = graph.node(to).and_then(|node| node.input_outputs.get(input)).copied().unwrap_or(0);
                        self.pending_input = None;
                        self.wire_dragging = true;
                    }
                }
            }
        }
        if let Some(source_id) = self.pending_source {
            if let (Some(node), Some(position), Some(ports), Some(pointer)) = (graph.node(source_id), positions.get(&source_id), self.node_ports.get(&source_id), ui.ctx().pointer_hover_pos()) {
                if let Some(port) = ports.output_port(self.pending_source_output) {
                    painter.line_segment([Self::port_at(rect_of(node, *position), port), pointer], Stroke::new(1.5, Color32::YELLOW));
                }
            }
        }
        if let Some((target, index)) = self.pending_input {
            if let (Some(node), Some(position), Some(ports), Some(pointer)) = (graph.node(target), positions.get(&target), self.node_ports.get(&target), ui.ctx().pointer_hover_pos()) {
                painter.line_segment([Self::port_at(rect_of(node, *position), ports.inputs[index]), pointer], Stroke::new(1.5, Color32::YELLOW));
            }
            if ui.ctx().input(|input| input.pointer.primary_released()) {
                if let Some(pointer) = ui.ctx().pointer_hover_pos().filter(|_| hovered) {
                    let source = graph.nodes().iter().find_map(|node| {
                        let (Some(position), Some(ports)) = (positions.get(&node.id), self.node_ports.get(&node.id)) else { return None; };
                        (0..node.outputs.len()).find(|&output| ports.output_port(output).is_some_and(|port| Self::port_at(rect_of(node, *position), port).distance(pointer) <= (13.0 * zoom).max(10.0))).map(|output| (node.id, output))
                    });
                    if let Some((from, output)) = source {
                        self.command("graph.connect", json!({"from":from,"output":output,"to":target,"input":index}));
                    } else if self.rewire_original == Some((target, index)) {
                        self.command("graph.disconnect", json!({"to":target,"input":index}));
                    }
                }
                self.pending_input = None;
                self.rewire_original = None;
            }
        }
        if self.wire_dragging && ui.ctx().input(|input| input.pointer.primary_released()) {
            if let (Some(source), Some(pointer)) = (self.pending_source, ui.ctx().pointer_hover_pos().filter(|_| hovered)) {
                let mut destination = None;
                for node in graph.nodes() {
                    if let (Some(position), Some(ports)) = (positions.get(&node.id), self.node_ports.get(&node.id)) {
                        for (index, port) in ports.inputs.iter().enumerate() {
                            let point = Self::port_at(rect_of(node, *position), *port);
                            if point.distance(pointer) <= (13.0 * zoom).max(10.0) { destination = Some((node.id, index)); break; }
                        }
                    }
                }
                if let Some((to, input)) = destination {
                    if self.command("graph.connect", json!({"from":source,"output":self.pending_source_output,"to":to,"input":input})).is_some() {
                        self.select_only(to);
                        if let Some((original_target, original_input)) = self.rewire_original {
                            if (to, input) != (original_target, original_input) {
                                self.command("graph.disconnect", json!({"to":original_target,"input":original_input}));
                            }
                        }
                    }
                } else if let Some((target, input)) = self.rewire_original {
                    self.command("graph.disconnect", json!({"to":target,"input":input}));
                }
            }
            self.pending_source = None;
            self.pending_input = None;
            self.rewire_original = None;
            self.wire_dragging = false;
        }
        if let Some(inserted) = self.dragged_node {
            if hovered && self.group_drag_node != Some(inserted) && self.spliced_drag != Some(inserted) && self.shaken_drag != Some(inserted) {
                let crossing = graph.node(inserted).filter(|node| !node.inputs.is_empty()).and_then(|node| {
                    let position = self.node_positions.get(&inserted).copied()?;
                    let node_rect = rect_of(node, position).shrink(9.0 * zoom);
                    routes.iter().find(|(from, to, _, points)| *from != inserted && *to != inserted && Self::wire_crosses_rect(points, node_rect)).map(|(_, target, input, _)| (*target, *input))
                });
                if let Some((target, input)) = crossing {
                    let same = self.splice_hover.as_ref().is_some_and(|candidate| candidate.inserted == inserted && candidate.target == target && candidate.input == input);
                    if !same {
                        self.splice_hover = Some(SpliceHover { inserted, target, input, started: Instant::now() });
                    }
                    if let Some(node) = graph.node(inserted) {
                        if let Some(position) = self.node_positions.get(&inserted).copied() {
                            painter.rect_stroke(rect_of(node, position), egui::CornerRadius::same(3), Stroke::new(2.0, Color32::YELLOW), egui::StrokeKind::Outside);
                        }
                    }
                    let ready = self.splice_hover.as_ref().is_some_and(|candidate| candidate.started.elapsed() >= Duration::from_millis(450));
                    if ready && self.command("graph.splice", json!({"inserted":inserted,"to":target,"input":input})).is_some() {
                        self.spliced_drag = Some(inserted);
                        self.splice_hover = None;
                    } else {
                        ui.ctx().request_repaint_after(Duration::from_millis(16));
                    }
                } else {
                    self.splice_hover = None;
                }
            }
        }
        if ui.ctx().input(|input| input.pointer.primary_released()) {
            if let Some(inserted) = self.dragged_node.take() {
                if hovered && self.group_drag_node != Some(inserted) && self.shaken_drag != Some(inserted) && self.spliced_drag != Some(inserted) {
                    if let Some(node) = graph.node(inserted).filter(|node| !node.inputs.is_empty()) {
                        if let Some(position) = self.node_positions.get(&inserted).copied() {
                            let node_rect = rect_of(node, position).shrink(9.0 * zoom);
                            let crossing = routes.iter().find(|(from, to, _, points)| *from != inserted && *to != inserted && Self::wire_crosses_rect(points, node_rect));
                            if let Some((_, target, input, _)) = crossing {
                                self.command("graph.splice", json!({"inserted":inserted,"to":target,"input":input}));
                            }
                        }
                    }
                }
            }
            self.node_shake = None;
            self.group_drag_node = None;
            self.shaken_drag = None;
            self.spliced_drag = None;
            self.splice_hover = None;
        }
        if hovered && !self.container_path.is_empty() && !ui.ctx().egui_wants_keyboard_input() && ui.ctx().input(|input| input.key_pressed(egui::Key::A) && !input.modifiers.ctrl && !input.modifiers.shift && !input.modifiers.alt) {
            self.navigate_container(self.container_path.len() - 1);
            return;
        }
        if graph_can_pan && !self.context_editor_open && self.temporary_viewer.is_none() && !ui.ctx().egui_wants_keyboard_input() && ui.ctx().input(|input| input.key_pressed(egui::Key::V) && !input.modifiers.ctrl && !input.modifiers.alt && !input.modifiers.shift && !input.modifiers.command) {
            if let Some(pointer) = ui.ctx().pointer_hover_pos() {
                let hovered_node = graph.nodes().iter().enumerate().rev().find(|(index, node)| rect_of(node, self.position(node.id, *index)).expand(10.0).contains(pointer)).map(|(_, node)| node.id);
                if let Some(source) = hovered_node {
                    let source = graph.node(source).and_then(|node| if matches!(node.op, NodeOp::Viewer) { node.inputs.first().copied().flatten() } else { Some(source) });
                    if let Some(source) = source {
                        let previous_key = self.viewer_node.map(|viewer| self.controller.lock().expect("controller lock").output_dependency_key(viewer)).unwrap_or_default();
                        match TemporaryViewer::new(&graph, source, self.viewer_node, self.preview.clone(), self.viewer_dimensions, self.viewer_source_area, previous_key, self.timeline_channel.frame(), self.dirty || self.viewer_server.has_work()) {
                            Ok(temporary) => {
                                self.temporary_viewer = Some(temporary);
                                self.diagnostic_viewer = None;
                                self.dirty = true;
                                ui.ctx().request_repaint();
                            }
                            Err(error) => self.status = format!("V Preview: {error}"),
                        }
                    }
                } else if !context_rect.is_some_and(|overlay| overlay.contains(pointer)) {
                    self.add_connected_viewer_under_cursor(&graph, pointer);
                    ui.ctx().request_repaint();
                }
            }
        }
        if hovered && !ui.ctx().egui_wants_keyboard_input() && ui.ctx().input(|input| input.key_pressed(egui::Key::X) && !input.modifiers.ctrl && !input.modifiers.alt) {
            let hovered_node = ui.ctx().pointer_hover_pos().and_then(|pointer| graph.nodes().iter().enumerate().rev().find(|(index, node)| rect_of(node, self.position(node.id, *index)).contains(pointer)).map(|(_, node)| node.id));
            if let Some(id) = hovered_node {
                self.command("graph.bypass", json!({ "id": id }));
                ui.ctx().request_repaint();
            }
        }
        if graph_can_pan && background_response.drag_started() && !self.graph_middle_pan && self.pending_source.is_none() && self.pending_input.is_none() {
            self.marquee_start = background_response.interact_pointer_pos();
            self.marquee_modifiers = ui.ctx().input(|input| input.modifiers);
            self.marquee_base = self.selected_nodes.clone();
            if !self.marquee_modifiers.shift && !self.marquee_modifiers.ctrl && !self.marquee_modifiers.command { self.clear_selection(); }
        }
        if let Some(start) = self.marquee_start {
            let end = ui.ctx().pointer_hover_pos().unwrap_or(start);
            let selection_rectangle = Rect::from_two_pos(start, end).intersect(rect);
            if ui.ctx().input(|input| input.pointer.primary_down()) {
                painter.rect_filled(selection_rectangle, egui::CornerRadius::ZERO, Color32::from_rgba_unmultiplied(95, 150, 210, 35));
                painter.rect_stroke(selection_rectangle, egui::CornerRadius::ZERO, Stroke::new(1.0, Color32::from_rgb(95, 170, 230)), egui::StrokeKind::Outside);
                let within: HashSet<_> = graph.nodes().iter().filter(|node| positions.get(&node.id).is_some_and(|position| rect_of(node, *position).intersects(selection_rectangle))).map(|node| node.id).collect();
                self.selected_nodes = Self::selection_with_modifiers(&self.marquee_base, &within, self.marquee_modifiers);
                self.selected = self.selected.filter(|id| self.selected_nodes.contains(id)).or_else(|| self.selected_nodes.iter().copied().min());
                ui.ctx().request_repaint();
            } else {
                self.marquee_start = None;
                self.marquee_base.clear();
            }
        }
        if background_response.clicked() && !hovering_diagnostic && self.pending_source.is_none() && self.pending_input.is_none() && self.marquee_start.is_none() { self.clear_selection(); }
        if background_response.secondary_clicked() {
            let pointer = ui.ctx().pointer_hover_pos();
            if !hovering_diagnostic && !pointer.is_some_and(|point| graph.nodes().iter().enumerate().any(|(index, node)| rect_of(node, self.position(node.id, index)).contains(point))) {
                self.graph_context_anchor = pointer.or(Some(rect.center()));
            }
        }
        if !hovering_diagnostic { background_response.context_menu(|ui| self.graph_context_menu(ui, None)); }
    }

    fn python_startup(&mut self) {
        #[cfg(feature = "python")]
        {
            if self.python_initialized { return; }
            self.python_initialized = true;
            match PythonHost::new() {
                Ok(host) => {
                    match host.run_setup() {
                        Ok(messages) => for message in messages { self.console_log.push_str(&format!("{message}\n")); },
                        Err(error) => self.console_log.push_str(&format!("{error}\n")),
                    }
                    self.python = Some(host);
                }
                Err(error) => self.console_log.push_str(&format!("Python initialization error: {error}\n")),
            }
        }
    }
}

impl ComposeCraftApp {
    fn node_graph_panel(&mut self, ui: &mut egui::Ui, width: f32, height: f32) {
        ui.horizontal(|ui| {
            if ui.selectable_label(!self.curve_tab && !self.console_active && !self.performance_diagnostics_tab, "Node Graph").clicked() { self.curve_tab = false; self.console_active = false; self.performance_diagnostics_tab = false; }
            if ui.selectable_label(self.curve_tab && !self.console_active && !self.performance_diagnostics_tab, "Curve Editor").clicked() { self.curve_tab = true; self.console_active = false; self.performance_diagnostics_tab = false; }
            ui.add_enabled(false, egui::Button::new("Dope Sheet"));
            if ui.selectable_label(self.console_active && self.show_console, "Python Console").clicked() { self.open_console_dock(); }
            if Self::performance_diagnostics_enabled() && ui.selectable_label(self.performance_diagnostics_tab, "Diagnostics").clicked() { self.performance_diagnostics_tab = true; self.console_active = false; self.curve_tab = false; }
            if self.console_active && self.show_console {
                if ui.small_button("Float").clicked() { self.console_floating = true; self.console_active = false; }
                if ui.small_button("×").clicked() { self.show_console = false; self.console_active = false; }
            }
            if !(self.console_active && self.show_console) && !self.performance_diagnostics_tab {
                ui.separator();
                if ui.small_button("Context").clicked() { self.context_editor_open = !self.context_editor_open; }
            }
            if self.curve_tab && !self.console_active {
                ui.toggle_value(&mut self.auto_key, "Auto Key").on_hover_text("Record bound parameter edits to source curves immediately; otherwise use Ctrl+K to commit temporary tweaks");
                let has_pending = self.controller.lock().expect("controller lock").has_pending_tweaks();
                if ui.add_enabled(has_pending, egui::Button::new("Key (Ctrl+K)")).clicked() { self.command("tweak.commit", Value::Null); }
            }
            if !self.curve_tab && !self.console_active && !self.performance_diagnostics_tab && ui.small_button("All (Home)").clicked() { self.frame_all_nodes(); }
            if !self.curve_tab && !self.console_active && !self.performance_diagnostics_tab && ui.small_button("Selected (F)").clicked() { self.frame_nodes(); }
            if !self.curve_tab && !self.console_active && !self.performance_diagnostics_tab { ui.add(egui::Slider::new(&mut self.graph_zoom, 0.15..=4.0).logarithmic(true).text("Zoom")); }
        });
        if self.performance_diagnostics_tab && Self::performance_diagnostics_enabled() {
            self.graph_canvas = None;
            self.draw_performance_diagnostics(ui);
            return;
        }
        if self.context_editor_open && !self.console_active { self.context_editor(ui.ctx()); }
        if self.console_active && self.show_console && !self.console_floating {
            self.graph_canvas = None;
            ui.allocate_ui_with_layout(Vec2::new(width, (height - 35.0).max(80.0)), egui::Layout::top_down(egui::Align::Min), |ui| self.console(ui));
            return;
        }
        if self.curve_tab {
            self.graph_canvas = None;
            let graph = self.snapshot();
            let settings = self.controller.lock().expect("controller lock").settings().clone();
            let scope = self.container_scope_key();
            self.curve_editor.set_scope(scope);
            let mut time = self.timeline_channel.time();
            if let Some((id, op)) = self.curve_editor.show(ui, &graph, &settings, &mut time, width, (height-35.0).max(100.0)) {
                self.command("graph.set_op", json!({"id":id,"op":op}));
            }
            if time != self.timeline_channel.time() {
                self.playing = false;
                self.set_timeline_time(time);
                ui.ctx().request_repaint();
            }
            return;
        }
        ui.horizontal(|ui| {
            if ui.small_button("/").clicked() { self.navigate_container(0); }
            if !self.container_path.is_empty() {
                ui.separator();
                if ui.small_button("+ Input").clicked() { self.add_node_kind("container_input"); }
                if ui.small_button("+ Output").clicked() { self.add_node_kind("container_output"); }
            }
            let mut current_graph = self.controller.lock().expect("controller lock").graph().clone();
            let mut segments = Vec::new();
            for (depth, id) in self.container_path.iter().enumerate() {
                let Some(node) = current_graph.node(*id) else { break; };
                let name = node.name.clone();
                let next = match &node.op { NodeOp::Container { content, .. } => Graph::from_container_content(content).ok(), _ => None };
                segments.push((depth + 1, name));
                let Some(inner) = next else { break; };
                current_graph = inner;
            }
            for (depth, name) in segments {
                ui.label("/");
                if ui.small_button(name).clicked() { self.navigate_container(depth); }
            }
            if !self.container_path.is_empty() { ui.weak("A: up one level"); }
        });
        ui.allocate_ui_with_layout(Vec2::new(width, (height - 55.0).max(100.0)), egui::Layout::top_down(egui::Align::Min), |ui| self.draw_graph(ui));
    }

    fn workspace_panel(&mut self, ui: &mut egui::Ui, width: f32, height: f32) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let docked = self.has_docked_tools();
        let dock_height = if docked { self.tool_dock_height.clamp(130.0, (height - 230.0).max(130.0)) } else { 0.0 };
        let content_height = (height - dock_height - if docked { 4.0 } else { 0.0 } - 15.0).max(100.0);
        self.viewer_height = self.viewer_height.clamp(0.0, content_height);
        let viewer_height = if self.viewer_collapsed { 0.0 } else if self.graph_collapsed { content_height } else { self.viewer_height };
        let graph_height = if self.graph_collapsed { 0.0 } else { content_height - viewer_height };
        if graph_height <= 0.0 { self.graph_canvas = None; self.graph_middle_pan = false; }
        if viewer_height <= 0.0 { self.viewer_middle_pan = false; }
        let view = |this: &mut ComposeCraftApp, ui: &mut egui::Ui| {
            if viewer_height > 0.0 {
                ui.allocate_ui_with_layout(Vec2::new(width, viewer_height), egui::Layout::top_down(egui::Align::Min), |ui| this.viewer(ui));
            }
        };
        let graph = |this: &mut ComposeCraftApp, ui: &mut egui::Ui| {
            if graph_height > 0.0 {
                ui.allocate_ui_with_layout(Vec2::new(width, graph_height), egui::Layout::top_down(egui::Align::Min), |ui| this.node_graph_panel(ui, width, graph_height));
            }
        };
        if self.graph_above_viewer { graph(self, ui); } else { view(self, ui); }
        let (separator_rect, _) = ui.allocate_exact_size(Vec2::new(width, 4.0), Sense::hover());
        let response = ui.interact(separator_rect, egui::Id::unique("composecraft-viewer-graph-divider"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
        ui.painter().rect_filled(response.rect, egui::CornerRadius::ZERO, Color32::from_gray(55));
        let pointer = ui.ctx().pointer_hover_pos();
        let primary_down = ui.ctx().input(|input| input.pointer.primary_down());
        if response.drag_started() {
            if let Some(pointer) = pointer {
                self.workspace_drag = Some(SplitDrag { start_size: viewer_height, start_axis: pointer.y });
            }
        }
        if !primary_down { self.workspace_drag = None; }
        if let (Some(drag), Some(pointer)) = (&self.workspace_drag, pointer) {
            let direction = if self.graph_above_viewer { -1.0 } else { 1.0 };
            let target = drag.size_at(pointer.y, direction, content_height);
            self.viewer_collapsed = target < 115.0;
            self.graph_collapsed = content_height - target < 115.0;
            if !self.viewer_collapsed && !self.graph_collapsed { self.viewer_height = target; }
        }
        if response.double_clicked() {
            if self.timeline_pinned { self.timeline_at_top = !self.timeline_at_top; }
            else { self.graph_above_viewer = !self.graph_above_viewer; }
        }
        if self.graph_above_viewer { view(self, ui); } else { graph(self, ui); }
        ui.add_sized([width, 13.0], egui::Label::new(egui::RichText::new(&self.status).weak().small()));
        if docked {
            let (divider_rect, _) = ui.allocate_exact_size(Vec2::new(width, 4.0), Sense::hover());
            let divider = ui.interact(divider_rect, egui::Id::unique("composecraft-tools-bottom-divider"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
            ui.painter().rect_filled(divider.rect, egui::CornerRadius::ZERO, Color32::from_gray(55));
            let (pointer, pressed) = ui.ctx().input(|input| (input.pointer.hover_pos(), input.pointer.primary_down()));
            if divider.drag_started() {
                if let Some(pointer) = pointer { self.tool_dock_drag = Some(SplitDrag { start_size: dock_height, start_axis: pointer.y }); }
            }
            if !pressed { self.tool_dock_drag = None; }
            if let (Some(drag), Some(pointer)) = (&self.tool_dock_drag, pointer) {
                self.tool_dock_height = drag.size_at(pointer.y, -1.0, (height - 230.0).max(130.0)).max(130.0);
            }
            ui.allocate_ui_with_layout(Vec2::new(width, dock_height), egui::Layout::top_down(egui::Align::Min), |ui| self.tool_dock(ui));
        }
    }

    fn sync_inspector_blocks(&mut self) {
        let graph = self.snapshot();
        self.pinned_inspectors.retain(|id| graph.node(*id).is_some());
        self.selected_nodes.retain(|id| graph.node(*id).is_some());
        if self.selected.is_some_and(|id| !self.selected_nodes.contains(&id)) { self.selected = self.selected_nodes.iter().copied().min(); }
        self.inspector_blocks.retain(|id| graph.node(*id).is_some() && (self.pinned_inspectors.contains(id) || self.selected_nodes.contains(id)));
        for node in graph.nodes() {
            if self.selected_nodes.contains(&node.id) && !self.inspector_blocks.contains(&node.id) { self.inspector_blocks.push(node.id); }
        }
        if self.selected != self.previous_inspector_selection {
            if let Some(id) = self.selected.filter(|id| graph.node(*id).is_some()) {
                if !self.pinned_inspectors.contains(&id) {
                    self.inspector_blocks.retain(|candidate| *candidate != id);
                    self.inspector_blocks.push(id);
                }
                self.inspector_activation.insert(id, Instant::now());
                self.inspector_scroll_target = Some(id);
            }
            self.previous_inspector_selection = self.selected;
        }
        self.inspector_blocks.sort_by_key(|id| !self.pinned_inspectors.contains(id));
    }

    fn properties_panel(&mut self, ui: &mut egui::Ui) {
        self.sync_inspector_blocks();
        let graph = self.snapshot();
        let blocks = self.inspector_blocks.clone();
        egui::ScrollArea::vertical().id_salt("composecraft-properties-scroll").auto_shrink([false, false]).show(ui, |ui| {
            if let Some(id) = self.selected_diagnostic { self.diagnostic_properties(ui, id); }
            if blocks.is_empty() && self.selected_diagnostic.is_none() {
                ui.add_space(4.0);
                ui.weak("Select a node to edit its parameters.");
            }
            for id in blocks {
                let Some(node) = graph.node(id) else { continue };
                let base = if node.disabled { Color32::from_gray(100) } else { node.color.map(|color| Color32::from_rgb(color[0], color[1], color[2])).unwrap_or_else(|| Self::class_color(&node.op)) };
                let pulse = self.inspector_activation.get(&id).map(|start| (1.0 - start.elapsed().as_secs_f32() / 2.0).clamp(0.0, 1.0)).unwrap_or(0.0);
                if pulse > 0.0 { ui.ctx().request_repaint_after(Duration::from_millis(30)); }
                let header = Self::brighten(base, 1.0 + pulse * 0.1);
                let outline = Self::brighten(base, 1.1 + pulse * 0.1);
                let card_width = (ui.available_width() - 10.0).max(130.0);
                let active_layer = self.active_polycurve.get(&id).copied().unwrap_or(0);
                let has_tune = matches!(&node.op, NodeOp::PolyCurve { curve, curve_source, extra_curves, .. } if if active_layer == 0 { curve.colored.is_some() && *curve_source != CurveSource::Input } else { extra_curves.get(active_layer-1).is_some_and(|c| c.curve.colored.is_some()) });
                let mut active_tab = self.inspector_tabs.get(&id).copied().unwrap_or(0);
                if active_tab == 2 && !has_tune { active_tab = 0; }
                let response = egui::Frame::NONE
                    .fill(Color32::from_rgb(35, 35, 35))
                    .stroke(Stroke::new(1.0, outline))
                    .corner_radius(egui::CornerRadius::same(6))
                    .outer_margin(4.0)
                    .inner_margin(0.0)
                    .show(ui, |ui| {
                        ui.set_min_width(card_width);
                        egui::Frame::NONE
                            .fill(header)
                            .corner_radius(egui::CornerRadius::same(5))
                            .inner_margin(4.0)
                            .show(ui, |ui| {
                                ui.set_min_width((card_width - 8.0).max(110.0));
                                ui.horizontal(|ui| {
                                    let mut name = node.name.clone();
                                    if ui.add(egui::TextEdit::singleline(&mut name).desired_width((ui.available_width() - 62.0).max(55.0))).changed() {
                                        self.command("graph.rename", json!({ "id": id, "name": name }));
                                    }
                                    if self.icon_assets.button(ui, "center-focus", 14.0).on_hover_text("Center this node in Node Graph").clicked() {
                                        let previous = self.selected;
                                        self.selected = Some(id);
                                        self.center_selected_node();
                                        self.selected = previous;
                                    }
                                    let pinned = self.pinned_inspectors.contains(&id);
                                    let pin_icon = if pinned { "pin-fill" } else { "pin" };
                                    if self.icon_assets.button(ui, pin_icon, 14.0).on_hover_text(if pinned { "Unpin this node's parameters" } else { "Pin this node's parameters" }).clicked() {
                                        if pinned { self.pinned_inspectors.remove(&id); } else { self.pinned_inspectors.insert(id); }
                                    }
                                });
                            });
                        egui::Frame::NONE.inner_margin(6.0).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui.selectable_label(active_tab == 0, "Controls").clicked() { active_tab = 0; }
                                if has_tune && ui.selectable_label(active_tab == 2, "Tune").clicked() { active_tab = 2; }
                                if ui.selectable_label(active_tab == 1, "Node Info").clicked() { active_tab = 1; }
                            });
                            ui.separator();
                            match active_tab { 0 => self.inspector(ui,id), 2 => self.curve_tune(ui,id), _ => self.node_info(ui,id) }
                        });
                    });
                self.inspector_tabs.insert(id, active_tab);
                if self.inspector_scroll_target == Some(id) {
                    ui.scroll_to_rect(response.response.rect, Some(egui::Align::Center));
                    self.inspector_scroll_target = None;
                }
                ui.add_space(2.0);
            }
        });
    }

}

impl ComposeCraftApp {
    fn create_diagnostic_tap(&mut self, pointer: Option<Pos2>, connection: Option<(NodeId, usize)>) {
        let position = pointer.and_then(|point| self.graph_canvas.and_then(|canvas| Self::graph_point_under_cursor(canvas, self.graph_pan, self.graph_zoom, point)))
            .or_else(|| connection.and_then(|(id, _)| self.node_positions.get(&id).copied().map(|position| position + Vec2::new(210.0, 80.0))))
            .unwrap_or(Pos2::new(320.0, 170.0));
        let id = self.diagnostic_next_id;
        self.diagnostic_next_id = self.diagnostic_next_id.saturating_add(1);
        let mut tap = DiagnosticTap::new(id, self.container_path.clone(), [position.x, position.y]);
        let connected = connection.is_some_and(|(node, output)| tap.connect(&self.snapshot(), node, output));
        self.diagnostic_taps.push(tap);
        self.clear_selection();
        self.selected_diagnostic = Some(id);
        if connected { self.queue_diagnostic_probe(id); }
    }

    // Diagnostics are independent Viewer-like evaluation sinks. Re-evaluate
    // once per frame or graph revision, even if no normal Viewer uses the branch.
    fn refresh_diagnostic_sinks(&mut self) {
        let frame = self.timeline_channel.frame();
        let revision = self.controller.lock().expect("controller lock").graph_render_revision();
        if let Some(id) = self.diagnostic_viewer {
            if self.diagnostic_viewer_revision != Some(revision) { self.show_diagnostic_in_viewer(id); }
        }
        let pending: Vec<u64> = self.diagnostic_taps.iter()
            .filter(|tap| tap.needs_probe(frame, revision))
            .map(|tap| tap.id).collect();
        for id in pending { self.queue_diagnostic_probe(id); }
    }

    fn queue_diagnostic_probe(&mut self, id: u64) {
        let Some(tap) = self.diagnostic_taps.iter_mut().find(|tap| tap.id == id) else { return; };
        let Some(input) = tap.source else { self.diagnostics.push(format!("Diagnostics tap #{id}: no input connected")); self.show_diagnostics = true; return; };
        tap.generation = tap.generation.wrapping_add(1);
        let revision = self.controller.lock().expect("controller lock").graph_render_revision();
        tap.last_probe_key = Some((self.timeline_channel.frame(), revision));
        let generation = tap.generation;
        let scope = tap.scope.clone();
        let (graph, settings) = {
            let controller = self.controller.lock().expect("controller lock");
            (controller.scoped_graph(&scope).unwrap_or_default(), controller.settings().clone())
        };
        let frame = self.timeline_channel.frame();
        let mut graph = graph;
        if let Some(session) = self.effect_session.as_ref() {
            if let Ok(context) = session.context_node(graph.context_fields(), frame, self.timeline_channel.time()) { graph.set_context_override(context); }
        }
        let native_curves: Vec<Value> = self.effect_session.as_ref().map(|session| session.native_curves().iter().filter_map(|curve| {
                let mut value = serde_json::to_value(curve).ok()?;
                if let Some(object) = value.as_object_mut() { object.insert("name".into(), Value::String(composition_core::native_curve_name(curve).to_owned())); }
                Some(value)
            }).collect())
            .or_else(|| self.composition.as_ref().and_then(|runtime| runtime.native_curves()).map(|curves| curves.iter().filter_map(|curve| {
                let mut value = serde_json::to_value(curve).ok()?;
                if let Some(object) = value.as_object_mut() { object.insert("name".into(), Value::String(composition_core::native_curve_name(curve).to_owned())); }
                Some(value)
            }).collect()))
            .unwrap_or_default();
        let external: Arc<dyn composition_node_api::ExternalSource> = if let Some(source) = self.composition.as_ref().and_then(CompositionRuntime::diagnostic_source) {
            source
        } else if let Some(session) = self.effect_session.as_ref() {
            let reader = graph.nodes().iter().find(|node| node.name == composecraft_runtime::INPUT_NAME).map(|node| node.id);
            match reader {
                Some(reader) => {
                    let raster = session.float_raster().map(|(width, height, _frame, rgba)| (*width, *height, rgba.clone()));
                    Arc::new(transient_diagnostics::HostFileSource::new(Arc::new(graph.clone()), reader, raster))
                }
                None => transient_diagnostics::file_source(Arc::new(graph.clone())),
            }
        } else {
            transient_diagnostics::file_source(Arc::new(graph.clone()))
        };
        let sender = self.diagnostic_sender.clone();
        std::thread::spawn(move || {
            let message = match transient_diagnostics::probe(graph, settings, input, frame, external, native_curves) {
                Ok(summary) => summary,
                Err(error) => format!("Diagnostics tap #{id}: failed to sample input: {error}"),
            };
            let _ = sender.send((id, generation, message));
        });
    }

    fn collect_diagnostic_reports(&mut self, ctx: &egui::Context) {
        while let Ok((id, generation, message)) = self.diagnostic_receiver.try_recv() {
            if let Some(tap) = self.diagnostic_taps.iter_mut().find(|tap| tap.id == id && tap.generation == generation) {
                tap.last_report = Some(message.clone());
                self.diagnostics.push(format!("[Editor Diagnostics #{}] {}", id, message));
                self.show_diagnostics = true;
                ctx.request_repaint();
            }
        }
    }

    fn show_diagnostic_in_viewer(&mut self, id: u64) {
        let Some(tap) = self.diagnostic_taps.iter().find(|tap| tap.id == id).cloned() else { return; };
        let Some((source, output)) = tap.source else { self.status = format!("Diagnostics #{id} has no input"); return; };
        if output != 0 { self.status = format!("Diagnostics #{id}: Viewer supports the primary raster output only"); return; }
        let graph = self.controller.lock().expect("controller lock").scoped_graph(&tap.scope).unwrap_or_default();
        let key = self.viewer_node.map(|viewer| self.controller.lock().expect("controller lock").output_dependency_key(viewer)).unwrap_or_default();
        match TemporaryViewer::new(&graph, source, self.viewer_node, self.preview.clone(), self.viewer_dimensions, self.viewer_source_area, key, self.timeline_channel.frame(), true) {
            Ok(viewer) => {
                self.temporary_viewer = Some(viewer);
                self.diagnostic_viewer = Some(id);
                self.diagnostic_viewer_revision = Some(self.controller.lock().expect("controller lock").graph_render_revision());
                self.dirty = true;
            }
            Err(error) => self.status = format!("Diagnostics Viewer #{id}: {error}"),
        }
    }

    fn diagnostic_properties(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(tap) = self.diagnostic_taps.iter().find(|tap| tap.id == id).cloned() else { return; };
        egui::Frame::NONE.fill(Color32::from_rgb(38, 43, 51)).stroke(Stroke::new(1.0, Color32::from_rgb(103, 156, 207))).corner_radius(egui::CornerRadius::same(6)).inner_margin(10.0).show(ui, |ui| {
            ui.strong(format!("Diagnostics #{}", id));
            ui.weak("Editor-only. Not saved, rendered, exported or transmitted.");
            ui.separator();
            let graph = self.controller.lock().expect("controller lock").scoped_graph(&tap.scope).unwrap_or_default();
            let source = tap.source.and_then(|(node, output)| graph.node(node).map(|node| format!("{} / output {}", node.name, output))).unwrap_or("Not connected".into());
            ui.monospace(format!("Input: {source}"));
            if ui.button("Log Input Now").on_hover_text("Read the connected output once and append its types, channels and geometry to Diagnostics").clicked() {
                self.queue_diagnostic_probe(id);
            }
            if ui.button("Show in Viewer").clicked() { self.show_diagnostic_in_viewer(id); }
            if ui.button("Show Diagnostics").clicked() { self.show_diagnostics = true; }
            if ui.button("Disconnect").clicked() {
                if let Some(tap) = self.diagnostic_taps.iter_mut().find(|tap| tap.id == id) { tap.source = None; tap.generation = tap.generation.wrapping_add(1); tap.last_report = None; tap.last_probe_key = None; }
            }
            if let Some(last) = tap.last_report { ui.separator(); ui.label("Last snapshot:"); ui.monospace(last); }
            if ui.button("Remove Diagnostics Node").clicked() {
                self.diagnostic_taps.retain(|tap| tap.id != id);
                self.selected_diagnostic = None;
            }
        });
    }

    fn draw_diagnostic_taps(&mut self, ui: &mut egui::Ui, graph: &Graph, canvas: Rect) {
        let zoom = self.graph_zoom;
        let pan = self.graph_pan;
        let rect_for = |position: [f32; 2]| Rect::from_min_size(canvas.min + pan + Vec2::new(position[0], position[1]) * zoom, Vec2::new(168.0, 80.0) * zoom);
        let visible: Vec<DiagnosticTap> = self.diagnostic_taps.iter().filter(|tap| tap.scope == self.container_path).cloned().collect();
        let painter = ui.painter_at(canvas);
        let mut requests = Vec::new();
        let mut deletes = Vec::new();
        for tap in visible {
            let box_rect = rect_for(tap.position);
            let input_point = box_rect.center_top();
            if let Some((source_id, output)) = tap.source {
                if let (Some(source), Some(position), Some(ports)) = (graph.node(source_id), self.node_positions.get(&source_id), self.node_ports.get(&source_id)) {
                    let source_size = Vec2::new(if matches!(source.op, NodeOp::SdfMeta { .. }) { 168.0_f32.max(source.inputs.len() as f32 * 55.0) } else { 168.0 }, if matches!(source.op, NodeOp::Read { .. } | NodeOp::Ramp { .. }) { 144.0 } else { 80.0 }) * zoom;
                    let source_rect = Rect::from_min_size(canvas.min + self.graph_pan + position.to_vec2() * zoom, source_size);
                    if let Some(source_port) = ports.output_port(output) {
                        let start = Self::port_at(source_rect, source_port);
                        let route = Self::wire_route(start, source_port.side, input_point, Side::Top, zoom);
                        for pair in route.windows(2) { painter.line_segment([pair[0], pair[1]], Stroke::new(1.8, Color32::from_rgb(105, 183, 224))); }
                    }
                }
            }
            let border = if self.selected_diagnostic == Some(tap.id) { Color32::from_rgb(177, 229, 255) } else { Color32::from_rgb(86, 153, 191) };
            painter.rect_filled(box_rect, egui::CornerRadius::same(4), Color32::from_rgb(39, 49, 61));
            painter.rect_stroke(box_rect, egui::CornerRadius::same(4), Stroke::new(if self.selected_diagnostic == Some(tap.id) { 2.0 } else { 1.0 }, border), egui::StrokeKind::Outside);
            painter.rect_filled(Rect::from_min_size(box_rect.min, Vec2::new(box_rect.width(), 27.0 * zoom)), egui::CornerRadius::same(3), Color32::from_rgb(49, 99, 137));
            painter.text(box_rect.min + Vec2::new(9.0, 5.0) * zoom, egui::Align2::LEFT_TOP, "Diagnostics", FontId::proportional(14.0 * zoom), Color32::WHITE);
            painter.text(box_rect.min + Vec2::new(9.0, 43.0) * zoom, egui::Align2::LEFT_TOP, "Editor only · no output", FontId::proportional(10.0 * zoom), Color32::LIGHT_GRAY);
            painter.circle_filled(input_point, (5.0 * zoom).max(3.0), Color32::from_rgb(131, 209, 240));
            let body = ui.interact(box_rect, egui::Id::unique(("editor-diagnostics", tap.id)), Sense::click_and_drag());
            if body.clicked() {
                self.clear_selection();
                self.selected_diagnostic = Some(tap.id);
            }
            if body.double_clicked() { self.show_diagnostic_in_viewer(tap.id); }
            if body.dragged() && !ui.ctx().input(|input| input.pointer.middle_down()) {
                let delta = ui.ctx().input(|input| input.pointer.delta()) / zoom;
                if let Some(target) = self.diagnostic_taps.iter_mut().find(|candidate| candidate.id == tap.id) { target.position[0] += delta.x; target.position[1] += delta.y; }
            }
            body.context_menu(|ui| {
                if ui.button("Log Input Now").clicked() { requests.push(tap.id); ui.close(); }
                if ui.button("Remove Diagnostics").clicked() { deletes.push(tap.id); ui.close(); }
            });
            let port = ui.interact(Rect::from_center_size(input_point, Vec2::splat((19.0 * zoom).max(12.0))), egui::Id::unique(("editor-diagnostics-input", tap.id)), Sense::click_and_drag()).on_hover_text("Any upstream output · diagnostic only");
            let released_near = self.wire_dragging && ui.ctx().input(|input| input.pointer.primary_released()) && ui.ctx().pointer_hover_pos().is_some_and(|pointer| pointer.distance(input_point) <= (13.0 * zoom).max(11.0));
            if port.clicked() || released_near {
                if let Some(source) = self.pending_source {
                    if let Some(target) = self.diagnostic_taps.iter_mut().find(|candidate| candidate.id == tap.id) {
                        if target.connect(graph, source, self.pending_source_output) {
                            requests.push(tap.id);
                            self.clear_selection();
                            self.selected_diagnostic = Some(tap.id);
                        }
                    }
                    self.pending_source = None;
                    self.wire_dragging = false;
                    self.rewire_original = None;
                }
            }
        }
        for id in deletes {
            self.diagnostic_taps.retain(|tap| tap.id != id);
            if self.selected_diagnostic == Some(id) { self.selected_diagnostic = None; }
        }
        for id in requests { self.queue_diagnostic_probe(id); }
    }
}

impl eframe::App for ComposeCraftApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let space_down = ctx.input(|input| input.key_down(egui::Key::Space));
        if Self::viewer_space_action(self.viewer_space_held, false, space_down, false) == ViewerSpaceAction::Stop {
            self.viewer_space_held = false;
            self.playing = false;
            ctx.request_repaint();
        }
        composition_node_ofx::set_diagnostics_enabled(self.show_diagnostics && self.diagnostics.trace_ofx());
        self.diagnostics.take_ofx_events();
        if self.temporary_viewer.is_some() && self.diagnostic_viewer.is_none() && !ctx.input(|input| input.key_down(egui::Key::V)) {
            if let Some(temporary) = self.temporary_viewer.take() {
                self.cancel_viewer_render();
                let current_key = temporary.previous_viewer.map(|viewer| self.controller.lock().expect("controller lock").output_dependency_key(viewer)).unwrap_or_default();
                self.viewer_node = temporary.previous_viewer;
                self.preview = if self.effect_session.is_some() && self.remote_selected_viewer.is_none() { self.remote_source_preview.clone() } else { temporary.previous_preview };
                self.viewer_dimensions = if self.effect_session.is_some() && self.remote_selected_viewer.is_none() { self.remote_source_size } else { temporary.previous_dimensions };
                self.viewer_source_area = temporary.previous_source_area;
                self.dirty = if self.effect_session.is_some() { self.remote_selected_viewer.is_some() } else { temporary.previous_dirty || current_key != temporary.previous_dependency_key || self.timeline_channel.time() != f64::from(temporary.previous_frame) || self.preview.is_none() };
                ctx.request_repaint();
            }
        }
        if !ctx.input(|input| input.pointer.primary_down()) { self.inspector_drag = None; self.workspace_drag = None; }
        if self.composition_mode && ctx.input(|input| input.viewport().close_requested()) {
            if let Some(session) = &mut self.composition { session.commit(&self.controller); }
        }
        if ctx.input(|input| input.viewport().close_requested()) && !self.exit_authorized && !self.composition_mode {
            self.save_ui_document();
            if self.loaded_layout_pending {
                if let Ok(mut controller) = self.controller.lock() { controller.accept_loaded_layout_baseline(); }
                self.loaded_layout_pending = false;
            }
            if self.needs_save_confirmation() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.pending_action = Some(PendingAction::Exit);
            }
        }
        let composition_update = self.composition.as_mut().map(|session| (session.poll(&self.controller), session.take_preview()));
        if let Some((event, preview)) = composition_update {
            if event.imported {
                self.after_document_change();
                self.viewer_node = self.snapshot().nodes().iter().find(|node| matches!(node.op, NodeOp::Viewer)).map(|node| node.id);
            }
            if let Some(preview) = preview {
                self.viewer_dimensions = preview.canvas;
                let image = Self::viewer_rgba_image(preview.width as u32, preview.height as u32, &preview.rgba, self.viewer_divisor);
                self.preview = Some(ctx.load_texture("composition-preview", image, egui::TextureOptions::LINEAR));
            }
            if event.raised { ctx.send_viewport_cmd(egui::ViewportCommand::Focus); }
            for line in event.logs { self.diagnostics.push(line); }
            if let Some(error) = event.error {
                self.diagnostics.push(format!("ERROR: {error}"));
                self.status = format!("Composition: {error}");
            }
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        self.ui_frames += 1;
        if self.ui_frames > 1 { self.python_startup(); } else { ctx.request_repaint(); }
        #[cfg(feature = "python")]
        if let Some(host) = &self.python {
            match host.pump_qt() {
                Ok(true) => ctx.request_repaint_after(Duration::from_millis(24)),
                Ok(false) => {},
                Err(error) => {
                    if !self.console_log.contains("Qt event pump failed:") { self.console_log.push_str(&format!("Qt event pump failed: {error}\n")); }
                },
            }
        }
        // Surface Python/Qt callback results in the same GUI frame as native menu events.
        #[cfg(feature = "python")]
        if let Some(host) = self.python.as_ref() {
            match host.drain_ui_events() {
                Ok((lines, open)) => {
                    for line in lines { self.console_log.push_str(&format!("{line}\n")); }
                    if open { self.open_console_dock(); }
                }
                Err(error) => self.console_log.push_str(&format!("Python UI events: {error}\n")),
            }
        }
        self.python_editor.save(false);
        self.collect_diagnostic_reports(&ctx);
        if self.performance_diagnostics.poll(&ctx) { self.dirty = true; }
        let shortcuts = !ctx.egui_wants_keyboard_input() && !self.console_active;
        if shortcuts {
            let shift = ctx.input(|input| input.modifiers.shift);
            let ctrl = ctx.input(|input| input.modifiers.ctrl);
            if ctx.input(|input| input.key_pressed(egui::Key::Tab)) {
                self.search_anchor = ctx.pointer_hover_pos().unwrap_or(Pos2::new(120.0, 160.0));
                self.search_context_target = None;
                self.show_node_search = true;
            }
            let graph_active = !self.curve_tab && !self.performance_diagnostics_tab && self.graph_canvas.is_some_and(|canvas| ctx.pointer_hover_pos().is_some_and(|point| Self::pointer_on_layer(canvas, Some(point), egui::LayerId::background(), ctx.layer_id_at(point)))) && !self.show_node_search && !self.show_find_node && !self.show_rename && self.pending_action.is_none();
            if graph_active && ctx.input(|input| input.key_pressed(egui::Key::Delete) || input.key_pressed(egui::Key::Backspace)) { self.delete_selected(); }
            if graph_active && ctrl && ctx.input(|input| input.key_pressed(egui::Key::C)) { self.copy_selected(&ctx); }
            let pasted = ctx.input(|input| input.events.iter().rev().find_map(|event| if let egui::Event::Paste(text) = event { Some(text.clone()) } else { None }));
            if graph_active && ((ctrl && ctx.input(|input| input.key_pressed(egui::Key::V))) || pasted.is_some()) {
                self.paste_selected(pasted.as_deref(), ctx.pointer_hover_pos());
            }
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::I)) { self.add_node_kind_at("viewer", ctx.pointer_hover_pos()); }
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::D)) { self.duplicate_selected(); }
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Z)) {
                if shift { self.redo(); } else { self.undo(); }
            }
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Y)) { self.redo(); }
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::S)) { self.save_project(shift); }
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::O)) { self.request_document_action(PendingAction::Open, &ctx); }
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::N)) { self.request_document_action(PendingAction::New, &ctx); }
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::F)) { self.show_find_node = true; }
            if !ctrl && !shift {
                let graph_pointer = ctx.pointer_hover_pos().filter(|pointer| self.graph_canvas.is_some_and(|canvas| Self::pointer_on_layer(canvas, Some(*pointer), egui::LayerId::background(), ctx.layer_id_at(*pointer))));
                let overlay_open = self.show_node_search || self.show_find_node || self.show_reference || self.show_rename || self.pending_action.is_some() || (self.show_console && self.console_floating) || (self.show_render_queue && self.render_queue_floating);
                let graph_ready = Self::graph_history_shortcut_enabled(self.graph_canvas, graph_pointer, ctx.input(|input| input.modifiers), ctx.egui_wants_keyboard_input(), overlay_open);
                if graph_ready {
                    if ctx.input(|input| input.key_pressed(egui::Key::U)) { self.undo(); }
                    else if ctx.input(|input| input.key_pressed(egui::Key::Y)) { self.redo(); }
                }
                for (key, kind) in [(egui::Key::R,"read"), (egui::Key::W,"write"), (egui::Key::G,"grade"), (egui::Key::C,"color_correct"), (egui::Key::M,"merge")] {
                    if ctx.input(|input| input.key_pressed(key)) {
                        if let Some(pointer) = graph_pointer { self.add_node_kind_at(kind, Some(pointer)); }
                    }
                }
                if graph_active && ctx.input(|input| input.key_pressed(egui::Key::F)) { self.frame_nodes(); }
                if graph_active && ctx.input(|input| input.key_pressed(egui::Key::Home)) { self.frame_all_nodes(); }
                if ctx.input(|input| input.key_pressed(egui::Key::N)) { self.begin_rename(); }
                if ctx.input(|input| input.key_pressed(egui::Key::F5)) { self.queue_writes(false); }
                if ctx.input(|input| input.key_pressed(egui::Key::F7)) { self.queue_writes(true); }
            }
        }
        if !ctx.egui_wants_keyboard_input() && ctx.input(|input| input.key_pressed(egui::Key::Q) && !input.modifiers.ctrl && !input.modifiers.alt && !input.modifiers.shift && !input.modifiers.command) {
            if let Some(session) = &self.effect_session {
                match session.request_raster() {
                    Ok(()) => self.status = "AniCraft source raster refresh requested".into(),
                    Err(error) => self.status = error,
                }
            }
        }
        if !ctx.egui_wants_keyboard_input() && ctx.input(|input| input.key_pressed(egui::Key::K) && (input.modifiers.ctrl || input.modifiers.command) && !input.modifiers.alt && !input.modifiers.shift) {
            if self.controller.lock().expect("controller lock").has_pending_tweaks() { self.command("tweak.commit", Value::Null); }
        }
        self.advance_playback(&ctx);
        self.refresh_diagnostic_sinks();
        self.update_preview(&ctx);
        self.poll_thumbnail_render(&ctx);
        self.diagnostics.take_ofx_events();
        egui::CentralPanel::default().frame(egui::Frame::NONE.inner_margin(0.0)).show(ui, |ui| {
            self.menu(ui);
            ui.separator();
            let available = ui.available_size();
            let height = available.y.max(0.0);
            let divider_width = 2.0;
            let columns_width = (available.x - divider_width).max(0.0);
            let minimum_workspace = 260.0_f32.min(columns_width * 0.55);
            let minimum_inspector = 180.0_f32.min(columns_width * 0.35);
            let maximum_inspector = (columns_width - minimum_workspace).max(minimum_inspector);
            self.inspector_width = self.inspector_width.clamp(minimum_inspector, maximum_inspector);
            let inspector_width = if self.inspector_collapsed { 0.0 } else if self.workspace_collapsed { columns_width } else { self.inspector_width };
            let main_width = (columns_width - inspector_width).max(0.0);
            let (root, _) = ui.allocate_exact_size(available, Sense::hover());
            let start_x = root.left();
            let (main_rect, inspector_rect, divider_rect) = if self.inspector_on_left {
                (
                    Rect::from_min_size(Pos2::new(start_x + inspector_width + divider_width, root.top()), Vec2::new(main_width, height)),
                    Rect::from_min_size(Pos2::new(start_x, root.top()), Vec2::new(inspector_width, height)),
                    Rect::from_min_size(Pos2::new(start_x + inspector_width, root.top()), Vec2::new(divider_width, height)),
                )
            } else {
                (
                    Rect::from_min_size(Pos2::new(start_x, root.top()), Vec2::new(main_width, height)),
                    Rect::from_min_size(Pos2::new(start_x + main_width + divider_width, root.top()), Vec2::new(inspector_width, height)),
                    Rect::from_min_size(Pos2::new(start_x + main_width, root.top()), Vec2::new(divider_width, height)),
                )
            };
            if main_width > 0.0 {
                ui.scope_builder(egui::UiBuilder::new().max_rect(main_rect), |ui| {
                    ui.set_clip_rect(main_rect);
                    self.workspace_panel(ui, main_width, height);
                });
            }
            if inspector_width > 0.0 {
                ui.scope_builder(egui::UiBuilder::new().max_rect(inspector_rect), |ui| {
                    ui.set_clip_rect(inspector_rect);
                    self.properties_panel(ui);
                });
            }
            let divider_hit_rect = divider_rect.expand2(Vec2::new(9.0, 0.0)).intersect(root);
            let divider = ui.interact(divider_hit_rect, ui.make_persistent_id("composecraft-properties-divider"), Sense::click_and_drag())
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
                .on_hover_text(if self.inspector_collapsed || self.workspace_collapsed { "Click to expand, drag to resize" } else { "Drag to resize or collapse Properties" });
            let stripe_x = divider_rect.center().x;
            let line_color = if divider.hovered() || self.inspector_drag.is_some() { Color32::from_gray(184) } else { Color32::from_gray(103) };
            let line_width = if divider.hovered() || self.inspector_drag.is_some() { 2.0 } else { 1.0 };
            ui.painter().line_segment([Pos2::new(stripe_x, divider_rect.top()), Pos2::new(stripe_x, divider_rect.bottom())], Stroke::new(line_width, line_color));
            if self.inspector_collapsed || self.workspace_collapsed {
                let handle_x = stripe_x.clamp(root.left() + 8.0, root.right() - 8.0);
                let handle = Rect::from_center_size(Pos2::new(handle_x, divider_rect.center().y), Vec2::new(14.0, 28.0));
                ui.painter().rect_filled(handle, egui::CornerRadius::ZERO, Color32::from_gray(77));
                ui.painter().text(handle.center(), egui::Align2::CENTER_CENTER, if self.inspector_collapsed { if self.inspector_on_left { "▶" } else { "◀" } } else if self.inspector_on_left { "◀" } else { "▶" }, FontId::proportional(12.0), Color32::WHITE);
            }
            let pointer = ui.ctx().input(|input| input.pointer.interact_pos());
            let primary_down = ui.ctx().input(|input| input.pointer.primary_down());
            if divider.drag_started() {
                if let Some(pointer) = pointer {
                    let start_size = if self.inspector_collapsed { 0.0 } else if self.workspace_collapsed { columns_width } else { self.inspector_width };
                    self.inspector_drag = Some(SplitDrag { start_size, start_axis: pointer.x });
                }
            }
            if !primary_down { self.inspector_drag = None; }
            if let (Some(drag), Some(pointer)) = (&self.inspector_drag, pointer) {
                let direction = if self.inspector_on_left { 1.0 } else { -1.0 };
                let width = drag.size_at(pointer.x, direction, columns_width);
                match InspectorSplitState::from_drag(width, minimum_inspector, maximum_inspector) {
                    InspectorSplitState::InspectorCollapsed => {
                        self.inspector_collapsed = true;
                        self.workspace_collapsed = false;
                    }
                    InspectorSplitState::WorkspaceCollapsed => {
                        self.inspector_collapsed = false;
                        self.workspace_collapsed = true;
                    }
                    InspectorSplitState::Expanded(width) => {
                        self.inspector_collapsed = false;
                        self.workspace_collapsed = false;
                        self.inspector_width = width;
                    }
                }
                ui.ctx().request_repaint();
            }
            if divider.clicked() && (self.inspector_collapsed || self.workspace_collapsed) {
                self.inspector_collapsed = false;
                self.workspace_collapsed = false;
                self.inspector_width = self.inspector_width.clamp(minimum_inspector, maximum_inspector);
            }
            if divider.double_clicked() { self.inspector_on_left = !self.inspector_on_left; self.inspector_drag = None; }

        });
        if self.show_console && self.console_floating {
            let mut open = self.show_console;
            egui::Window::new("Python Console").open(&mut open).resizable(true).default_size([1100.0, 600.0]).show(&ctx, |ui| self.console(ui));
            self.show_console = open;
            if !open { self.console_floating = false; }
        }
        self.render_queue_window(&ctx);
        self.drawing_color_window(&ctx);
        if self.effect_session.is_some() && self.show_viewer_background_picker {
            let mut open = self.show_viewer_background_picker;
            egui::Window::new("Viewer background RGB").open(&mut open).resizable(false).default_pos(self.viewer_background_picker_position).show(&ctx, |ui| {
                ui.color_edit_button_rgb(&mut self.viewer_background_rgb);
                ui.weak("Viewer background only; no alpha and no change to rendered pixels.");
            });
            self.show_viewer_background_picker = open;
            if !open { self.save_preference("viewer_background_rgb", json!(self.viewer_background_rgb)); }
        }
        self.diagnostics.take_ofx_events();
        if self.show_diagnostics {
            let mut open = true;
            if self.diagnostics.show(&ctx, &mut open) {
                self.viewer_failure_gate.clear();
                self.dirty = true;
                ctx.request_repaint();
            }
            self.show_diagnostics = open;
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(error) = self.remote_error.clone() {
            let mut dismissed = false;
            let mut retry = false;
            egui::Window::new("ComposeCraft — local control unavailable")
                .collapsible(false).resizable(false).default_width(500.0)
                .show(&ctx, |ui| {
                    ui.colored_label(Color32::from_rgb(226, 100, 90), "Control server did not start; the editor remains available.");
                    ui.label(error);
                    ui.label("Check whether another process is using the port, then retry or choose a different port.");
                    ui.horizontal(|ui| {
                        if ui.button("Retry").clicked() { retry = true; }
                        if ui.button("Dismiss").clicked() { dismissed = true; }
                        if ui.button("Diagnostics").clicked() { self.show_diagnostics = true; }
                    });
                });
            if dismissed { self.remote_error = None; }
            else if retry { self.remote_error = None; self.toggle_remoting(); }
        }
        self.node_search_dialog(&ctx);
        self.node_find_dialog(&ctx);
        self.rename_dialog(&ctx);
        self.reference_dialog(&ctx);
        self.project_settings_dialog(&ctx);
        self.openfx_dialog(&ctx);
        self.preset_dialog(&ctx);
        self.unsaved_changes_dialog(&ctx);
        self.release_inactive_timeline_subscriptions();
        self.save_ui_document();
        self.history_ui_sync_pending = false;
        if self.loaded_layout_pending {
            if let Ok(mut controller) = self.controller.lock() { controller.accept_loaded_layout_baseline(); }
            self.loaded_layout_pending = false;
        }
        self.publish_effect_session(false);
        self.refresh_window_title(&ctx);
    }
}

impl Drop for ComposeCraftApp {
    fn drop(&mut self) {
        self.cancel_viewer_render();
        self.cancel_thumbnail_render();
        self.python_editor.save(true);
        #[cfg(feature = "python")]
        if let Some(host) = self.python.as_ref() { let _ = host.shutdown_qt(); }
        if self.show_viewer_background_picker { self.save_preference("viewer_background_rgb", json!(self.viewer_background_rgb)); }
        self.publish_effect_session(true);
    }
}

#[cfg(test)]
mod graph_ui_tests {
    use super::*;

    #[test]
    fn grade_rgb_master_shift_preserves_individual_channel_differences() {
        let mut rgb = [0.4, 1.0, 1.7];
        assert!(ComposeCraftApp::shift_rgb_preserving_balance(&mut rgb, 2.0, false));
        assert!((rgb[1] - rgb[0] - 0.6).abs() < 1e-5);
        assert!((rgb[2] - rgb[1] - 0.7).abs() < 1e-5);
        let mut gamma = [0.1, 0.5, 1.2];
        assert!(ComposeCraftApp::shift_rgb_preserving_balance(&mut gamma, -10.0, true));
        assert!(gamma.iter().all(|value| *value > 0.0));
    }

    #[test]
    fn interactive_ranges_include_existing_hdr_and_negative_values() {
        let range = ComposeCraftApp::interactive_range(16.0, 0.0, 2.0, false);
        assert!(range.contains(&16.0));
        let range = ComposeCraftApp::interactive_range(-4.0, -2.0, 2.0, false);
        assert!(range.contains(&-4.0));
        let range = ComposeCraftApp::interactive_range(0.125, 0.01, 4.0, true);
        assert!(*range.start() > 0.0);
    }

    #[test]
    fn gradient_is_discoverable_without_changing_its_serialized_ramp_kind() {
        let entries: Vec<_> = CREATE_NODE_TYPES.iter().filter(|(_, kind, _)| *kind == "ramp").collect();
        assert_eq!(entries.len(), 1, "Gradient must remain a single creatable Ramp node");
        let (label, kind, group) = *entries[0];
        assert!(label.to_ascii_lowercase().contains("gradient"));
        assert!(label.to_ascii_lowercase().contains("ramp"));
        assert_eq!(kind, "ramp");
        assert_eq!(group, "Draw");
        let op = NodeOp::ramp_default();
        assert!(matches!(op, NodeOp::Ramp { .. }));
    }

    #[test]
    fn graph_context_menu_has_unique_builtin_node_types_and_expected_groups() {
        let mut kinds = HashSet::new();
        for &(label, kind, category) in CREATE_NODE_TYPES {
            assert!(!label.is_empty() && !kind.is_empty());
            assert!(["Img", "Draw", "Clr", "Oth"].contains(&category));
            assert!(kinds.insert(kind), "duplicate node type in menu: {kind}");
        }
        assert!(kinds.contains("grade") && kinds.contains("color_correct"));
        for (kind, expected) in [("pan", "Img"), ("merge", "Img"), ("channel_math", "Img"), ("raster_mix", "Img"), ("anim_curve", "Oth"), ("external_source", "Oth")] {
            let matches: Vec<_> = CREATE_NODE_TYPES.iter().filter(|(_, key, _)| *key == kind).collect();
            assert_eq!(matches.len(), 1, "expected one menu entry for {kind}");
            assert_eq!(matches[0].2, expected, "wrong category for {kind}");
        }
        for category in ["Img", "Draw", "Clr", "Oth"] {
            assert!(CREATE_NODE_TYPES.iter().any(|(_, _, group)| *group == category), "empty menu category {category}");
        }
    }

    #[test]
    fn numbered_viewer_shortcuts_skip_nonviewer_nodes_and_preserve_order() {
        let mut graph = Graph::new();
        graph.add(NodeOp::ImageInput, "Source").unwrap();
        let first = graph.add(NodeOp::Viewer, "Viewer One").unwrap();
        graph.add(NodeOp::Crop { x: 0, y: 0, width: 32, height: 32 }, "Crop").unwrap();
        let second = graph.add(NodeOp::Viewer, "Viewer Two").unwrap();
        assert_eq!(ComposeCraftApp::viewer_shortcut_target(&graph, 0), Some(first));
        assert_eq!(ComposeCraftApp::viewer_shortcut_target(&graph, 1), Some(second));
        assert_eq!(ComposeCraftApp::viewer_shortcut_target(&graph, 2), None);
    }

    #[test]
    fn crop_corners_normalize_after_crossing() {
        assert_eq!(ComposeCraftApp::crop_from_corners([10, 5], [30, 25]), NodeOp::Crop { x: 10, y: 5, width: 20, height: 20 });
        assert_eq!(ComposeCraftApp::crop_from_corners([40, 50], [10, 5]), NodeOp::Crop { x: 10, y: 5, width: 30, height: 45 });
        assert_eq!(ComposeCraftApp::crop_from_corners([10, 5], [10, 5]), NodeOp::Crop { x: 10, y: 5, width: 1, height: 1 });
        assert_eq!(ComposeCraftApp::crop_bounds(&NodeOp::Crop { x: 10, y: 5, width: 0, height: 0 }, [100, 80]), Some([10, 5, 100, 80]));
    }

    #[test]
    fn crop_corner_ends_keep_their_direction_after_crossing() {
        let mut state = CropCornerState::from_bounds([10, 20, 50, 60]);
        assert_eq!(state.moved(0, [80, 5], [100, 100]), NodeOp::Crop { x: 50, y: 5, width: 30, height: 55 });
        assert_eq!(state.corners, [[80.0, 5.0], [50.0, 60.0]]);
        assert_eq!(state.bounds, [50, 5, 80, 60]);
        assert_eq!(state.moved(1, [90, 2], [100, 100]), NodeOp::Crop { x: 80, y: 2, width: 10, height: 3 });
        assert_eq!(state.corners, [[80.0, 5.0], [90.0, 2.0]]);
        assert_eq!(state.bounds, [80, 2, 90, 5]);
    }

    #[test]
    fn remote_output_border_uses_connected_crops_and_intersections() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::ImageInput, "AC_LAYER").unwrap();
        let first = graph.add(NodeOp::Crop { x: 10, y: 5, width: 80, height: 55 }, "Crop 1").unwrap();
        let second = graph.add(NodeOp::Crop { x: 20, y: 10, width: 50, height: 25 }, "Crop 2").unwrap();
        let output = graph.add(NodeOp::Output, composecraft_runtime::OUTPUT_NAME).unwrap();
        graph.connect(source, first, 0).unwrap();
        graph.connect(first, second, 0).unwrap();
        graph.connect(second, output, 0).unwrap();
        assert_eq!(ComposeCraftApp::remote_result_bounds(&graph, [100, 80]), Some([20, 10, 70, 35]));
        graph.set_disabled(second, true).unwrap();
        assert_eq!(ComposeCraftApp::remote_result_bounds(&graph, [100, 80]), Some([10, 5, 90, 60]));
        graph.set_disabled(first, true).unwrap();
        assert_eq!(ComposeCraftApp::remote_result_bounds(&graph, [100, 80]), Some([0, 0, 100, 80]));
    }

    #[test]
    fn merge_operation_labels_show_current_mode_on_node() {
        assert_eq!(ComposeCraftApp::merge_operation_label(MergeOperation::Transient), "Transient");
        assert_eq!(ComposeCraftApp::merge_operation_label(MergeOperation::Multiply), "Multiply");
        assert_eq!(ComposeCraftApp::merge_operation_label(MergeOperation::OnTop), "On Top");
    }

    #[test]
    fn remote_output_border_excludes_unconnected_crop_and_follows_merge_format_source() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::ImageInput, "AC_LAYER").unwrap();
        let crop = graph.add(NodeOp::Crop { x: 15, y: 8, width: 30, height: 20 }, "Branch Crop").unwrap();
        let merge = graph.add(NodeOp::merge_default(), "Merge").unwrap();
        let output = graph.add(NodeOp::Output, composecraft_runtime::OUTPUT_NAME).unwrap();
        graph.connect(source, crop, 0).unwrap();
        graph.connect(crop, merge, 0).unwrap();
        graph.connect(source, merge, 1).unwrap();
        graph.connect(merge, output, 0).unwrap();
        assert_eq!(ComposeCraftApp::remote_result_bounds(&graph, [100, 80]), Some([0, 0, 100, 80]));
        graph.replace(merge, NodeOp::Merge { operation: MergeOperation::Over, mix: 1.0, format_source: MergeFormatSource::A, swap: false }).unwrap();
        assert_eq!(ComposeCraftApp::remote_result_bounds(&graph, [100, 80]), Some([15, 8, 45, 28]));
        assert_eq!(ComposeCraftApp::remote_result_bounds(&graph, [0, 80]), None);
    }

    #[test]
    fn routes_are_direct_between_socket_centers() {
        for start in [Side::Top, Side::Right, Side::Bottom, Side::Left] {
            for end in [Side::Top, Side::Right, Side::Bottom, Side::Left] {
                let route = ComposeCraftApp::wire_route(Pos2::new(30.0, 30.0), start, Pos2::new(180.0, 210.0), end, 1.0);
                assert_eq!(route, vec![Pos2::new(30.0, 30.0), Pos2::new(180.0, 210.0)]);
            }
        }
    }

    #[test]
    fn nodes_detect_existing_wire_crossings() {
        let route = ComposeCraftApp::wire_route(Pos2::new(10.0, 20.0), Side::Right, Pos2::new(190.0, 90.0), Side::Left, 1.0);
        assert!(ComposeCraftApp::wire_crosses_rect(&route, Rect::from_min_max(Pos2::new(80.0, 40.0), Pos2::new(120.0, 100.0))));
        assert!(!ComposeCraftApp::wire_crosses_rect(&route, Rect::from_min_max(Pos2::new(100.0, 180.0), Pos2::new(150.0, 240.0))));
    }
}

#[cfg(test)]
mod shake_gesture_tests {
    use super::*;

    #[test]
    fn rapid_direction_reversals_trigger_one_detach_gesture() {
        let mut gesture = NodeShake::new(12);
        assert!(!gesture.update(Vec2::new(12.0, 0.0)));
        assert!(!gesture.update(Vec2::new(-13.0, 0.0)));
        assert!(gesture.update(Vec2::new(13.0, 0.0)));
    }

    #[test]
    fn steady_drag_and_micro_movements_do_not_trigger_detach() {
        let mut gesture = NodeShake::new(12);
        for _ in 0..5 {
            assert!(!gesture.update(Vec2::new(8.0, 0.0)));
        }
        assert!(!gesture.update(Vec2::new(-1.0, 0.0)));
    }
}

#[cfg(test)]
mod cursor_placement_tests {
    use super::*;

    #[test]
    fn floating_window_prevents_input_reaching_covered_canvas_without_blocking_uncovered_canvas() {
        let canvas = Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(800.0, 600.0));
        let canvas_layer = egui::LayerId::background();
        let floating_layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique("openfx-browser"));
        let other_floating_layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("other-dialog"));
        let pointer = Some(Pos2::new(420.0, 180.0));
        assert!(ComposeCraftApp::pointer_on_layer(canvas, pointer, canvas_layer, Some(canvas_layer)));
        assert!(!ComposeCraftApp::pointer_on_layer(canvas, pointer, canvas_layer, Some(floating_layer)));
        assert!(!ComposeCraftApp::pointer_on_layer(canvas, pointer, canvas_layer, Some(other_floating_layer)));
        assert!(!ComposeCraftApp::pointer_on_layer(canvas, pointer, canvas_layer, None));
        assert!(!ComposeCraftApp::pointer_on_layer(canvas, None, canvas_layer, Some(canvas_layer)));
        assert!(!ComposeCraftApp::pointer_on_layer(canvas, Some(Pos2::new(900.0, 180.0)), canvas_layer, Some(canvas_layer)));
        assert!(ComposeCraftApp::pointer_on_layer(canvas, Some(Pos2::new(200.0, 300.0)), canvas_layer, Some(canvas_layer)));
    }

    #[test]
    fn middle_drag_starts_only_on_its_own_canvas_and_stops_when_a_window_covers_it() {
        assert!(!ComposeCraftApp::middle_drag_allowed(false, false, true, true));
        assert!(!ComposeCraftApp::middle_drag_allowed(false, true, false, true));
        assert!(ComposeCraftApp::middle_drag_allowed(false, true, true, true));
        assert!(ComposeCraftApp::middle_drag_allowed(true, true, false, true));
        assert!(!ComposeCraftApp::middle_drag_allowed(true, false, false, true));
        assert!(!ComposeCraftApp::middle_drag_allowed(true, true, false, false));
    }

    #[test]
    fn node_graph_history_shortcuts_require_pointer_and_unmodified_keyboard() {
        let canvas = Rect::from_min_size(Pos2::new(100.0, 200.0), Vec2::new(640.0, 400.0));
        let inside = Some(Pos2::new(320.0, 380.0));
        let outside = Some(Pos2::new(10.0, 10.0));
        let modifiers = egui::Modifiers::default();
        assert!(ComposeCraftApp::graph_history_shortcut_enabled(Some(canvas), inside, modifiers, false, false));
        assert!(!ComposeCraftApp::graph_history_shortcut_enabled(Some(canvas), outside, modifiers, false, false));
        assert!(!ComposeCraftApp::graph_history_shortcut_enabled(None, inside, modifiers, false, false));
        assert!(!ComposeCraftApp::graph_history_shortcut_enabled(Some(canvas), inside, modifiers, true, false));
        assert!(!ComposeCraftApp::graph_history_shortcut_enabled(Some(canvas), inside, modifiers, false, true));
        let mut modified = modifiers;
        modified.ctrl = true;
        assert!(!ComposeCraftApp::graph_history_shortcut_enabled(Some(canvas), inside, modified, false, false));
    }

    #[test]
    fn binding_overlay_is_incident_deduplicated_and_context_aware() {
        let mut graph = Graph::new();
        let a = graph.add(NodeOp::Exposure { stops: 0.0 }, "A").unwrap();
        let b = graph.add(NodeOp::Exposure { stops: 0.0 }, "B").unwrap();
        let c = graph.add(NodeOp::Exposure { stops: 0.0 }, "C").unwrap();
        let d = graph.add(NodeOp::Exposure { stops: 0.0 }, "D").unwrap();
        graph.set_binding(a, "stops", "$center.x").unwrap();
        graph.set_binding(b, "stops", "A.stops").unwrap();
        graph.set_binding(c, "stops", "B.stops").unwrap();
        graph.set_binding(d, "stops", "Missing.stops").unwrap();
        let mut shown = HashSet::from([Some(b)]);
        assert_eq!(ComposeCraftApp::binding_overlay_edges(&graph, &shown), BTreeSet::from([(Some(a), b), (Some(b), c)]));
        shown.insert(Some(a));
        assert_eq!(ComposeCraftApp::binding_overlay_edges(&graph, &shown), BTreeSet::from([(None, a), (Some(a), b), (Some(b), c)]));
        shown.clear();
        shown.insert(None);
        assert_eq!(ComposeCraftApp::binding_overlay_edges(&graph, &shown), BTreeSet::from([(None, a)]));
        shown.clear();
        assert!(ComposeCraftApp::binding_overlay_edges(&graph, &shown).is_empty());
        graph.set_binding(c, "stops", "A.stops, $strength").unwrap();
        shown.insert(Some(c));
        assert_eq!(ComposeCraftApp::binding_overlay_edges(&graph, &shown), BTreeSet::from([(Some(a), c), (None, c)]));
        graph.set_binding(c, "stops", "A").unwrap();
        assert_eq!(ComposeCraftApp::binding_overlay_edges(&graph, &shown), BTreeSet::from([(Some(a), c)]));
    }

    #[test]
    fn keyboard_created_node_is_centered_under_cursor_with_pan_and_zoom() {
        let canvas = Rect::from_min_size(Pos2::new(100.0, 200.0), Vec2::new(800.0, 500.0));
        let target = ComposeCraftApp::graph_point_under_cursor(canvas, Vec2::new(40.0, -20.0), 2.0, Pos2::new(440.0, 380.0));
        assert_eq!(target, Some(Pos2::new(66.0, 60.0)));
    }

    #[test]
    fn panel_size_is_based_on_drag_origin_and_does_not_oscillate_after_collapse() {
        let drag = SplitDrag { start_size: 300.0, start_axis: 500.0 };
        assert_eq!(drag.size_at(700.0, -1.0, 1000.0), 100.0);
        assert_eq!(drag.size_at(700.0, -1.0, 1000.0), 100.0);
        assert_eq!(drag.size_at(400.0, -1.0, 1000.0), 400.0);
    }

    #[test]
    fn properties_split_collapses_when_dragged_past_minimum() {
        let drag = SplitDrag { start_size: 300.0, start_axis: 500.0 };
        let collapsed = drag.size_at(640.0, -1.0, 1000.0);
        assert_eq!(InspectorSplitState::from_drag(collapsed, 180.0, 740.0), InspectorSplitState::InspectorCollapsed);
        let expanded = drag.size_at(580.0, -1.0, 1000.0);
        assert_eq!(InspectorSplitState::from_drag(expanded, 180.0, 740.0), InspectorSplitState::Expanded(220.0));
    }

    #[test]
    fn properties_split_collapses_workspace_when_dragged_past_maximum() {
        let drag = SplitDrag { start_size: 500.0, start_axis: 500.0 };
        let collapsed = drag.size_at(800.0, 1.0, 1000.0);
        assert_eq!(InspectorSplitState::from_drag(collapsed, 180.0, 740.0), InspectorSplitState::WorkspaceCollapsed);
        let expanded = drag.size_at(700.0, 1.0, 1000.0);
        assert_eq!(InspectorSplitState::from_drag(expanded, 180.0, 740.0), InspectorSplitState::Expanded(700.0));
    }

    #[test]
    fn properties_split_minimum_and_maximum_are_valid_open_sizes() {
        assert_eq!(InspectorSplitState::from_drag(180.0, 180.0, 740.0), InspectorSplitState::Expanded(180.0));
        assert_eq!(InspectorSplitState::from_drag(740.0, 180.0, 740.0), InspectorSplitState::Expanded(740.0));
    }

    #[test]
    fn cursor_outside_node_graph_does_not_create_an_out_of_view_position() {
        let canvas = Rect::from_min_size(Pos2::new(100.0, 200.0), Vec2::new(800.0, 500.0));
        assert_eq!(ComposeCraftApp::graph_point_under_cursor(canvas, Vec2::ZERO, 1.0, Pos2::new(20.0, 30.0)), None);
    }
}

#[cfg(test)]
mod temporary_viewer_tests {
    use super::*;

    #[test]
    fn temporary_viewer_connects_without_mutating_real_graph() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::Background { rgba: [1.0, 0.0, 0.0, 1.0], width: 13, height: 7 }, "Source").unwrap();
        let original = graph.add(NodeOp::Viewer, "Viewer1").unwrap();
        graph.connect(source, original, 0).unwrap();
        let count = graph.nodes().len();
        let temporary = TemporaryViewer::new(&graph, source, Some(original), None, [13, 7], Some([2, 1, 13, 7]), "original-viewer".into(), 1, false).unwrap();
        assert_eq!(graph.nodes().len(), count);
        assert_eq!(temporary.graph.nodes().len(), count + 1);
        assert_eq!(temporary.graph.node(temporary.viewer).unwrap().inputs[0], Some(source));
        assert_eq!(temporary.previous_viewer, Some(original));
        assert_eq!(temporary.previous_source_area, Some([2, 1, 13, 7]));
        assert!(matches!(temporary.graph.node(temporary.viewer).unwrap().op, NodeOp::Viewer));
        assert_eq!(temporary.graph.node(original).unwrap().inputs[0], Some(source));
    }

    #[test]
    fn remote_viewer_uses_transferred_image_without_mutating_document() {
        let mut graph = Graph::new();
        let input = graph.add(NodeOp::ImageInput, composecraft_runtime::INPUT_NAME).unwrap();
        let viewer = graph.add(NodeOp::Viewer, "Viewer 1").unwrap();
        graph.connect(input, viewer, 0).unwrap();
        let source = std::path::Path::new("C:/Temp/remote_input.png");
        let preview = ComposeCraftApp::remote_preview_graph(&graph, source).unwrap();
        let Some(NodeOp::Read { filename, .. }) = preview.node(input).map(|node| &node.op) else { panic!("remote preview must use a file reader") };
        assert_eq!(filename, "C:/Temp/remote_input.png");
        assert!(matches!(&graph.node(input).unwrap().op, NodeOp::ImageInput));
        assert_eq!(preview.node(viewer).unwrap().inputs[0], Some(input));
    }

    #[test]
    fn terminal_viewer_cannot_be_a_temporary_viewer_source() {
        let mut graph = Graph::new();
        let terminal = graph.add(NodeOp::Viewer, "Viewer1").unwrap();
        assert!(TemporaryViewer::new(&graph, terminal, Some(terminal), None, [0, 0], None, String::new(), 1, false).is_err());
        assert_eq!(graph.nodes().len(), 1);
    }
}

#[cfg(test)]
mod reader_thumbnail_fit_tests {
    use super::*;

    #[test]
    fn remote_layer_thumbnail_uses_transferred_rgba_and_preserves_aspect() {
        let image = ComposeCraftApp::source_thumbnail([2, 1], &[255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
        assert_eq!(image.size, [148, 75]);
        assert_eq!(image.pixels[0], Color32::from_rgb(255, 0, 0));
        assert_eq!(image.pixels[147], Color32::from_rgb(0, 0, 255));
        assert!(ComposeCraftApp::source_thumbnail([2, 1], &[255, 0, 0, 255]).is_none());
    }

    #[test]
    fn square_read_thumbnail_is_centered_without_distortion() {
        assert_eq!(ComposeCraftApp::thumbnail_fit_bounds([1200, 1200], [148, 75]), Some([36, 0, 75, 75]));
    }

    #[test]
    fn landscape_and_portrait_thumbnails_fit_in_the_entire_box() {
        assert_eq!(ComposeCraftApp::thumbnail_fit_bounds([1920, 1080], [148, 75]), Some([7, 0, 133, 75]));
        assert_eq!(ComposeCraftApp::thumbnail_fit_bounds([1080, 1920], [148, 75]), Some([53, 0, 42, 75]));
    }

    #[test]
    fn fit_does_not_change_target_bounds_or_divide_by_zero() {
        assert_eq!(ComposeCraftApp::thumbnail_fit_bounds([148, 75], [148, 75]), Some([0, 0, 148, 75]));
        assert_eq!(ComposeCraftApp::thumbnail_fit_bounds([0, 1080], [148, 75]), None);
        assert_eq!(ComposeCraftApp::thumbnail_fit_bounds([1920, 0], [148, 75]), None);
    }
}

#[cfg(test)]
mod pan_move_marker_tests {
    use super::*;

    #[test]
    fn remote_pan_resolves_input_extent_from_transferred_raster() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::Read { filename: String::new(), first_frame: 1, last_frame: 1, before: BoundaryMode::Hold, after: BoundaryMode::Hold }, composecraft_runtime::INPUT_NAME).unwrap();
        let invert = graph.add(NodeOp::Invert, "Invert").unwrap();
        let pan = graph.add(NodeOp::pan_default(), "Pan").unwrap();
        let independent = graph.add(NodeOp::Background { rgba: [0.0, 0.0, 0.0, 1.0], width: 23, height: 17 }, "Independent").unwrap();
        graph.connect(source, invert, 0).unwrap();
        graph.connect(invert, pan, 0).unwrap();
        let path = std::env::temp_dir().join(format!("composecraft-pan-{}-{}.png", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        image::RgbaImage::new(128, 72).save(&path).unwrap();
        let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let controller = Controller::new();
            let preview = ComposeCraftApp::remote_preview_graph(&graph, &path).unwrap();
            let upstream = graph.node(pan).unwrap().inputs[0].unwrap();
            assert!(controller.transient_raster_dimensions(&graph, upstream, 1).is_err());
            let dimensions = controller.transient_raster_dimensions(&preview, upstream, 1).unwrap();
            assert_eq!(dimensions, [128, 72]);
            assert_eq!(controller.transient_raster_dimensions(&preview, independent, 1).unwrap(), [23, 17]);
            assert_eq!(ComposeCraftApp::pan_move_anchor(dimensions, [0.0, 0.0], 1.0, 1.0), Vec2::new(64.0, 36.0));
            assert!(matches!(&graph.node(source).unwrap().op, NodeOp::Read { filename, .. } if filename.is_empty()));
        }));
        let _ = std::fs::remove_file(&path);
        checked.unwrap();
    }

    #[test]
    fn move_marker_uses_input_raster_center_not_writer_canvas() {
        let destination = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(960.0, 540.0));
        let anchor = ComposeCraftApp::pan_move_anchor([640, 360], [0.0, 0.0], 1.0, 1.0);
        assert_eq!(anchor, Vec2::new(320.0, 180.0));
        assert_eq!(ComposeCraftApp::pan_move_screen_point(destination, 0.5, anchor, [0.0, 0.0]), Pos2::new(260.0, 140.0));
        assert_ne!(ComposeCraftApp::pan_move_screen_point(destination, 0.5, anchor, [0.0, 0.0]), destination.center());
    }

    #[test]
    fn marker_accounts_for_zoom_origin_and_recovers_move_from_drag() {
        let destination = Rect::from_min_size(Pos2::new(50.0, 20.0), Vec2::new(1000.0, 800.0));
        let anchor = ComposeCraftApp::pan_move_anchor([400, 200], [100.0, 20.0], 2.0, 1.0);
        assert_eq!(anchor, Vec2::new(300.0, 180.0));
        let pointer = ComposeCraftApp::pan_move_screen_point(destination, 0.75, anchor, [48.0, -12.0]);
        let restored = ComposeCraftApp::pan_move_from_screen(destination, 0.75, anchor, pointer);
        assert!((restored.x - 48.0).abs() < 0.001);
        assert!((restored.y + 12.0).abs() < 0.001);
        let old_anchor = ComposeCraftApp::pan_move_anchor([400, 200], [0.0, 0.0], 1.0, 0.0);
        assert_eq!(old_anchor, Vec2::new(400.0, 200.0));
    }
}

#[cfg(test)]
mod curve_picker_tests {
    use super::*;

    #[test]
    fn curve_picker_stays_inside_viewer_when_moved_or_resized() {
        let viewport = Rect::from_min_size(Pos2::new(20.0, 40.0), Vec2::new(400.0, 300.0));
        assert_eq!(ComposeCraftApp::curve_picker_position(viewport, Pos2::new(800.0, 900.0), 3), Pos2::new(242.0, 230.0));
        assert_eq!(ComposeCraftApp::curve_picker_position(viewport, Pos2::new(-50.0, -50.0), 1), viewport.min);
        let small = Rect::from_min_size(Pos2::new(5.0, 10.0), Vec2::new(100.0, 80.0));
        assert_eq!(ComposeCraftApp::curve_picker_position(small, Pos2::new(999.0, 999.0), 100), small.min);
    }
}

#[cfg(test)]
mod point_control_r114_tests {
    use super::*;

    #[test]
    fn four_corners_are_addressable_without_replacing_other_points() {
        let mut op = NodeOp::four_points_default();
        assert_eq!(ComposeCraftApp::onscreen_parameter_value(&op, "corner_2"), Some(json!([1.0, 1.0])));
        if let NodeOp::FourPoints { corners, corner_names } = &mut op {
            corners[2] = [0.8, 0.9];
            corner_names[2] = "tracked".into();
        }
        assert_eq!(ComposeCraftApp::onscreen_parameter_value(&op, "corner_2"), Some(json!([0.8, 0.9])));
        assert_eq!(op.onscreen_controls().len(), 4);
    }

    #[test]
    fn screen_pixel_and_normalized_positions_roundtrip_at_zoom() {
        let destination = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(200.0, 100.0));
        let screen = ComposeCraftApp::spatial_control_screen_point(destination, 0.4, [0.5, 0.25], true);
        assert_eq!(screen, Pos2::new(110.0, 45.0));
        assert_eq!(ComposeCraftApp::spatial_control_image_point(destination, 0.4, screen, true), Vec2::new(0.5, 0.25));
        let pixel = ComposeCraftApp::spatial_control_screen_point(destination, 0.4, [250.0, 125.0], false);
        assert_eq!(pixel, Pos2::new(110.0, 70.0));
        assert_eq!(ComposeCraftApp::spatial_control_image_point(destination, 0.4, pixel, false), Vec2::new(250.0, 125.0));
    }

    #[test]
    fn symmetry_and_line_expose_two_point_handles() {
        assert_eq!(NodeOp::symmetry_default().onscreen_controls().len(), 2);
        assert_eq!(NodeOp::line_default().onscreen_controls().len(), 2);
        assert_eq!(ComposeCraftApp::spatial_control_id(6, "center"), ComposeCraftApp::spatial_control_id(6, "center"));
        assert_ne!(ComposeCraftApp::spatial_control_id(6, "center"), ComposeCraftApp::spatial_control_id(6, "axis"));
        assert_ne!(ComposeCraftApp::spatial_control_id(6, "center"), ComposeCraftApp::spatial_control_id(7, "center"));
    }

    #[test]
    fn transparent_background_line_renders_visible_pixels_through_viewer() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::Background { rgba: [0.0; 4], width: 64, height: 48 }, "Background").unwrap();
        let mut operation = NodeOp::line_default();
        if let NodeOp::Line { first, second, first_name, second_name, width, .. } = &mut operation {
            *first = [10.0, 24.0];
            *second = [54.0, 24.0];
            *width = 8.0;
            first_name.clear();
            second_name.clear();
        }
        let line = graph.add(operation, "Line").unwrap();
        let viewer = graph.add(NodeOp::Viewer, "Viewer").unwrap();
        graph.connect(source, line, 0).unwrap();
        graph.connect(line, viewer, 0).unwrap();
        let settings = composecraft_runtime::ProjectSettings { width: 64, height: 48, ..Default::default() };
        let (frame, _) = render_preview_snapshot(&graph, &settings, viewer, 1, 1, &std::sync::atomic::AtomicBool::new(false)).unwrap();
        assert!(frame.pixel(32, 24).unwrap().rgba[3] > 0.99, "Line must paint over transparent Background");
        assert!(frame.pixel(32, 5).unwrap().rgba[3] < 0.001, "Line must not paint outside its stroke");
    }

    #[test]
    fn active_spatial_editor_previews_its_real_output_even_when_viewer_is_connected() {
        let mut graph = Graph::new();
        let background = graph.add(NodeOp::Background { rgba: [1.0, 0.0, 0.0, 1.0], width: 64, height: 48 }, "Background").unwrap();
        let line = graph.add(NodeOp::line_default(), "Line").unwrap();
        let viewer = graph.add(NodeOp::Viewer, "Viewer").unwrap();
        graph.connect(background, line, 0).unwrap();
        graph.connect(line, viewer, 0).unwrap();
        assert_eq!(ComposeCraftApp::selected_spatial_source(&graph, Some(line)), Some(line));
        assert_eq!(ComposeCraftApp::selected_spatial_source(&graph, Some(viewer)), None);
    }

}

#[cfg(test)]
mod onscreen_control_drag_position_tests {
    use super::*;

    #[test]
    fn toggle_and_slider_use_the_same_normalized_shift_drag() {
        let viewport = Rect::from_min_size(Pos2::new(100.0, 200.0), Vec2::new(800.0, 400.0));
        let next = ComposeCraftApp::onscreen_control_drag_position([0.2, 0.4], Vec2::new(80.0, -40.0), viewport);
        assert!((next[0] - 0.3).abs() < 0.00001);
        assert!((next[1] - 0.3).abs() < 0.00001);
    }

    #[test]
    fn curve_weight_drag_is_multiplicative_and_reversible() {
        let w = ComposeCraftApp::curve_drag_weight(1.0, -80.0);
        assert_eq!(w, 2.0);
        assert_eq!(ComposeCraftApp::curve_drag_weight(w, 80.0), 1.0);
        assert_eq!(ComposeCraftApp::curve_drag_weight(1e100, -80.0), 1e100);
        assert_eq!(ComposeCraftApp::curve_drag_weight(1e-100, 80.0), 1e-100);
    }

    #[test]
    fn shift_drag_cannot_place_a_control_outside_the_viewport() {
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 400.0));
        assert_eq!(ComposeCraftApp::onscreen_control_drag_position([0.9, 0.1], Vec2::new(300.0, -300.0), viewport), [1.0, 0.0]);
    }
}

#[cfg(test)]
mod ofx_color_control_tests {
    use super::*;

    #[test]
    fn color_values_preserve_channel_count_and_reject_non_numeric_data() {
        assert_eq!(ComposeCraftApp::ofx_color_channels(&json!([0.25, 0.5, 0.75])).map(|(_, count)| count), Some(3));
        assert_eq!(ComposeCraftApp::ofx_color_channels(&json!([0.25, 0.5, 0.75, 0.8])).map(|(_, count)| count), Some(4));
        assert!(ComposeCraftApp::ofx_color_channels(&json!([0.25, 0.5])).is_none());
        assert!(ComposeCraftApp::ofx_color_channels(&json!([0.25, "green", 0.75])).is_none());
    }

    #[test]
    fn color_control_is_shift_dragged_like_the_toggle() {
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 400.0));
        assert_eq!(ComposeCraftApp::onscreen_control_drag_position([0.2, 0.3], Vec2::new(80.0, 40.0), viewport), [0.3, 0.4]);
    }
}

#[cfg(test)]
mod viewer_failure_gate_tests {
    use super::*;

    #[test]
    fn same_failed_viewer_request_does_not_repeat_until_explicit_refresh() {
        let mut gate = ViewerFailureGate::default();
        let now = Instant::now();
        assert_eq!(gate.check(6, 1, "swirl-amount-1", now), ViewerRenderPermission::Run);
        gate.failed(6, 1, "swirl-amount-1".into());
        assert_eq!(gate.check(6, 1, "swirl-amount-1", now), ViewerRenderPermission::Suppress);
        gate.clear();
        assert_eq!(gate.check(6, 1, "swirl-amount-1", now), ViewerRenderPermission::Run);
    }

    #[test]
    fn after_error_drag_changes_are_debounced_until_stable() {
        let mut gate = ViewerFailureGate::default();
        let now = Instant::now();
        gate.failed(6, 1, "swirl-amount-1".into());
        assert_eq!(gate.check(6, 1, "swirl-amount-2", now), ViewerRenderPermission::Wait);
        assert_eq!(gate.check(6, 1, "swirl-amount-3", now + Duration::from_millis(100)), ViewerRenderPermission::Wait);
        assert_eq!(gate.check(6, 1, "swirl-amount-3", now + Duration::from_millis(200)), ViewerRenderPermission::Wait);
        assert_eq!(gate.check(6, 1, "swirl-amount-3", now + Duration::from_millis(330)), ViewerRenderPermission::Run);
        gate.failed(6, 1, "swirl-amount-3".into());
        assert_eq!(gate.check(6, 1, "swirl-amount-3", now + Duration::from_millis(400)), ViewerRenderPermission::Suppress);
    }

    #[test]
    fn independent_viewers_and_frames_are_not_throttled_by_a_failure() {
        let mut gate = ViewerFailureGate::default();
        let now = Instant::now();
        gate.failed(6, 1, "swirl-amount-1".into());
        assert_eq!(gate.check(7, 1, "another-view", now), ViewerRenderPermission::Run);
        assert_eq!(gate.check(6, 2, "swirl-amount-1", now), ViewerRenderPermission::Run);
    }
}

#[cfg(test)]
mod viewer_source_geometry_tests {
    use super::*;

    #[test]
    fn cropped_raster_onscreen_coordinates_keep_their_source_origin() {
        let destination = Rect::from_min_size(Pos2::new(100.0, 200.0), Vec2::new(90.0, 60.0));
        let crop = Some([20, 30, 200, 150]);
        let full = ComposeCraftApp::viewer_source_destination(destination, crop, 0.5);
        assert_eq!(full.min, Pos2::new(90.0, 185.0));
        assert_eq!(full.min + Vec2::new(20.0, 30.0) * 0.5, destination.min);
        assert_eq!(ComposeCraftApp::viewer_source_destination(destination, None, 0.5), destination);
    }
}

#[cfg(test)]
mod display_color_tests {
    use super::*;

    #[test]
    fn viewer_encodes_linear_rgb_with_exact_srgb_transfer() {
        let frame = composition_core::Frame { width: 1, height: 1, pixels: vec![composition_core::Pixel::from_straight([0.18, 0.0031308, 0.5, 1.0])] };
        let image = ComposeCraftApp::rendered_frame_image(&frame, "RGB", 1);
        assert_eq!(image.pixels[0], Color32::from_rgb(118, 10, 188));
        let alpha_frame = composition_core::Frame { width: 1, height: 1, pixels: vec![composition_core::Pixel::from_straight([0.18, 0.0031308, 0.5, 0.5])] };
        let image = ComposeCraftApp::rendered_frame_image(&alpha_frame, "A", 1);
        assert_eq!(image.pixels[0], Color32::from_rgb(128, 128, 128));
    }
}

#[cfg(test)]
mod viewer_space_shortcut_tests {
    use super::*;

    #[test]
    fn space_starts_only_on_fresh_press_over_viewer() {
        assert_eq!(ComposeCraftApp::viewer_space_action(false, true, true, true), ViewerSpaceAction::Start);
        assert_eq!(ComposeCraftApp::viewer_space_action(false, true, true, false), ViewerSpaceAction::None);
        assert_eq!(ComposeCraftApp::viewer_space_action(false, false, true, true), ViewerSpaceAction::None);
        assert_eq!(ComposeCraftApp::viewer_space_action(false, true, false, true), ViewerSpaceAction::None);
    }

    #[test]
    fn space_keeps_playing_when_pointer_leaves_then_stops_on_release() {
        assert_eq!(ComposeCraftApp::viewer_space_action(true, false, true, false), ViewerSpaceAction::None);
        assert_eq!(ComposeCraftApp::viewer_space_action(true, false, false, false), ViewerSpaceAction::Stop);
    }

    #[test]
    fn keyboard_capture_and_modifiers_must_disallow_start() {
        assert_eq!(ComposeCraftApp::viewer_space_action(false, true, true, false), ViewerSpaceAction::None);
    }
}

#[cfg(test)]
mod node_selection_tests {
    use super::*;

    #[test]
    fn shift_adds_and_control_toggles_without_losing_other_nodes() {
        let one = HashSet::from([1_u64]);
        let two = HashSet::from([2_u64]);
        let none = egui::Modifiers::default();
        assert_eq!(ComposeCraftApp::selection_with_modifiers(&one, &two, none), two);
        let mut shift = none;
        shift.shift = true;
        let both = ComposeCraftApp::selection_with_modifiers(&one, &two, shift);
        assert_eq!(both, HashSet::from([1, 2]));
        let mut ctrl = none;
        ctrl.ctrl = true;
        assert_eq!(ComposeCraftApp::selection_with_modifiers(&both, &one, ctrl), HashSet::from([2]));
        assert_eq!(ComposeCraftApp::selection_with_modifiers(&both, &both, ctrl), HashSet::new());
    }

    #[test]
    fn linked_drag_group_includes_selection_and_modifier_expansion() {
        let mut graph = Graph::new();
        let left = graph.add(NodeOp::Solid { rgba: [1.0; 4] }, "Left").unwrap();
        let right = graph.add(NodeOp::Invert, "Right").unwrap();
        let unrelated = graph.add(NodeOp::Invert, "Other").unwrap();
        graph.connect(left, right, 0).unwrap();
        let selected = HashSet::from([left, unrelated]);
        let mut moving = selected.clone();
        for id in selected { moving.extend(graph_layout::linked_nodes(&graph, id, false, true)); }
        assert_eq!(moving, HashSet::from([left, right, unrelated]));
    }
}

#[cfg(test)]
mod vertex_straight_rgba_tests {
    use super::*;

    #[test]
    fn zero_alpha_retains_rgb_and_restoring_alpha_does_not_change_hue() {
        let mut color = [0.25, 0.75, 0.5, 1.0];
        assert!(ComposeCraftApp::apply_straight_rgba_edit(&mut color, None, Some(0.0)));
        assert_eq!(color, [0.25, 0.75, 0.5, 0.0]);
        assert!(ComposeCraftApp::apply_straight_rgba_edit(&mut color, None, Some(0.5)));
        assert_eq!(color, [0.25, 0.75, 0.5, 0.5]);
    }

    #[test]
    fn editing_rgb_of_fully_transparent_control_does_not_change_alpha() {
        let mut color = [0.9, 0.1, 0.1, 0.0];
        assert!(ComposeCraftApp::apply_straight_rgba_edit(&mut color, Some([0.1, 0.8, 0.9]), None));
        assert_eq!(color, [0.1, 0.8, 0.9, 0.0]);
        assert!(!ComposeCraftApp::apply_straight_rgba_edit(&mut color, None, Some(0.0)));
    }

    #[test]
    fn transparent_vertex_color_survives_polycurve_json_and_native_conversion() {
        let mut curve = PolyData::default();
        curve.vertices[0].rgba = Some([0.25, 0.75, 0.5, 0.0]);
        let serialized = serde_json::to_string(&curve).unwrap();
        let restored: PolyData = serde_json::from_str(&serialized).unwrap();
        assert_eq!(restored.vertices[0].rgba, Some([0.25, 0.75, 0.5, 0.0]));
        let native = restored.native_path([1.0; 4]).unwrap();
        let control = native.controls()[0];
        assert_eq!(control.color[3], 0.0);
        assert!(control.color[0] > 0.0 && control.color[1] > control.color[0] && control.color[2] > control.color[0]);
    }
}

#[cfg(test)]
mod polycurve_multiblock_gui_tests {
    use super::*;

    #[test]
    fn additional_curve_blocks_survive_json_roundtrip() {
        let mut layers = vec![composition_core::PolyCurveLayer::default()];
        layers.push(composition_core::PolyCurveLayer::default());
        let json = serde_json::to_value(&layers).unwrap();
        let restored: Vec<composition_core::PolyCurveLayer> = serde_json::from_value(json).unwrap();
        assert_eq!(restored.len() + 1, 3);
    }

    #[test]
    fn craft_pattern_nodes_are_available_from_the_one_context_catalog() {
        for (kind, category) in [("pattern", "Draw"), ("vector_field", "Draw"), ("displace", "Img")] {
            assert!(CREATE_NODE_TYPES.iter().any(|(_, key, group)| *key == kind && *group == category), "missing builtin {kind}");
        }
        let variants = composition_core::available_pattern_presets();
        assert_eq!(variants.len(), 25);
        assert!(variants.iter().any(|(key, label)| key == "CellularSecond" && *label == "Cellular F2"));
    }
}

#[cfg(test)]
mod permanent_viewer_shortcut_tests {
    use super::*;

    #[test]
    fn selected_source_and_existing_viewer_resolve_to_same_raster_output() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::Background { rgba: [0.1, 0.2, 0.3, 1.0], width: 32, height: 24 }, "Source").unwrap();
        let viewer = graph.add(NodeOp::Viewer, "Viewer").unwrap();
        graph.connect(source, viewer, 0).unwrap();
        let unused = graph.add(NodeOp::Viewer, "Unconnected").unwrap();
        assert_eq!(ComposeCraftApp::viewer_shortcut_source(&graph, source), Some((source, 0)));
        assert_eq!(ComposeCraftApp::viewer_shortcut_source(&graph, viewer), Some((source, 0)));
        assert_eq!(ComposeCraftApp::viewer_shortcut_source(&graph, unused), None);
        assert_eq!(ComposeCraftApp::viewer_shortcut_source(&graph, 999999), None);
    }

    #[test]
    fn viewer_created_at_pointer_stays_centered_after_graph_zoom_and_pan() {
        let canvas = Rect::from_min_size(Pos2::new(180.0, 110.0), Vec2::new(800.0, 500.0));
        let pan = Vec2::new(-40.0, 25.0);
        let zoom = 1.6;
        let pointer = Pos2::new(540.0, 390.0);
        let position = ComposeCraftApp::graph_point_under_cursor(canvas, pan, zoom, pointer).unwrap();
        let on_screen_center = canvas.min + pan + (position.to_vec2() + Vec2::new(84.0, 40.0)) * zoom;
        assert!((on_screen_center.x - pointer.x).abs() < 0.001);
        assert!((on_screen_center.y - pointer.y).abs() < 0.001);
        assert!(ComposeCraftApp::graph_point_under_cursor(canvas, pan, zoom, Pos2::new(10.0, 10.0)).is_none());
    }
}

#[cfg(test)]
mod viewer_stability_regressions_r139 {
    use super::*;

    #[test]
    fn playback_uses_completed_snapshot_even_when_writer_is_connected() {
        // A live Writer preview is progressive; a played frame needs the
        // completed snapshot before the playhead advances to another frame.
        assert!(ComposeCraftApp::viewer_needs_snapshot(true, false, false, false, false, true));
        assert!(!ComposeCraftApp::viewer_needs_snapshot(false, false, false, false, false, true));
        assert!(ComposeCraftApp::viewer_needs_snapshot(false, false, false, false, false, false));
    }

    #[test]
    fn empty_intermediate_diagnostics_cannot_erase_last_completed_overlay() {
        let mut cached = HashMap::new();
        let mut visible_frame = None;
        let completed = HashMap::from([(7_u64, NodeExecutionStats { executions: 3, cache_hits: 2, inclusive_ns: 1234 })]);
        ComposeCraftApp::record_visible_node_diagnostics(&mut cached, &mut visible_frame, 18, completed);
        ComposeCraftApp::record_visible_node_diagnostics(&mut cached, &mut visible_frame, 18, HashMap::new());
        assert_eq!(visible_frame, Some(18));
        assert_eq!(ComposeCraftApp::displayed_node_diagnostics(&cached, visible_frame).unwrap().get(&7).unwrap().executions, 3);
        assert_eq!(ComposeCraftApp::displayed_node_diagnostics(&cached, visible_frame).unwrap().get(&7).unwrap().cache_hits, 2);
    }

    #[test]
    fn cached_writer_read_cannot_replace_completed_node_statistics() {
        let mut cache = HashMap::new();
        let mut visible_frame = None;
        let completed = HashMap::from([
            (9_u64, NodeExecutionStats { executions: 24, cache_hits: 0, inclusive_ns: 19_000 }),
            (14_u64, NodeExecutionStats { executions: 24, cache_hits: 0, inclusive_ns: 15_000 }),
        ]);
        ComposeCraftApp::record_visible_node_diagnostics(&mut cache, &mut visible_frame, 18, completed);
        let cached_writer = HashMap::from([(20_u64, NodeExecutionStats { executions: 0, cache_hits: 1, inclusive_ns: 0 })]);
        ComposeCraftApp::record_visible_node_diagnostics(&mut cache, &mut visible_frame, 18, cached_writer);
        assert_eq!(visible_frame, Some(18));
        let displayed = ComposeCraftApp::displayed_node_diagnostics(&cache, visible_frame).unwrap();
        assert_eq!(displayed.len(), 2);
        assert_eq!(displayed.get(&9).unwrap().executions, 24);
        assert!(!displayed.contains_key(&20));
    }

    #[test]
    fn cached_writer_of_next_frame_keeps_last_finished_frame_visible() {
        let mut cache = HashMap::new();
        let mut visible_frame = None;
        ComposeCraftApp::record_visible_node_diagnostics(&mut cache, &mut visible_frame, 18, HashMap::from([
            (9_u64, NodeExecutionStats { executions: 1, cache_hits: 3, inclusive_ns: 3_000 }),
        ]));
        ComposeCraftApp::record_visible_node_diagnostics(&mut cache, &mut visible_frame, 19, HashMap::from([
            (20_u64, NodeExecutionStats { executions: 0, cache_hits: 1, inclusive_ns: 0 }),
        ]));
        assert_eq!(visible_frame, Some(18));
        ComposeCraftApp::record_visible_node_diagnostics(&mut cache, &mut visible_frame, 19, HashMap::from([
            (9_u64, NodeExecutionStats { executions: 5, cache_hits: 0, inclusive_ns: 12_000 }),
        ]));
        assert_eq!(visible_frame, Some(19));
    }

    #[test]
    fn changing_timeline_frame_does_not_hide_last_completed_diagnostics() {
        let mut cached = HashMap::new();
        let mut visible_frame = None;
        let initial = HashMap::from([(7_u64, NodeExecutionStats { executions: 23, cache_hits: 0, inclusive_ns: 600 })]);
        ComposeCraftApp::record_visible_node_diagnostics(&mut cached, &mut visible_frame, 18, initial);
        let playhead_frame = 19;
        assert!(cached.get(&playhead_frame).is_none());
        assert_eq!(ComposeCraftApp::displayed_node_diagnostics(&cached, visible_frame).unwrap().get(&7).unwrap().executions, 23);
        ComposeCraftApp::record_visible_node_diagnostics(&mut cached, &mut visible_frame, playhead_frame, HashMap::new());
        assert_eq!(visible_frame, Some(18));
        assert_eq!(ComposeCraftApp::displayed_node_diagnostics(&cached, visible_frame).unwrap().get(&7).unwrap().executions, 23);
        let next = HashMap::from([(7_u64, NodeExecutionStats { executions: 1, cache_hits: 23, inclusive_ns: 12 })]);
        ComposeCraftApp::record_visible_node_diagnostics(&mut cached, &mut visible_frame, playhead_frame, next);
        assert_eq!(visible_frame, Some(playhead_frame));
        assert_eq!(ComposeCraftApp::displayed_node_diagnostics(&cached, visible_frame).unwrap().get(&7).unwrap().executions, 1);
    }
}

#[cfg(test)]
mod viewer_degradation_tests {
    use super::*;
    #[test] fn preview_resolution_does_not_change_source_coordinates() {
        assert_eq!(ComposeCraftApp::viewer_preview_size(1920,1080,1), [1920,1080]);
        assert_eq!(ComposeCraftApp::viewer_preview_size(1920,1080,2), [960,540]);
        assert_eq!(ComposeCraftApp::viewer_preview_size(1920,1080,4), [480,270]);
        assert_eq!(ComposeCraftApp::viewer_preview_size(5,3,4), [2,1]);
        let frame = composition_core::Frame { width: 5, height: 3, pixels: vec![composition_core::Pixel { rgba: [0.0; 4] }; 15] };
        let result = ComposeCraftApp::viewer_image(Arc::new(frame),[8,9,13,12],"RGB",4);
        assert_eq!(result.dimensions,[5,3]);
        assert_eq!(result.area,[8,9,13,12]);
        assert_eq!(result.image.unwrap().size,[2,1]);
    }
}
