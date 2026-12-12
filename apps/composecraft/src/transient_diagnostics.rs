//! Editor-only diagnostic taps. These are deliberately absent from Graph, GuiDocument,
//! project serialization, render scheduling, remote IPC, and AniCraft FX publication.
use composition_core::{Graph, NodeId, Pixel, PreparedGraph, RenderSettings};
use composition_engine::PacketExecutor;
use composition_node_api::{Channel, ExternalSource, Packet, Raster, RasterFormat, Region, RenderRequest, RASTER_CHANNEL};
use composition_io_files::FileSource;
use composecraft_automation::ProjectSettings;
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(crate) struct DiagnosticTap {
    pub id: u64,
    pub scope: Vec<NodeId>,
    pub position: [f32; 2],
    pub source: Option<(NodeId, usize)>,
    pub last_report: Option<String>,
    pub generation: u64,
    /// Last frame/revision requested by this independent, Viewer-like diagnostic sink.
    pub last_probe_key: Option<(i32, u64)>,
}

impl DiagnosticTap {
    pub fn new(id: u64, scope: Vec<NodeId>, position: [f32; 2]) -> Self {
        Self { id, scope, position, source: None, last_report: None, generation: 0, last_probe_key: None }
    }

    pub fn needs_probe(&self, frame: i32, revision: u64) -> bool {
        self.source.is_some() && self.last_probe_key != Some((frame, revision))
    }

    pub fn connect(&mut self, graph: &Graph, node: NodeId, output: usize) -> bool {
        if !graph.node(node).is_some_and(|source| source.outputs.get(output).is_some()) { return false; }
        self.source = Some((node, output));
        self.last_report = None;
        self.last_probe_key = None;
        self.generation = self.generation.wrapping_add(1);
        true
    }
}

pub(crate) fn inspect_channels(graph: Graph, settings: ProjectSettings, input: (NodeId, usize), frame: i32, external: Arc<dyn ExternalSource>) -> Result<Vec<(String, String)>, String> {
    let mut render = RenderSettings::for_output(input.0, settings.width.max(1), settings.height.max(1));
    render.frame = frame;
    render.first_frame = settings.first_frame.min(frame);
    render.last_frame = settings.last_frame.max(frame);
    render.frame_rate = settings.frame_rate;
    let prepared = Arc::new(PreparedGraph::new(graph, render)?);
    let executor = PacketExecutor::new(prepared, external)?;
    let packet = executor.request_data_frame(input.0, input.1, frame)?;
    Ok(packet.channels().iter().map(|(name, channel)| {
        let ty = match channel {
            Channel::Raster(_) => "Raster", Channel::RasterInfo(_) => "RasterInfo",
            Channel::Curve(_) => "Curve", Channel::Curves(_) => "Curves", Channel::NativeCurves(_) => "NativeCurves",
            Channel::Spline(_) => "Spline", Channel::Ramp(_) => "Ramp", Channel::Static(_) => "Static",
            Channel::Int2(_) => "Int2", Channel::Point(_) => "Point", Channel::PointRgba { .. } => "Point/RGBA",
            Channel::Matrix(_) => "Matrix", Channel::Particles(_) => "Particles", Channel::Animated(_) => "Animated",
            Channel::Binary(_) => "Binary", Channel::Dirty(_) => "Dirty",
        };
        (name.clone(), ty.to_owned())
    }).collect())
}

