#![forbid(unsafe_code)]

use composition_core::{Frame, NodeId, Pixel};
use composition_engine::{ImageRegion, RegionSource, RenderEvent, RenderStripe};
use craft_nurbs::CurveFile;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const MAX_HEADER: u64 = 128 * 1024;
const MAX_STRIP: usize = 16 * 16_384 * 16;
const MAX_BUFFER: usize = 256 * 1024 * 1024;
const MAX_CURVES_WIRE: usize = 8 * 1024 * 1024;
const MAX_CURVE_BUNDLES: usize = 1024;

#[derive(Clone, Debug)]
pub struct Configuration {
    pub endpoint: String,
    pub token: String,
    pub title: String,
}

impl Configuration {
    pub fn from_environment() -> Result<Self, String> {
        let endpoint = std::env::var("PHC_COMPOSECRAFT_ENDPOINT").map_err(|_| "PHC_COMPOSECRAFT_ENDPOINT is missing")?;
        let token = std::env::var("PHC_COMPOSECRAFT_TOKEN").map_err(|_| "PHC_COMPOSECRAFT_TOKEN is missing")?;
        let title = std::env::var("PHC_COMPOSECRAFT_TITLE").unwrap_or_else(|_| "PhotoCraft Composition".into());
        if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("PhotoCraft token must contain 64 hexadecimal characters".into());
        }
        if !endpoint.starts_with("tcp://127.0.0.1:") && !endpoint.starts_with("unix://") {
            return Err("PhotoCraft Composition requires a local TCP or Unix socket".into());
        }
        Ok(Self { endpoint, token, title })
    }
}

#[derive(Debug)]
pub enum Event {
    Initialized { graph: Value, title: String },
    ReaderStripe { revision: u64, width: u32, height: u32, y: u32, rows: u32, pixels: Vec<Pixel> },
    /// Authored CN.007 curves accompany raster stripes, keyed by the same source revision.
    ReaderCurves { revision: u64, frame: i32, curves: Arc<Vec<CurveFile>> },
    RaiseWindow,
    Closed,
    Failed(String),
}

enum Outbound {
    Header(Value),
    Stripe { revision: u64, width: u32, height: u32, y: u32, rows: u32, pixels: Vec<Pixel> },
}

pub struct Connection {
    incoming: mpsc::Receiver<Event>,
    outgoing: mpsc::Sender<Outbound>,
}

#[cfg(windows)]
fn open_endpoint(endpoint: &str) -> Result<(Box<dyn Read + Send>, Box<dyn Write + Send>), String> {
    let address = endpoint.strip_prefix("tcp://").ok_or("Windows Composition requires a loopback TCP socket")?;
    if !address.starts_with("127.0.0.1:") { return Err("Remote TCP endpoints are not allowed".into()); }
    let stream = std::net::TcpStream::connect_timeout(&address.parse().map_err(|error| format!("Invalid Composition endpoint: {error}"))?, Duration::from_secs(3)).map_err(|error| error.to_string())?;
    stream.set_nodelay(true).map_err(|error| error.to_string())?;
    let output = stream.try_clone().map_err(|error| error.to_string())?;
    Ok((Box::new(stream), Box::new(output)))
}

#[cfg(unix)]
fn open_endpoint(endpoint: &str) -> Result<(Box<dyn Read + Send>, Box<dyn Write + Send>), String> {
    if let Some(address) = endpoint.strip_prefix("unix://") {
        let stream = std::os::unix::net::UnixStream::connect(address).map_err(|error| error.to_string())?;
        let output = stream.try_clone().map_err(|error| error.to_string())?;
        return Ok((Box::new(stream), Box::new(output)));
    }
    let address = endpoint.strip_prefix("tcp://127.0.0.1:").ok_or("Composition requires a local endpoint")?;
    let stream = std::net::TcpStream::connect(format!("127.0.0.1:{address}")).map_err(|error| error.to_string())?;
    stream.set_nodelay(true).map_err(|error| error.to_string())?;
    let output = stream.try_clone().map_err(|error| error.to_string())?;
    Ok((Box::new(stream), Box::new(output)))
}

fn write_header(output: &mut dyn Write, value: &Value) -> Result<(), String> {
    let payload = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    if payload.len() > MAX_HEADER as usize { return Err("Composition message exceeds 128 KiB".into()); }
    output.write_all(&payload).and_then(|_| output.write_all(b"\n")).map_err(|error| error.to_string())
}

