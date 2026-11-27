use composition_core::{Node, NodeOp};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use crate::assets;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NamedPreset {
    pub name: String,
    pub parameters: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PresetFile {
    version: u32,
    node_type: String,
    presets: Vec<NamedPreset>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CatalogEntry {
    pub name: String,
    pub display_name: String,
    pub path: PathBuf,
    pub source: String,
}

#[derive(Default, Serialize)]
pub struct Catalog {
    pub presets: Vec<CatalogEntry>,
    pub warnings: Vec<String>,
}

pub fn node_type(operation: &NodeOp) -> String {
    if let NodeOp::Ofx { plugin_identifier, .. } = operation { return format!("ofx:{plugin_identifier}"); }
    serde_json::to_value(operation).ok().and_then(|value| value.get("kind").and_then(Value::as_str).map(str::to_owned)).unwrap_or_default()
}

pub fn filename(kind: &str) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in kind.bytes() { hash ^= u64::from(byte); hash = hash.wrapping_mul(0x100000001b3); }
    let stem: String = kind.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).take(72).collect();
    format!("{stem}-{hash:016x}.json")
}

fn read_file(path: &Path, kind: &str) -> Result<PresetFile, String> {
    let metadata = std::fs::metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if metadata.len() > 2_097_152 { return Err(format!("{}: preset file is larger than 2 MiB", path.display())); }
    let data = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let file: PresetFile = serde_json::from_slice(&data).map_err(|error| format!("{}: {error}", path.display()))?;
    if file.version != 1 || file.node_type != kind || file.presets.len() > 512 { return Err(format!("{}: unsupported version, node type or preset count", path.display())); }
    let mut names = HashSet::new();
    for entry in &file.presets {
        if entry.name.trim().is_empty() || entry.name.trim() != entry.name || entry.name.chars().any(char::is_control) || entry.name.len() > 128 || entry.parameters.len() > 512 || !names.insert(entry.name.to_lowercase()) {
            return Err(format!("{}: duplicate or invalid preset names or parameter counts", path.display()));
        }
    }
    Ok(file)
}

pub fn scan(kind: &str) -> Catalog {
    let mut catalog = Catalog::default();
    let mut seen = HashSet::new();
    for (index, root) in assets::preset_roots().into_iter().enumerate() {
        let file = root.join(filename(kind));
        if !file.is_file() { continue; }
        match read_file(&file, kind) {
            Ok(content) => {
                for preset in content.presets {
                    let display_name = unique_name(&preset.name, &seen);
                    seen.insert(display_name.to_lowercase());
                    catalog.presets.push(CatalogEntry { name: preset.name, display_name, path: file.clone(), source: if index == 0 { "User".into() } else if index == 1 { "Application".into() } else { "Assets".into() } });
                }
            }
            Err(error) => catalog.warnings.push(error),
        }
    }
    catalog
}

pub fn unique_name(candidate: &str, names: &HashSet<String>) -> String {
    let desired = candidate.trim();
    if !names.contains(&desired.to_lowercase()) { return desired.to_owned(); }
    for index in 2..100_000 {
        let name = format!("{desired} ({index})");
        if !names.contains(&name.to_lowercase()) { return name; }
    }
    format!("{desired} (100000)")
}

fn all_names(kind: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    for root in assets::preset_roots() {
        let file = root.join(filename(kind));
        if let Ok(data) = read_file(&file, kind) {
            for item in data.presets { names.insert(item.name.to_lowercase()); }
        }
    }
    names
}

pub fn suggest(node: &Node, desired: &str) -> Result<String, String> {
    let trimmed = desired.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) || trimmed.len() > 96 { return Err("preset name must contain 1..96 non-control characters".into()); }
    Ok(unique_name(trimmed, &all_names(&node_type(&node.op))))
}

pub fn save(node: &Node, desired: &str, selected: &[String], frame: i32) -> Result<String, String> {
    if selected.is_empty() { return Err("select at least one parameter".into()); }
    let kind = node_type(&node.op);
    let values = node.parameter_values_at(frame);
    let mut parameters = BTreeMap::new();
    for parameter in selected {
        let value = values.get(parameter).ok_or_else(|| format!("unknown parameter {parameter}"))?;
        parameters.insert(parameter.clone(), value.clone());
    }
    let path = assets::user_presets_dir().join(filename(&kind));
    std::fs::create_dir_all(path.parent().ok_or("invalid user preset directory")?).map_err(|error| error.to_string())?;
    let mut data = if path.is_file() { read_file(&path, &kind)? } else { PresetFile { version: 1, node_type: kind.clone(), presets: Vec::new() } };
    if data.presets.len() >= 512 { return Err("maximum 512 presets per node type".into()); }
    let name = suggest(node, desired)?;
    data.presets.push(NamedPreset { name: name.clone(), parameters });
    let encoded = serde_json::to_vec_pretty(&data).map_err(|error| error.to_string())?;
    if encoded.len() > 2_097_152 { return Err("preset file exceeds 2 MiB".into()); }
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temporary, encoded).map_err(|error| error.to_string())?;
    if std::fs::rename(&temporary, &path).is_err() {
        let result = std::fs::copy(&temporary, &path).map_err(|error| error.to_string());
        let _ = std::fs::remove_file(&temporary);
        result?;
    }
    Ok(name)
}

pub fn load(node: &Node, source: &str, name: &str) -> Result<BTreeMap<String, Value>, String> {
    let kind = node_type(&node.op);
    let catalog = scan(&kind);
    let entry = catalog.presets.iter().find(|preset| preset.path.to_string_lossy() == source && preset.name == name).ok_or("preset not found in configured assets")?;
    let file = read_file(&entry.path, &kind)?;
    file.presets.into_iter().find(|preset| preset.name == name).map(|preset| preset.parameters).ok_or("preset not found in file".into())
}

pub fn list_for(node: &Node) -> Value {
    json!(scan(&node_type(&node.op)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use composition_core::NodeOp;

    #[test]
    fn filenames_are_stable_and_node_specific() {
        assert_eq!(filename("ofx:vendor/Effect"), filename("ofx:vendor/Effect"));
        assert_ne!(filename("ofx:vendor/Effect"), filename("ofx:vendor:Effect"));
        assert!(!filename("ofx:vendor/Effect").contains('/'));
    }

    #[test]
    fn user_names_are_case_insensitive_and_suffixed() {
        let names = HashSet::from(["warm".into(), "warm (2)".into()]);
        assert_eq!(unique_name("Warm", &names), "Warm (3)");
    }

    #[test]
    fn node_type_distinguishes_ofx_plugins() {
        let left = NodeOp::Ofx { plugin_identifier: "vendor.a".into(), plugin_path: "x".into(), inputs: 0, input_names: Vec::new(), parameter_layout: Vec::new(), parameters: BTreeMap::new(), controls_description: String::new() };
        let mut right = left.clone();
        if let NodeOp::Ofx { plugin_identifier, .. } = &mut right { *plugin_identifier = "vendor.b".into(); }
        assert_ne!(node_type(&left), node_type(&right));
    }
}