pub(crate) fn describe_packet(packet: &Packet) -> Vec<String> {
    // Summaries must precede verbose metadata and never truncate the counts or names.
    let mut lines = Vec::new();
    for (name, channel) in packet.channels() {
        match channel {
            Channel::Particles(system) => lines.push(format!("PARTICLES '{}' count={} (channel '{}')", system.name, system.particles.len(), name)),
            Channel::Curve(curve) => lines.push(format!("CURVE '{}' control_points={} closed={}", curve.name, curve.vertices.len(), curve.closed)),
            Channel::Curves(curves) => {
                lines.push(format!("CURVES count={} channel='{}'", curves.len(), name));
                for curve in curves.iter() { lines.push(format!("  '{}' control_points={} closed={}", curve.name, curve.vertices.len(), curve.closed)); }
            },
            Channel::NativeCurves(curves) => {
                lines.push(format!("NATIVE CURVES count={} channel='{}'", curves.len(), name));
                for curve in curves.iter() {
                    let json = serde_json::to_value(curve).ok();
                    let count = json.as_ref().map_or(0, native_point_count);
                    lines.push(format!("  '{}' control_points={}", composition_core::native_curve_name(curve), count));
                }
            },
            Channel::Raster(raster) => lines.push(format!("RASTER '{}' ROI={}x{} at ({},{})", name, raster.region.width, raster.region.height, raster.region.x, raster.region.y)),
            _ => {},
        }
    }
    for (name, channel) in packet.channels() {
        let text = match channel {
            Channel::Raster(raster) => format!("raster '{}' sampled ROI=({}, {}, {}x{}), pixels={} (data omitted)", name, raster.region.x, raster.region.y, raster.region.width, raster.region.height, raster.pixels.len()),
            Channel::Particles(system) => {
                let mut summary = format!("particle system '{}' transform={:?}; first particles:", system.name, system.transform);
                for particle in system.particles.iter().take(3) {
                    summary.push_str(&format!("\n  #{} '{}' pos={:?} vel={:?} accel={:?} mass={} size={} age={} born={} lifetime={} color={:?}", particle.id, particle.name, particle.position, particle.velocity, particle.acceleration, particle.mass, particle.size, particle.age, particle.born, particle.lifetime, particle.color));
                }
                if system.particles.len() > 3 { summary.push_str(&format!("\n  ... {} more (total count above)", system.particles.len() - 3)); }
                summary
            },
            Channel::RasterInfo(info) => format!("raster info '{}' size={:?}, components={:?}, sample={:?}, alpha={:?}, color_space={:?}, crop={:?}", name, info.format.dimensions, info.format.components, info.format.sample_format, info.format.alpha_mode, info.format.color_space, info.crop_bounds),
            Channel::Curve(_) | Channel::Curves(_) | Channel::NativeCurves(_) => continue,
            Channel::Ramp(ramp) => format!("ramp '{}' mode={:?} stops={}", name, ramp.mode, ramp.gradient.vertices.len()),
            Channel::Static(value) => format!("static '{}' {}", name, describe_value(value)),
            Channel::Point(point) => format!("point '{}' x={} y={}", name, point[0], point[1]),
            Channel::PointRgba { position, rgba } => format!("point '{}' x={} y={} rgba={:?}", name, position[0], position[1], rgba),
            Channel::Matrix(matrix) => format!("matrix '{}' {:?}", name, matrix),
            Channel::Int2(point) => format!("point/int2 '{}' x={} y={}", name, point[0], point[1]),
            Channel::Animated(animation) => format!("animation '{}' keys={} first={:?} last={:?}", name, animation.samples.len(), animation.samples.first().map(|v| v.0), animation.samples.last().map(|v| v.0)),
            Channel::Binary(bytes) => format!("binary '{}' bytes={} (contents omitted)", name, bytes.len()),
            Channel::Dirty(names) => format!("dirty [{}]", names.join(", ")),
            other => { let value = format!("{other:?}"); format!("channel '{}' {}", name, if value.len() <= 600 { value } else { format!("{}… [truncated]", value.chars().take(280).collect::<String>()) }) },
        };
        let mut text = text;
        if let Some(created) = packet.channel_origin(name) {
            text.push_str(&format!(" | created node={} frame={} time={:.6}s timestamp={}ns", created.creator_node, created.frame, created.composition_time_seconds, created.created_unix_ns));
        }
        if let Some(modified) = packet.channel_last_modified(name) {
            text.push_str(&format!(" | modified node={} frame={} time={:.6}s timestamp={}ns", modified.node, modified.frame, modified.composition_time_seconds, modified.timestamp_unix_ns));
        }
        lines.push(text);
    }
    if lines.is_empty() { lines.push("Packet contains no named channels".to_string()); }
    lines
}

pub(crate) fn describe_value(value: &Value) -> String {
    match value {
        Value::Object(entries) => {
            let keys = entries.iter().map(|(name, data)| format!("{}={}", name, describe_brief(data))).collect::<Vec<_>>();
            format!("object({} entries): {}", entries.len(), keys.join("; "))
        }
        Value::Array(items) => format!("array({}): {}", items.len(), if items.len() <= 9 { value.to_string() } else { format!("{} …", Value::Array(items[..9].to_vec())) }),
        _ => value.to_string(),
    }
}

fn describe_brief(value: &Value) -> String {
    match value {
        Value::Array(items) if items.len() > 9 => format!("array({})", items.len()),
        Value::Object(entries) if entries.len() > 12 => format!("object({})", entries.len()),
        _ => {
            let text = value.to_string();
            if text.len() > 240 { format!("{}…", text.chars().take(140).collect::<String>()) } else { text }
        }
    }
}

pub(crate) fn describe_native_curves(curves: &[Value]) -> Vec<String> {
    let mut lines = vec![format!("host native curve catalog (not necessarily carried by the selected output): {}", curves.len())];
    for (index, value) in curves.iter().enumerate() {
        let name = value.get("name").or_else(|| value.get("object_name")).or_else(|| value.get("id")).map(|value| match value { Value::String(s) => s.clone(), _ => value.to_string() }).unwrap_or_else(|| format!("#{}", index + 1));
        let points = native_point_count(value);
        lines.push(format!("  '{}' control_points={} closed={}", name, if points == 0 { "unspecified".into() } else { points.to_string() }, value.get("closed").map_or("unspecified".into(), Value::to_string)));
    }
    lines
}