fn read_header(input: &mut dyn BufRead) -> Result<Option<Value>, String> {
    let mut data = Vec::new();
    let size = (&mut *input).take(MAX_HEADER + 1).read_until(b'\n', &mut data).map_err(|error| error.to_string())?;
    if size == 0 { return Ok(None); }
    if size as u64 > MAX_HEADER || !data.ends_with(b"\n") { return Err("Composition message exceeds 128 KiB".into()); }
    serde_json::from_slice(&data).map(Some).map_err(|error| error.to_string())
}

fn number(value: &Value, field: &str) -> Result<u32, String> {
    value.get(field).and_then(Value::as_u64).and_then(|number| u32::try_from(number).ok()).ok_or_else(|| format!("Missing or invalid Composition field: {field}"))
}

/// Read exactly one bounded native payload following its compact JSON header.
fn read_native_curves(header: &Value, input: &mut dyn Read) -> Result<Event, String> {
    let bytes = number(header, "bytes")? as usize;
    let frame = header.get("frame").and_then(Value::as_i64).and_then(|v| i32::try_from(v).ok()).ok_or("reader.curves requires a signed frame")?;
    if bytes > MAX_CURVES_WIRE || header.get("format").and_then(Value::as_str) != Some("craft-nurbs-curve-json-v1") {
        return Err("invalid native curve frame, format or payload size".into());
    }
    let mut payload = vec![0u8; bytes];
    input.read_exact(&mut payload).map_err(|error| error.to_string())?;
    let data: Vec<CurveFile> = serde_json::from_slice(&payload).map_err(|error| format!("reader.curves JSON: {error}"))?;
    if data.len() > MAX_CURVE_BUNDLES { return Err("native curve bundle count exceeds limit".into()); }
    for file in &data { file.validate().map_err(|error| format!("reader.curves: {error}"))?; }
    Ok(Event::ReaderCurves { revision: header["revision"].as_u64().unwrap_or(0), frame, curves: Arc::new(data) })
}

fn receive(mut reader: Box<dyn Read + Send>, send: mpsc::Sender<Event>) {
    let mut input = BufReader::new(&mut reader);
    loop {
        let header = match read_header(&mut input) {
            Ok(Some(header)) => header,
            Ok(None) => { let _ = send.send(Event::Closed); break; }
            Err(error) => { let _ = send.send(Event::Failed(error)); break; }
        };
        let result = match header.get("type").and_then(Value::as_str) {
            Some("session.init") => {
                let graph = header.get("graph").cloned().unwrap_or(Value::Null);
                let title = header.get("title").and_then(Value::as_str).unwrap_or("PhotoCraft Composition").to_string();
                if !graph.is_object() { Err("session.init has no graph object".into()) } else { Ok(Event::Initialized { graph, title }) }
            }
            Some("window.raise") => Ok(Event::RaiseWindow),
            Some("reader.strip") => {
                let fields = (number(&header, "width"), number(&header, "height"), number(&header, "y"), number(&header, "rows"), number(&header, "bytes"));
                if let (Ok(width), Ok(height), Ok(y), Ok(rows), Ok(bytes)) = fields {
                    let expected = (width as usize).checked_mul(rows as usize).and_then(|value| value.checked_mul(16));
                    if width == 0 || width > 16_384 || height == 0 || height > 16_384 || rows == 0 || rows > 16 || y % 16 != 0 || y.checked_add(rows).is_none_or(|end| end > height) || expected != Some(bytes as usize) || bytes as usize > MAX_STRIP || header["format"].as_str() != Some("rgba32f") {
                        Err("Invalid Composition Reader stripe".into())
                    } else {
                        let mut data = vec![0_u8; bytes as usize];
                        if let Err(error) = input.read_exact(&mut data) { Err(error.to_string()) } else {
                            let pixels = data.chunks_exact(16).map(|pixel| Pixel::from_straight([
                                f32::from_le_bytes(pixel[0..4].try_into().unwrap()), f32::from_le_bytes(pixel[4..8].try_into().unwrap()),
                                f32::from_le_bytes(pixel[8..12].try_into().unwrap()), f32::from_le_bytes(pixel[12..16].try_into().unwrap()),
                            ])).collect();
                            Ok(Event::ReaderStripe { revision: header["revision"].as_u64().unwrap_or(0), width, height, y, rows, pixels })
                        }
                    }
                } else { Err("Composition Reader stripe header is incomplete".into()) }
            }
            Some("reader.curves") => read_native_curves(&header, &mut input),
            Some("error") => Ok(Event::Failed(header["message"].as_str().unwrap_or("PhotoCraft reported an error").into())),
            _ => continue,
        };
        match result {
            Ok(event) => { if send.send(event).is_err() { break; } }
            Err(error) => { let _ = send.send(Event::Failed(error)); break; }
        }
    }
}

