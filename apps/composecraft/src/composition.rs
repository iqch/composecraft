#![forbid(unsafe_code)]

use composition_core::{Graph, NodeId, PreparedGraph, RenderSettings};
use composecraft_automation::Controller;
use composecraft_composition::{Configuration, Connection, Event, StreamingSource};
use composition_engine::{RenderEngine, RenderEvent, RenderStream};
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct CompositionRuntime {
    connection: Connection,
    engine: RenderEngine,
    stream: Option<RenderStream>,
    source: Option<Arc<StreamingSource>>,
    graph_snapshot: String,
    revision: u64,
    reader: Option<NodeId>,
    writer: Option<NodeId>,
    dimensions: Option<(u32, u32)>,
    title: String,
    preview: Option<ProgressivePreview>,
}

struct ProgressivePreview {
    full_width: u32,
    full_height: u32,
    width: usize,
    height: usize,
    data: Vec<u8>,
    dirty: bool,
    last_upload: Instant,
}

impl ProgressivePreview {
    fn new(width: u32, height: u32) -> Self {
        let ratio = (1024.0 / width.max(height) as f32).min(1.0);
        let scaled_width = ((width as f32 * ratio).round() as usize).max(1);
        let scaled_height = ((height as f32 * ratio).round() as usize).max(1);
        Self { full_width: width, full_height: height, width: scaled_width, height: scaled_height, data: vec![0; scaled_width * scaled_height * 4], dirty: false, last_upload: Instant::now() - Duration::from_secs(1) }
    }

    fn update(&mut self, stripe: &composition_engine::RenderStripe) {
        for iy in 0..self.height {
            let source_y = (iy as u64 * self.full_height as u64 / self.height as u64) as u32;
            if source_y < stripe.region.y || source_y >= stripe.region.y + stripe.region.height { continue; }
            for ix in 0..self.width {
                let source_x = (ix as u64 * self.full_width as u64 / self.width as u64) as usize;
                let index = ((source_y - stripe.region.y) as usize * self.full_width as usize) + source_x;
                if let Some(pixel) = stripe.pixels.get(index) {
                    let rgba = pixel.straight();
                    let checker = if (ix / 16 + iy / 16) % 2 == 0 { 0.24 } else { 0.33 };
                    let dest = (iy * self.width + ix) * 4;
                    for channel in 0..3 { self.data[dest + channel] = ((rgba[channel] * rgba[3] + checker * (1.0 - rgba[3])).clamp(0.0, 1.0) * 255.0).round() as u8; }
                    self.data[dest + 3] = 255;
                    self.dirty = true;
                }
            }
        }
    }
}

pub struct PreviewUpdate {
    pub width: usize,
    pub height: usize,
    pub canvas: [u32; 2],
    pub rgba: Vec<u8>,
}

#[derive(Default)]
pub struct PollResult {
    pub imported: bool,
    pub raised: bool,
    pub title: Option<String>,
    pub error: Option<String>,
    pub logs: Vec<String>,
}

impl CompositionRuntime {
    pub fn connect() -> Result<Self, String> {
        let configuration = Configuration::from_environment()?;
        let connection = Connection::connect(&configuration)?;
        Ok(Self { connection, engine: RenderEngine::new(), stream: None, source: None, graph_snapshot: String::new(), revision: 0, reader: None, writer: None, dimensions: None, title: configuration.title, preview: None })
    }

    pub fn title(&self) -> &str { &self.title }

    pub fn diagnostic_source(&self) -> Option<Arc<dyn composition_node_api::ExternalSource>> {
        let source: Arc<dyn composition_engine::RegionSource> = self.source.as_ref()?.clone();
        Some(Arc::new(composition_engine::RegionSourceAdapter { source }))
    }

    pub fn native_curves(&self) -> Option<Arc<Vec<composition_core::CurveFile>>> {
        self.source.as_ref()?.native_curve_snapshot()
    }