fn native_point_count(value: &Value) -> usize {
    match value {
        Value::Object(entries) => entries.iter().map(|(name, item)| {
            if ["control_points", "controlPoints", "points", "vertices", "controls"].contains(&name.as_str()) {
                item.as_array().map_or(0, Vec::len)
            } else { native_point_count(item) }
        }).sum(),
        Value::Array(items) => items.iter().map(native_point_count).sum(),
        _ => 0,
    }
}

/// A host-supplied embedded FX source, with file readers still resolved normally.
/// All pixel access is limited to the diagnostic ROI (one pixel).
pub(crate) struct HostFileSource {
    files: FileSource,
    reader: NodeId,
    raster: Option<(u32, u32, Vec<[f32; 4]>)>,
}

impl HostFileSource {
    pub fn new(graph: Arc<Graph>, reader: NodeId, raster: Option<(u32, u32, Vec<[f32; 4]>)>) -> Self {
        Self { files: FileSource::new(graph), reader, raster }
    }
}

impl ExternalSource for HostFileSource {
    fn describe_raster(&self, node: NodeId) -> Result<Option<RasterFormat>, String> {
        if node == self.reader { return Ok(self.raster.as_ref().map(|(width, height, _)| RasterFormat::rgba32f(Some([*width, *height])))); }
        self.files.describe_raster(node)
    }

    fn read(&self, node: NodeId, request: RenderRequest) -> Result<Option<Packet>, String> {
        if node != self.reader { return self.files.read(node, request); }
        let Some((width, height, pixels)) = self.raster.as_ref() else { return Ok(None); };
        request.region.validate((*width, *height))?;
        let Region { x, y, width: region_width, height: region_height } = request.region;
        let mut sampled = Vec::with_capacity(region_width as usize * region_height as usize);
        for row in y..y + region_height {
            for col in x..x + region_width {
                let index = row as usize * *width as usize + col as usize;
                let pixel = pixels.get(index).ok_or("embedded FX raster has incomplete pixel data")?;
                sampled.push(Pixel::from_straight(*pixel));
            }
        }
        let mut packet = Packet::new();
        packet.insert(RASTER_CHANNEL, Channel::Raster(Raster::new(request.region, sampled)?))?;
        Ok(Some(packet))
    }

    fn for_graph(&self, graph: Arc<Graph>) -> Option<Arc<dyn ExternalSource>> {
        Some(Arc::new(FileSource::new(graph)))
    }
}

pub(crate) fn file_source(graph: Arc<Graph>) -> Arc<dyn ExternalSource> {
    Arc::new(FileSource::new(graph))
}

