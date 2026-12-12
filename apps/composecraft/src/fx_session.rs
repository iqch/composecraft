use composition_core::{ContextFields, ContextNode, NodeOp, PreparedGraph, RenderSettings};
use composecraft_automation::Controller;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::SystemTime;

pub(crate) struct EffectFileSession {
    path: PathBuf,
    raster_path: Option<PathBuf>,
    raster_version: Option<(SystemTime, u64)>,
    float_raster: Option<(u32, u32, i32, Vec<[f32;4]>)>,
    native_curves: Vec<composition_core::CurveFile>,
    layer_bounds: Option<[u32; 4]>,
    host_timing: Option<(i32, f64)>,
    host_context: Option<ContextFields>,
    host_selectors: Option<ContextFields>,
    host_context_revision: u64,
    pub(crate) title: String,
    published_semantics: String,
    published_document: String,
    published_tweak_generation: Option<u64>,
}

impl EffectFileSession {
    pub(crate) fn new(path: impl Into<PathBuf>, title: String, raster_path: Option<PathBuf>) -> Self {
        Self { path: path.into(), raster_path, raster_version: None, float_raster: None, native_curves: Vec::new(), layer_bounds: None, host_timing: None, host_context: None, host_selectors: None, host_context_revision: 0, title, published_semantics: String::new(), published_document: String::new(), published_tweak_generation: None }
    }

    pub(crate) fn native_curves(&self) -> &[composition_core::CurveFile] { &self.native_curves }

    pub(crate) fn float_raster(&self) -> Option<&(u32,u32,i32,Vec<[f32;4]>)> { self.float_raster.as_ref() }

    pub(crate) fn layer_bounds(&self) -> Option<[u32; 4]> { self.layer_bounds }
    pub(crate) fn host_timing(&self) -> Option<(i32,f64)> { self.host_timing }
    pub(crate) fn raster_path(&self) -> Option<&std::path::Path> { self.raster_path.as_deref() }
    pub(crate) fn host_context_revision(&self) -> u64 { self.host_context_revision }

    /// Host values are transient: only merge resolved geometry while the host
    /// frame and the authored selectors match. Never publish these values as
    /// the editor's JSON selectors or replace the user's in-progress draft.
    pub(crate) fn preview_fields(&self, authored: &ContextFields, frame: i32) -> ContextFields {
        let mut fields = authored.clone();
        if self.host_timing.map(|(host_frame, _)| host_frame) != Some(frame) { return fields; }
        let (Some(host), Some(selectors)) = (&self.host_context, &self.host_selectors) else { return fields; };
        let mut matched = false;
        for key in ["geometry:points", "geometry:frames"] {
            if let (Some(requested), Some(original), Some(resolved)) = (authored.get(key), selectors.get(key), host.get(key)) {
                if requested == original {
                    fields.insert(key.to_owned(), resolved.clone());
                    matched = true;
                }
            }
        }
        if matched {
            if let Some(missing) = host.get("geometry:missing") { fields.insert("geometry:missing".into(), missing.clone()); }
        }
        fields
    }

    pub(crate) fn resolved_geometry_preview(&self, authored: &ContextFields, frame: i32) -> Option<ContextFields> {
        let resolved = self.preview_fields(authored, frame);
        let mut selected = ContextFields::new();
        for key in ["geometry:points", "geometry:frames", "geometry:missing"] {
            if let Some(value) = resolved.get(key).filter(|value| value.is_object()) { selected.insert(key.to_owned(), value.clone()); }
        }
        (!selected.is_empty()).then_some(selected)
    }

    pub(crate) fn context_node(&self, authored: &ContextFields, frame: i32, time: f64) -> Result<ContextNode, String> {
        ContextNode::new(frame, time, self.preview_fields(authored, frame))
    }