    fn changed(&mut self, controller: &Arc<Mutex<Controller>>) -> Result<(), String> {
        let (graph, graph_string) = {
            let state = controller.lock().map_err(|error| error.to_string())?;
            let graph = serde_json::to_value(state.graph()).map_err(|error| error.to_string())?;
            (graph.clone(), serde_json::to_string(&graph).map_err(|error| error.to_string())?)
        };
        if self.graph_snapshot == graph_string { return Ok(()); }
        self.graph_snapshot = graph_string;
        self.revision = self.revision.wrapping_add(1).max(1);
        self.engine.cancel();
        self.stream = None;
        self.dimensions = None;
        self.preview = None;
        if let (Some(reader), Some(source)) = (self.reader, self.source.as_ref()) {
            source.reset(self.revision, reader);
        }
        self.connection.send(json!({ "type": "graph.changed", "revision": self.revision, "graph": graph }))?;
        self.connection.send(json!({ "type": "reader.request", "revision": self.revision, "source": "PHC_LAYER", "accept": ["raster", "native.curves"] }))?;
        Ok(())
    }

    pub fn poll(&mut self, controller: &Arc<Mutex<Controller>>) -> PollResult {
        let mut result = PollResult::default();
        while let Ok(event) = self.connection.try_recv() {
            match event {
                Event::Initialized { graph, title } => {
                    result.logs.push(format!("session.init received: title={title:?} nodes={}", graph["nodes"].as_array().map_or(0, Vec::len)));
                    match controller.lock().map_err(|error| error.to_string()).and_then(|mut state| state.activate_composition(graph)) {
                        Ok(ids) => {
                            self.reader = ids["reader"].as_u64();
                            self.writer = ids["writer"].as_u64();
                            if let Some(reader) = self.reader { self.source = Some(Arc::new(StreamingSource::new(reader))); }
                            result.logs.push(format!("session graph activated: reader={:?} writer={:?}", self.reader, self.writer));
                            self.title = title.clone();
                            result.title = Some(title);
                            result.imported = true;
                        }
                        Err(error) => result.error = Some(format!("Composition graph initialization: {error}")),
                    }
                }
                Event::ReaderStripe { revision, width, height, y, rows, pixels } => {
                    if revision != self.revision || self.reader.is_none() {
                        if y == 0 { result.logs.push(format!("IGNORE reader.strip: incoming revision={revision}, expected={}, reader={:?}", self.revision, self.reader)); }
                        continue;
                    }
                    if y == 0 || y + rows == height || y % 256 == 0 {
                        result.logs.push(format!("reader.strip received: rev={revision} {width}x{height} y={y} rows={rows} pixels={}", pixels.len()));
                    }
                    if let Some(source) = &self.source {
                        match source.push(revision, width, height, y, rows, pixels) {
                            Ok(true) => {
                                if self.dimensions.is_none() {
                                    self.dimensions = Some((width, height));
                                    self.preview = Some(ProgressivePreview::new(width, height));
                                    result.logs.push(format!("Reader initialized; starting Writer render at {width}x{height}, graph rev={revision}"));
                                    match self.start_render(controller, width, height) {
                                        Ok(()) => {},
                                        Err(error) => {
                                            result.logs.push(format!("ERROR starting Writer render: {error}"));
                                            let _ = self.connection.send(json!({"type":"error", "message":format!("ComposeCraft Writer start: {error}")}));
                                            result.error = Some(error);
                                        },
                                    }
                                }
                            }
                            Ok(false) => {},
                            Err(error) => {
                                result.logs.push(format!("ERROR reader.strip rejected: {error}"));
                                let _ = self.connection.send(json!({"type":"error", "message":format!("ComposeCraft Reader: {error}")}));
                                result.error = Some(format!("Composition Reader: {error}"));
                            },
                        }
                    }
                }
                Event::ReaderCurves { revision, frame, curves } => {
                    if revision != self.revision || self.reader.is_none() { continue; }
                    if let Some(source) = &self.source {
                        match source.push_native_curves(revision, frame, curves) {
                            Ok(true) => {
                                result.logs.push(format!("Native CurveFile frame accepted: revision={revision}, frame={frame}"));
                                if let Some((width, height)) = self.dimensions {
                                    // Cancel old ROI evaluation and start with the new immutable geometry snapshot.
                                    self.stream = None;
                                    self.preview = Some(ProgressivePreview::new(width, height));
                                    if let Err(error) = self.start_render(controller, width, height) { result.error = Some(error); }
                                }
                            }
                            Ok(false) => {},
                            Err(error) => result.error = Some(format!("Native CurveFile input: {error}")),
                        }
                    }
                }
                Event::RaiseWindow => result.raised = true,
                Event::Closed => {
                    result.logs.push("IPC closed by PhotoCraft (EOF)".into());
                    if result.error.is_none() { result.error = Some("PhotoCraft Composition connection closed".into()); }
                },
                Event::Failed(error) => {
                    result.logs.push(format!("IPC ERROR: {error}"));
                    if result.error.is_none() { result.error = Some(error); }
                },
            }
        }
        if self.reader.is_some() && result.error.is_none() {
            let prior_revision = self.revision;
            if let Err(error) = self.changed(controller) {
                result.logs.push(format!("ERROR notifying PhotoCraft: {error}"));
                result.error = Some(error);
            } else if self.revision != prior_revision {
                result.logs.push(format!("graph.changed rev={}; reader.request PHC_LAYER queued", self.revision));
            }
        }
        let mut finished = false;
        if let Some(stream) = &self.stream {
            for _ in 0..8 {
                match stream.try_next() {
                    Ok(RenderEvent::Stripe(mut stripe)) => {
                        if stripe.revision != self.engine.revision() {
                            result.logs.push(format!("DROP stale Writer stripe engine rev={}", stripe.revision));
                            continue;
                        }
                        stripe.revision = self.revision;
                        if let Some(preview) = &mut self.preview { preview.update(&stripe); }
                        if let Some((width, height)) = self.dimensions {
                            if stripe.region.y == 0 || stripe.region.y + stripe.region.height == height || stripe.region.y % 256 == 0 {
                                result.logs.push(format!("writer.strip queued: graph rev={} {}x{} y={} rows={}", self.revision, width, height, stripe.region.y, stripe.region.height));
                            }
                            if let Err(error) = self.connection.send_stripe(stripe, width, height) {
                                result.logs.push(format!("ERROR queueing Writer stripe: {error}"));
                                result.error = Some(error);
                                break;
                            }
                        }
                    }
                    Ok(RenderEvent::Completed { .. }) => { result.logs.push("Writer render completed".into()); finished = true; break; }
                    Ok(RenderEvent::Cancelled { .. }) => { result.logs.push("Writer render cancelled".into()); finished = true; break; }
                    Ok(RenderEvent::Failed { reason, .. }) => {
                        let _ = self.connection.send(json!({ "type": "error", "message": reason }));
                        result.logs.push(format!("Writer render failed: {reason}"));
                        result.error = Some(reason);
                        finished = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => { result.logs.push("Writer render channel disconnected".into()); finished = true; break; }
                }
            }
        }
        if finished { self.stream = None; }
        result
    }

    fn start_render(&mut self, controller: &Arc<Mutex<Controller>>, width: u32, height: u32) -> Result<(), String> {
        let writer = self.writer.ok_or("Composition Writer is not initialized")?;
        let graph: Graph = controller.lock().map_err(|error| error.to_string())?.graph().clone();
        let source = self.source.as_ref().ok_or("Composition Reader is not initialized")?.clone();
        let prepared = PreparedGraph::new(graph, RenderSettings::for_output(writer, width, height))?;
        self.stream = Some(self.engine.submit(Arc::new(prepared), source));
        Ok(())
    }

    pub fn take_preview(&mut self) -> Option<PreviewUpdate> {
        let preview = self.preview.as_mut()?;
        if !preview.dirty || preview.last_upload.elapsed() < Duration::from_millis(100) { return None; }
        preview.dirty = false;
        preview.last_upload = Instant::now();
        Some(PreviewUpdate { width: preview.width, height: preview.height, canvas: [preview.full_width, preview.full_height], rgba: preview.data.clone() })
    }

    pub fn commit(&mut self, controller: &Arc<Mutex<Controller>>) {
        let _ = self.changed(controller);
    }
}