/// Samples at most 1x1 pixels. This diagnostic path never renders a full frame,
/// writes an output, or registers a node with any graph/controller.
pub(crate) fn probe(graph: Graph, settings: ProjectSettings, input: (NodeId, usize), frame: i32, external: Arc<dyn ExternalSource>, native_curves: Vec<Value>) -> Result<String, String> {
    let (node, output) = input;
    let producer = graph.node(node).ok_or_else(|| format!("source node {node} no longer exists"))?;
    let port = producer.outputs.get(output).ok_or_else(|| format!("node {node} has no output {output}"))?;
    let mut lines = vec![format!("Diagnostics input: '{}' (#{}), output {} '{}' ({:?}), frame={}", producer.name, node, output, port.name, port.kind, frame)];
    let mut render = RenderSettings::for_output(node, settings.width.max(1), settings.height.max(1));
    render.frame = frame;
    render.first_frame = settings.first_frame.min(frame);
    render.last_frame = settings.last_frame.max(frame);
    render.frame_rate = settings.frame_rate;
    let prepared = Arc::new(PreparedGraph::new(graph.clone(), render)?);
    let executor = PacketExecutor::new(prepared, external)?;
    // Request this source as its own active sink, even when no normal Viewer
    // is connected to the branch. Counts and curve names precede declarations.
    match executor.request_data_frame(node, output, frame) {
        Ok(packet) => lines.extend(describe_packet(&packet)),
        Err(error) => lines.push(format!("packet read unavailable: {error}")),
    }
    match executor.output_descriptions(node) {
        Ok(outputs) if output < outputs.len() => {
            for channel in &outputs[output].channels { lines.push(format!("declared channel '{}' type={:?}", channel.name, channel.contract)); }
        }
        Err(error) => lines.push(format!("output description unavailable: {error}")),
        _ => {},
    }
    for (name, value) in graph.context_fields() {
        if name.starts_with("geometry:") { lines.push(format!("context selector '{}' {}", name, describe_value(value))); }
    }
    if let Some(context) = graph.context_override() {
        for (name, value) in context.parameters() {
            if name.starts_with("geometry:") { lines.push(format!("resolved context '{}' {}", name, describe_value(&value))); }
        }
    }
    if !native_curves.is_empty() { lines.extend(describe_native_curves(&native_curves)); }
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use composition_core::{NodeOp, OutputPort, OutputKind};

    #[test]
    fn host_point_channels_reach_data_filter_inspection() {
        use composition_core::{ContextNode, Graph, NodeOp};
        let mut graph = Graph::new();
        let input = graph.add(NodeOp::ExternalSource { excluded: Vec::new() }, composecraft_runtime::INPUT_NAME).unwrap();
        graph.set_context_override(ContextNode::from_json(1, 1.0, &serde_json::json!({
            "geometry:points": {"OBJ.emitter": [23.0, 51.0]}
        })).unwrap());
        let source: Arc<dyn ExternalSource> = Arc::new(HostFileSource::new(
            Arc::new(graph.clone()), input, Some((4, 4, vec![[0.0; 4]; 16]))
        ));
        let channels = inspect_channels(graph, ProjectSettings { width: 4, height: 4, ..Default::default() }, (input, 0), 1, source).unwrap();
        assert!(channels.iter().any(|(name, kind)| name == "points.OBJ.emitter" && kind == "Point"));
    }

    #[test]
    fn tap_is_not_part_of_graph_serialization() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::ImageInput, "Source").unwrap();
        let original = serde_json::to_string(&graph).unwrap();
        let mut tap = DiagnosticTap::new(7, Vec::new(), [40.0, 20.0]);
        assert!(tap.connect(&graph, source, 0));
        assert_eq!(serde_json::to_string(&graph).unwrap(), original);
        assert!(!original.contains("Diagnostic"));
    }

    #[test]
    fn any_port_can_be_connected_but_invalid_ones_cannot() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::ImageInput, "Source").unwrap();
        graph.set_outputs(source, vec![OutputPort { name: "raster".into(), kind: OutputKind::Image }, OutputPort { name: "matrix".into(), kind: OutputKind::Geometry }]).unwrap();
        let mut tap = DiagnosticTap::new(1, Vec::new(), [0.0, 0.0]);
        assert!(tap.connect(&graph, source, 1));
        assert_eq!(tap.source, Some((source, 1)));
        assert!(!tap.connect(&graph, source, 2));
        assert_eq!(tap.source, Some((source, 1)));
    }

    #[test]
    fn diagnostics_sink_updates_on_frame_or_revision_even_without_viewer() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::Background { rgba: [1.0; 4], width: 64, height: 48 }, "Only source").unwrap();
        let mut tap = DiagnosticTap::new(2, Vec::new(), [0.0, 0.0]);
        assert!(!tap.needs_probe(1, 5));
        assert!(tap.connect(&graph, source, 0));
        assert!(tap.needs_probe(1, 5));
        tap.last_probe_key = Some((1, 5));
        assert!(!tap.needs_probe(1, 5));
        assert!(tap.needs_probe(2, 5));
        assert!(tap.needs_probe(1, 6));
        assert!(graph.nodes().iter().all(|node| !matches!(node.op, NodeOp::Viewer)));
    }

    #[test]
    fn native_curve_summary_reports_name_and_point_count() {
        let data = vec![serde_json::json!({"name":"Arm","closed":true,"vertices":[[0,0],[1,0],[1,1],[0,1]]})];
        let lines = describe_native_curves(&data).join("\n");
        assert!(lines.contains("Arm"));
        assert!(lines.contains("control_points=4"));
    }

    #[test]
    fn packet_summary_names_channels_without_dumping_pixel_buffers() {
        let mut packet = Packet::new();
        packet.insert("point.root", Channel::Static(serde_json::json!([2, 3]))).unwrap();
        let lines = describe_packet(&packet);
        assert!(lines.join("\n").contains("point.root"));
    }
    #[test]
    fn particle_and_curve_counts_precede_verbose_data() {
        use composition_node_api::{Particle, ParticleSystem, PARTICLES_CHANNEL};
        let mut packet = Packet::new();
        let mut system = ParticleSystem::empty("ps");
        system.particles.push(Particle { mass: 1.0, id: 7, name: "p".into(), position: [1.0, 2.0], velocity: [0.0; 2], acceleration: [0.0; 2], size: 1.0, age: 0.0, born: 1.0, lifetime: 10.0, color: [1.0; 4] });
        packet.set_particles(Arc::new(system)).unwrap();
        let summary = describe_packet(&packet);
        assert!(summary[0].contains("PARTICLES 'ps' count=1"), "{}", summary.join("\n"));
        assert!(summary.iter().any(|line| line.contains("first particles:")));
        assert!(packet.channel(PARTICLES_CHANNEL).is_some());
    }

}