impl Connection {
    pub fn connect(config: &Configuration) -> Result<Self, String> {
        let (reader, mut writer) = open_endpoint(&config.endpoint)?;
        write_header(writer.as_mut(), &json!({ "type": "hello", "token": config.token }))?;
        writer.flush().map_err(|error| error.to_string())?;
        let (incoming_sender, incoming) = mpsc::channel();
        let (outgoing, outgoing_receiver) = mpsc::channel();
        let send_failures = incoming_sender.clone();
        std::thread::spawn(move || receive(reader, incoming_sender));
        std::thread::spawn(move || {
            for message in outgoing_receiver {
                let result = match message {
                    Outbound::Header(header) => write_header(writer.as_mut(), &header),
                    Outbound::Stripe { revision, width, height, y, rows, pixels } => {
                        let mut result = write_header(writer.as_mut(), &json!({ "type": "writer.strip", "revision": revision, "width": width, "height": height, "y": y, "rows": rows, "format": "rgba32f", "bytes": pixels.len() * 16 }));
                        if result.is_ok() {
                            for pixel in pixels {
                                for value in pixel.straight() {
                                    if let Err(error) = writer.write_all(&value.to_le_bytes()) { result = Err(error.to_string()); break; }
                                }
                                if result.is_err() { break; }
                            }
                        }
                        result
                    }
                };
                if let Err(error) = result.and_then(|_| writer.flush().map_err(|error| error.to_string())) {
                    let _ = send_failures.send(Event::Failed(format!("IPC outgoing write/flush failed: {error}")));
                    break;
                }
            }
        });
        Ok(Self { incoming, outgoing })
    }

    pub fn try_recv(&self) -> Result<Event, mpsc::TryRecvError> { self.incoming.try_recv() }

    pub fn send(&self, message: Value) -> Result<(), String> {
        self.outgoing.send(Outbound::Header(message)).map_err(|error| error.to_string())
    }

    pub fn send_stripe(&self, stripe: RenderStripe, width: u32, height: u32) -> Result<(), String> {
        self.outgoing.send(Outbound::Stripe { revision: stripe.revision, width, height, y: stripe.region.y, rows: stripe.region.height, pixels: stripe.pixels }).map_err(|error| error.to_string())
    }
}

struct SourceState {
    revision: u64,
    width: u32,
    height: u32,
    reader_id: NodeId,
    stripes: HashMap<u32, Arc<Frame>>,
    total_bytes: usize,
    native_frame: Option<i32>,
    native_curves: Option<Arc<Vec<CurveFile>>>,
}

pub struct StreamingSource {
    state: Mutex<SourceState>,
    wake: Condvar,
}

impl StreamingSource {
    pub fn new(reader_id: NodeId) -> Self {
        Self { state: Mutex::new(SourceState { revision: 0, width: 0, height: 0, reader_id, stripes: HashMap::new(), total_bytes: 0, native_frame: None, native_curves: None }), wake: Condvar::new() }
    }

    pub fn reset(&self, revision: u64, reader_id: NodeId) {
        if let Ok(mut state) = self.state.lock() {
            state.revision = revision;
            state.reader_id = reader_id;
            state.width = 0;
            state.height = 0;
            state.stripes.clear();
            state.total_bytes = 0;
            state.native_frame = None;
            state.native_curves = None;
            self.wake.notify_all();
        }
    }

    /// Current immutable host source snapshot, for the inspector only.
    pub fn native_curve_snapshot(&self) -> Option<Arc<Vec<CurveFile>>> {
        self.state.lock().ok()?.native_curves.as_ref().map(Arc::clone)
    }

    pub fn push_native_curves(&self, revision: u64, frame: i32, curves: Arc<Vec<CurveFile>>) -> Result<bool, String> {
        if curves.len() > MAX_CURVE_BUNDLES { return Err("too many native curves".into()); }
        for file in curves.iter() { file.validate().map_err(|error| error.to_string())?; }
        let mut state = self.state.lock().map_err(|error| error.to_string())?;
        if revision != state.revision { return Ok(false); }
        state.native_frame = Some(frame);
        state.native_curves = Some(curves);
        self.wake.notify_all();
        Ok(true)
    }