    fn refresh_bounds(&mut self) {
        let Some(path) = &self.raster_path else { return; };
        let bounds_path = path.with_extension("bounds.json");
        let Ok(metadata) = std::fs::metadata(&bounds_path) else { self.layer_bounds = None; return; };
        if metadata.len() > 2 * 1024 * 1024 { self.layer_bounds = None; return; }
        let Ok(bytes) = std::fs::read(bounds_path) else { return; };
        let Ok(data) = serde_json::from_slice::<Value>(&bytes) else { return; };
        let before = (self.host_timing, self.host_context.clone(), self.host_selectors.clone(), self.layer_bounds);
        self.host_timing = data.get("context").and_then(|c| Some((i32::try_from(c.get("frame")?.as_i64()?).ok()?, c.get("time")?.as_f64().filter(|v| v.is_finite())?)));
        self.host_context = data.get("context").and_then(|c| serde_json::from_value::<ContextFields>(c.clone()).ok());
        if let Some(fields) = &mut self.host_context { fields.remove("frame"); fields.remove("time"); }
        self.host_selectors = data.get("context_selectors").and_then(|c| serde_json::from_value::<ContextFields>(c.clone()).ok());
        let parsed = data.get("layer_bounds").or_else(|| data.get("bounds")).and_then(Value::as_array).filter(|bounds| bounds.len() == 4).and_then(|values| {
            let bounds: Vec<u32> = values.iter().map(|value| value.as_u64().and_then(|n| u32::try_from(n).ok())).collect::<Option<_>>()?;
            let canvas = data.get("canvas")?.as_array().filter(|size| size.len() == 2)?;
            let width = u32::try_from(canvas[0].as_u64()?).ok()?;
            let height = u32::try_from(canvas[1].as_u64()?).ok()?;
            if bounds[0] > bounds[2] || bounds[1] > bounds[3] || bounds[2] > width || bounds[3] > height { return None; }
            Some([bounds[0], bounds[1], bounds[2], bounds[3]])
        });
        self.layer_bounds = parsed;
        if before != (self.host_timing, self.host_context.clone(), self.host_selectors.clone(), self.layer_bounds) {
            self.host_context_revision = self.host_context_revision.wrapping_add(1);
        }
    }

    pub(crate) fn request_raster(&self) -> Result<(), String> {
        let path = self.raster_path.as_ref().ok_or("AniCraft raster transfer was not configured")?;
        std::fs::write(path.with_extension("request"), b"refresh").map_err(|error| format!("cannot request AniCraft source raster: {error}"))
    }

    pub(crate) fn invalidate_raster_preview(&mut self) { self.raster_version = None; }