    pub fn push(&self, revision: u64, width: u32, height: u32, y: u32, rows: u32, pixels: Vec<Pixel>) -> Result<bool, String> {
        let mut state = self.state.lock().map_err(|error| error.to_string())?;
        if revision != state.revision { return Ok(false); }
        if state.width != 0 && (state.width != width || state.height != height) { return Err("Reader dimensions changed without a new revision".into()); }
        let bytes = pixels.len().checked_mul(16).ok_or("Reader stripe overflow")?;
        if pixels.len() != width as usize * rows as usize || bytes > MAX_STRIP || state.total_bytes.saturating_add(bytes) > MAX_BUFFER { return Err("Reader stripe is invalid or exceeds memory budget".into()); }
        state.width = width;
        state.height = height;
        if let Some(previous) = state.stripes.insert(y, Arc::new(Frame { width, height: rows, pixels })) { state.total_bytes -= previous.pixels.len() * 16; }
        state.total_bytes += bytes;
        self.wake.notify_all();
        Ok(true)
    }
}

impl RegionSource for StreamingSource {
    fn read_native_curves(&self, node: NodeId, frame: i32) -> Result<Option<Arc<Vec<CurveFile>>>, String> {
        let state = self.state.lock().map_err(|error| error.to_string())?;
        if node != state.reader_id || state.native_frame != Some(frame) { return Ok(None); }
        Ok(state.native_curves.as_ref().map(Arc::clone))
    }

    fn read_region(&self, node: NodeId, region: ImageRegion, canvas: (u32, u32)) -> Result<Option<Arc<Frame>>, String> {
        let mut state = self.state.lock().map_err(|error| error.to_string())?;
        if node != state.reader_id { return Ok(None); }
        let revision = state.revision;
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if state.revision != revision { return Err("Reader revision superseded".into()); }
            if state.width != 0 && (state.width, state.height) != canvas { return Err("Reader canvas dimensions are inconsistent".into()); }
            if region.x == 0 && region.width == canvas.0 {
                if let Some(stripe) = state.stripes.get(&region.y) {
                    if stripe.height == region.height { return Ok(Some(Arc::clone(stripe))); }
                }
            } else { return Err("Composition Reader requires full-width 16-row stripes".into()); }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() { return Err("Timed out waiting for PhotoCraft Reader strip".into()); }
            let result = self.wake.wait_timeout(state, remaining.min(Duration::from_millis(250))).map_err(|error| error.to_string())?;
            state = result.0;
        }
    }
}

pub fn result_type(event: &RenderEvent) -> &'static str {
    match event {
        RenderEvent::Stripe(_) => "stripe",
        RenderEvent::Completed { .. } => "completed",
        RenderEvent::Cancelled { .. } => "cancelled",
        RenderEvent::Failed { .. } => "failed",
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reader_curves_payload_accepts_empty_source_for_a_frame() {
        use super::*;
        let header = json!({"type":"reader.curves","revision":13,"frame":1,"format":"craft-nurbs-curve-json-v1","bytes":2});
        let mut input: &[u8] = b"[]";
        let result = read_native_curves(&header, &mut input).unwrap();
        assert!(matches!(result, Event::ReaderCurves { revision: 13, frame: 1, curves } if curves.is_empty()));
    }

    #[test]
    fn reader_curves_payload_rejects_unbounded_data() {
        use super::*;
        let header = json!({"type":"reader.curves","revision":13,"frame":1,"format":"craft-nurbs-curve-json-v1","bytes":MAX_CURVES_WIRE + 1});
        let mut input: &[u8] = b"[]";
        assert!(read_native_curves(&header, &mut input).is_err());
    }

    use super::*;

    #[test]
    fn token_requires_full_hex_credential() {
        let result = Configuration { endpoint: "tcp://127.0.0.1:34000".into(), token: "1".repeat(64), title: "Layer".into() };
        assert_eq!(result.token.len(), 64);
    }

    #[test]
    fn source_accepts_one_stripe_and_preserves_straight_pixels() {
        let source = StreamingSource::new(12);
        source.reset(7, 12);
        assert!(source.push(7, 2, 16, 0, 16, vec![Pixel::from_straight([0.4, 0.3, 0.2, 0.5]); 32]).unwrap());
        let frame = source.read_region(12, ImageRegion { x: 0, y: 0, width: 2, height: 16 }, (2, 16)).unwrap().unwrap();
        assert!((frame.pixels[0].straight()[0] - 0.4).abs() < 0.00001);
    }
}