    pub(crate) fn raster_update(&mut self) -> Result<Option<(u32, u32, Vec<u8>)>, String> {
        self.refresh_bounds();
        let Some(path) = &self.raster_path else { return Ok(None); };
        let metadata = std::fs::metadata(path).map_err(|error| format!("AniCraft source raster: {error}"))?;
        let version = (metadata.modified().map_err(|error| error.to_string())?, metadata.len());
        if self.raster_version == Some(version) { return Ok(None); }
        if metadata.len() > 256 * 1024 * 1024 { return Err("AniCraft raster exceeds maximum transfer size".into()); }
        let bytes = std::fs::read(path).map_err(|error| format!("AniCraft raster: {error}"))?;
        let rgba = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).map_err(|error| format!("AniCraft raster decode: {error}"))?.into_rgba8();
        let (width, height) = rgba.dimensions();
        let float_path = path.with_extension("rgba32f");
        let float_raster = if float_path.is_file() {
            let metadata = std::fs::metadata(&float_path).map_err(|error| error.to_string())?;
            if metadata.len() != 20 + u64::from(width)*u64::from(height)*16 { return Err("float raster does not match PNG dimensions".into()); }
            let result = composecraft_runtime::decode_float_raster(&std::fs::read(float_path).map_err(|error| error.to_string())?)?;
            if (result.0,result.1) != (width,height) { return Err("float raster does not match PNG dimensions".into()); }
            Some(result)
        } else { None };
        let curve_path = path.with_extension("curves.json");
        let native_curves = if curve_path.is_file() {
            let info = std::fs::metadata(&curve_path).map_err(|error| error.to_string())?;
            if info.len() > 64 * 1024 * 1024 { return Err("AniCraft native curves exceed 64 MiB".into()); }
            let files: Vec<composition_core::CurveFile> = serde_json::from_slice(&std::fs::read(&curve_path).map_err(|error| error.to_string())?).map_err(|error| format!("AniCraft native curves: {error}"))?;
            if files.len() > 1024 { return Err("AniCraft supplied more than 1024 native curve sources".into()); }
            for file in &files { file.validate().map_err(|error| format!("AniCraft native curve: {error}"))?; }
            files
        } else { Vec::new() };
        self.native_curves = native_curves;
        self.float_raster = float_raster;
        self.raster_version = Some(version);
        Ok(Some((width, height, rgba.into_raw())))
    }

    /// Separate sidecar so an older host never serializes temporary tweaks into
    /// the durable FX script. The generation identifies a full-state update.
    fn publish_tweak_batch(&mut self, controller: &Controller, force: bool) -> Result<(), String> {
        let batch = controller.tweak_batch();
        let generation = batch.get("generation").and_then(Value::as_u64).ok_or("tweak generation missing")?;
        if !force && self.published_tweak_generation == Some(generation) { return Ok(()); }
        let bytes = serde_json::to_vec_pretty(&batch).map_err(|error| error.to_string())?;
        if bytes.len() > 128 * 1024 { return Err("tweak batch exceeds 128 KiB transfer limit".into()); }
        // Files are tiny, and consumers discard a malformed in-flight snapshot.
        // All events are full snapshots, so missing an intermediate generation is safe.
        std::fs::write(self.path.with_extension("tweaks.json"), bytes).map_err(|error| format!("cannot publish tweak batch: {error}"))?;
        self.published_tweak_generation = Some(generation);
        Ok(())
    }

    pub(crate) fn publish(&mut self, controller: &Controller, force: bool) -> Result<bool, String> {
        self.publish_tweak_batch(controller, force)?;
        let graph = controller.graph();
        let settings = controller.settings();
        let semantics = serde_json::to_string(&(graph, settings)).map_err(|error| error.to_string())?;
        if !force && semantics == self.published_semantics { return Ok(false); }
        let writer = graph.nodes().iter().find(|node| node.name == composecraft_runtime::OUTPUT_NAME && matches!(node.op, NodeOp::Write { .. } | NodeOp::Output)).ok_or("AC_RESULT Writer is missing")?;
        let mut render = RenderSettings::for_output(writer.id, settings.width, settings.height);
        render.first_frame = settings.first_frame;
        render.last_frame = settings.last_frame;
        render.frame = settings.first_frame;
        render.frame_rate = settings.frame_rate;
        let script = PreparedGraph::new(graph.clone(), render)?;
        let ui_state = controller.ui_state().clone();
        let data: Value = json!({"version":script.version,"graph":script.graph,"render":script.render,"ui":ui_state,"settings":settings,"context_fields":graph.context_fields()});
        composecraft_runtime::validate_script(&data)?;
        let document = serde_json::to_string_pretty(&data).map_err(|error| error.to_string())?;
        if !force && document == self.published_document { self.published_semantics = semantics; return Ok(false); }
        self.atomic_write(document.as_bytes())?;
        self.published_semantics = semantics;
        self.published_document = document;
        Ok(true)
    }

    fn atomic_write(&self, bytes: &[u8]) -> Result<(), String> {
        let name = self.path.file_name().and_then(|name| name.to_str()).ok_or("invalid session filename")?;
        let temp = self.path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
        std::fs::write(&temp, bytes).map_err(|error| format!("cannot write session: {error}"))?;
        std::fs::rename(&temp, &self.path).map_err(|error| format!("cannot commit session: {error}"))?;
        Ok(())
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolved_geometry_is_preview_only_and_never_replaces_selectors() {
        let mut session = EffectFileSession::new("unused.json", "Demo".into(), None);
        session.host_timing = Some((17, 17.5));
        session.host_context = Some(serde_json::from_value(json!({
            "geometry:points": {"Hand": [35.0, 24.0]},
            "geometry:frames": {"Hand": [[1.0, 0.0, 35.0], [0.0, 1.0, 24.0], [0.0, 0.0, 1.0]]},
            "geometry:missing": {"geometry:points": ["Missing"]}
        })).unwrap());
        let authored: ContextFields = serde_json::from_value(json!({
            "geometry:points": ["Hand"], "geometry:frames": ["Hand"]
        })).unwrap();
        session.host_selectors = Some(authored.clone());
        let preview = session.preview_fields(&authored, 17);
        assert_eq!(preview["geometry:points"]["Hand"], json!([35.0, 24.0]));
        assert_eq!(authored["geometry:points"], json!(["Hand"]));
        assert_eq!(session.preview_fields(&authored, 18), authored);
        let mut changed = authored.clone();
        changed.insert("geometry:points".into(), json!(["Other"]));
        assert_eq!(session.preview_fields(&changed, 17)["geometry:points"], json!(["Other"]));
        assert_eq!(session.preview_fields(&changed, 17)["geometry:frames"]["Hand"][0][2], 35.0);
    }

    #[test]
    fn temporary_tweaks_use_a_separate_host_sidecar() {
        let filename = format!("composecraft-fx-tweaks-{}-{}.json", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let path = std::env::temp_dir().join(filename);
        let mut session = EffectFileSession::new(&path, "FX Test".into(), None);
        let mut controller = Controller::new();
        let curve = controller.graph().nodes().len();
        assert_eq!(curve, 0);
        session.publish_tweak_batch(&controller, false).unwrap();
        let sidecar = path.with_extension("tweaks.json");
        let first: Value = serde_json::from_slice(&std::fs::read(&sidecar).unwrap()).unwrap();
        assert_eq!(first["version"], 1);
        assert_eq!(first["operation"], "clear");
        assert!(!path.exists(), "a tweak publication must not write the FX script");
        let source = controller.execute("graph.add", &json!({"name":"Curve", "op":{"kind":"anim_curve","time":0.0,"splines":[{"name":"value","color":[120,120,120],"points":[[0.0,0.0],[1.0,1.0]]}]}})).unwrap()["id"].as_u64().unwrap();
        let destination = controller.execute("graph.add", &json!({"name":"Exposure","op":{"kind":"exposure","stops":0.0}})).unwrap()["id"].as_u64().unwrap();
        assert!(source < destination);
        controller.execute("graph.binding.set", &json!({"id":destination,"name":"stops","binding":"Curve.value"})).unwrap();
        controller.execute("tweak.preview", &json!({"id":destination,"name":"stops","value":2.0,"frame":7,"time":7.0})).unwrap();
        session.publish_tweak_batch(&controller, false).unwrap();
        let next: Value = serde_json::from_slice(&std::fs::read(&sidecar).unwrap()).unwrap();
        assert_eq!(next["operation"], "preview");
        assert_eq!(next["entries"][0]["value"], 2.0);
        assert_eq!(next["entries"][0]["node"], destination);
        assert!(!path.exists());
        std::fs::remove_file(sidecar).unwrap();
    }

    #[test]
    fn host_curve_sidecar_is_loaded_and_invalid_json_is_rejected() {
        let filename = format!("cc-fx-curves-{}-{}.png", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let path = std::env::temp_dir().join(filename);
        let curves = path.with_extension("curves.json");
        image::save_buffer_with_format(&path, &[255, 0, 0, 255], 1, 1, image::ColorType::Rgba8, image::ImageFormat::Png).unwrap();
        std::fs::write(&curves, "[]").unwrap();
        let mut session = EffectFileSession::new("session.json", "Test".into(), Some(path.clone()));
        assert!(session.raster_update().unwrap().is_some());
        assert!(session.native_curves().is_empty());
        std::fs::write(&curves, "not a curve file").unwrap();
        let _ = std::fs::remove_file(&path);
        image::save_buffer_with_format(&path, &[255, 0, 0, 255, 255, 0, 0, 255], 2, 1, image::ColorType::Rgba8, image::ImageFormat::Png).unwrap();
        assert!(session.raster_update().is_err());
        let _ = std::fs::remove_file(&curves);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn raster_arrives_at_start_and_can_be_requested_again() {
        let path = std::env::temp_dir().join(format!("cc-fx-raster-{}-{}.png", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        image::save_buffer_with_format(&path, &[255, 0, 0, 255, 0, 255, 0, 255], 2, 1, image::ColorType::Rgba8, image::ImageFormat::Png).unwrap();
        let mut session = EffectFileSession::new("session.json", "Test".into(), Some(path.clone()));
        let (width, height, pixels) = session.raster_update().unwrap().unwrap();
        assert_eq!((width, height), (2, 1));
        assert_eq!(pixels, vec![255, 0, 0, 255, 0, 255, 0, 255]);
        assert!(session.raster_update().unwrap().is_none());
        session.request_raster().unwrap();
        assert!(path.with_extension("request").is_file());
        let _ = std::fs::remove_file(path.with_extension("request"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn host_geometry_change_invalidates_inspector_without_changing_frame() {
        let path = std::env::temp_dir().join(format!("cc-fx-points-{}-{}.png", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let bounds = path.with_extension("bounds.json");
        image::save_buffer_with_format(&path, &[0, 0, 0, 0], 1, 1, image::ColorType::Rgba8, image::ImageFormat::Png).unwrap();
        let metadata = |x| json!({
            "canvas": [1, 1], "layer_bounds": [0, 0, 1, 1],
            "context_selectors": {"geometry:points": ["OBJ.emitter"]},
            "context": {"frame": 1, "time": 1.0, "geometry:points": {"OBJ.emitter": [x, 7.0]}}
        });
        std::fs::write(&bounds, serde_json::to_vec(&metadata(12.0)).unwrap()).unwrap();
        let mut session = EffectFileSession::new("session.json", "Test".into(), Some(path.clone()));
        assert!(session.raster_update().unwrap().is_some());
        let before = session.host_context_revision();
        assert!(before > 0);
        let authored = serde_json::from_value(json!({"geometry:points": ["OBJ.emitter"]})).unwrap();
        assert_eq!(session.preview_fields(&authored, 1)["geometry:points"]["OBJ.emitter"], json!([12.0, 7.0]));
        std::fs::write(&bounds, serde_json::to_vec(&metadata(83.0)).unwrap()).unwrap();
        assert!(session.raster_update().unwrap().is_none(), "the raster is unchanged");
        assert_ne!(session.host_context_revision(), before, "the inspector must refresh its channels");
        assert_eq!(session.preview_fields(&authored, 1)["geometry:points"]["OBJ.emitter"], json!([83.0, 7.0]));
        std::fs::remove_file(bounds).unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn remote_destination_bounds_refresh_without_reloading_raster() {
        let path = std::env::temp_dir().join(format!("cc-fx-bounds-{}.png", std::process::id()));
        image::save_buffer_with_format(&path, &[255, 255, 255, 255], 1, 1, image::ColorType::Rgba8, image::ImageFormat::Png).unwrap();
        let bounds_path = path.with_extension("bounds.json");
        std::fs::write(&bounds_path, r#"{"canvas":[1,1],"bounds":[0,0,1,1]}"#).unwrap();
        let mut session = EffectFileSession::new("session.json", "Test".into(), Some(path.clone()));
        assert!(session.raster_update().unwrap().is_some());
        assert_eq!(session.layer_bounds(), Some([0, 0, 1, 1]));
        std::fs::write(&bounds_path, r#"{"canvas":[1,1],"bounds":[0,0,0,0],"layer_bounds":[0,0,1,1],"content_bounds":[0,0,0,0]}"#).unwrap();
        assert!(session.raster_update().unwrap().is_none());
        assert_eq!(session.layer_bounds(), Some([0, 0, 1, 1]), "layer contour cannot follow content alpha");
        std::fs::write(&bounds_path, r#"{"canvas":[1,1],"bounds":[0,0,0,0]}"#).unwrap();
        assert!(session.raster_update().unwrap().is_none());
        assert_eq!(session.layer_bounds(), Some([0, 0, 0, 0]));
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(bounds_path);
    }

    #[test]
    fn layout_only_does_not_publish_until_close() {
        let mut controller = Controller::new();
        let path = std::env::temp_dir().join(format!("cc-effect-session-test-{}.json", std::process::id()));
        let initial = composecraft_runtime::template(4, 4).unwrap();
        std::fs::write(&path, serde_json::to_vec(&initial).unwrap()).unwrap();
        controller.execute("project.load", &json!({"path":path})).unwrap();
        let mut session = EffectFileSession::new(&path, "Test".into(), None);
        assert!(session.publish(&controller, false).unwrap());
        controller.execute("project.ui.set", &json!({"positions":{"1":[44.0,66.0]}})).unwrap();
        assert!(!session.publish(&controller, false).unwrap());
        assert!(session.publish(&controller, true).unwrap());
        let final_data: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(final_data["ui"]["positions"]["1"], json!([44.0,66.0]));
        let _ = std::fs::remove_file(path);
    }
}
