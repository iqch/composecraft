//! Portable application preferences. No user-profile or working-directory fallback.
use serde_json::{json, Map, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

static WRITE_LOCK: Mutex<()> = Mutex::new(());
static TEMP_ID: AtomicU64 = AtomicU64::new(0);

fn path_for_home(home: Option<std::ffi::OsString>) -> Result<PathBuf, String> {
    let home = home.filter(|value| !value.is_empty()).ok_or("COMPOSECRAFT_HOME is not set; application settings are unavailable")?;
    let root = PathBuf::from(home);
    if !root.is_absolute() { return Err("COMPOSECRAFT_HOME must be an absolute path".into()); }
    if !root.is_dir() { return Err(format!("COMPOSECRAFT_HOME is not an accessible directory: {}", root.display())); }
    Ok(root.join("settings.json"))
}

pub fn path() -> Result<PathBuf, String> {
    path_for_home(std::env::var_os("COMPOSECRAFT_HOME"))
}

fn defaults() -> Map<String, Value> {
    json!({"render_threads": 0, "recent_projects": [], "viewer_channels": "RGB", "viewer_background_rgb": [0.0, 0.0, 0.0]}).as_object().expect("settings defaults object").clone()
}

fn read_at(path: &Path) -> Result<Map<String, Value>, String> {
    let mut result = defaults();
    match fs::read(path) {
        Ok(bytes) => {
            let parsed: Value = serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            let object = parsed.as_object().ok_or_else(|| format!("{} must contain a JSON object", path.display()))?;
            result.extend(object.clone());
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", path.display())),
    }
    Ok(result)
}

pub fn read() -> Result<Map<String, Value>, String> { read_at(&path()?) }

fn write_at(path: &Path, values: &Map<String, Value>) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(values).map_err(|e| e.to_string())?;
    let temp = path.with_file_name(format!(".settings-{}-{}.tmp", std::process::id(), TEMP_ID.fetch_add(1, Ordering::Relaxed)));
    // Create the temporary file in the same directory; replacement is atomic on the supported local filesystems.
    let mut file = OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e| format!("{}: {e}", temp.display()))?;
    let result = (|| -> std::io::Result<()> { file.write_all(&bytes)?; file.write_all(b"\n")?; file.sync_all()?; drop(file); fs::rename(&temp, path) })();
    if let Err(e) = result { let _ = fs::remove_file(&temp); return Err(format!("{}: {e}", path.display())); }
    Ok(())
}

fn update_at(path: &Path, fields: Map<String, Value>, create_only: bool) -> Result<Map<String, Value>, String> {
    let _guard = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut values = read_at(path)?; // Never destroy an unreadable or malformed existing file.
    if create_only && path.is_file() { return Ok(values); }
    values.extend(fields);
    write_at(path, &values)?;
    Ok(values)
}

pub fn initialize() -> Result<Map<String, Value>, String> { update_at(&path()?, Map::new(), true) }

pub fn set(key: &str, value: Value) -> Result<(), String> {
    let mut fields = Map::new();
    fields.insert(key.to_owned(), value);
    update_at(&path()?, fields, false).map(|_| ())
}

pub fn thread_preference(values: &Map<String, Value>) -> usize {
    values.get("render_threads").and_then(Value::as_u64).filter(|n| *n <= 32).unwrap_or(0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_settings_roundtrip_and_unknown_keys() {
        let root = std::env::temp_dir().join(format!("cc-settings-{}-{}", std::process::id(), TEMP_ID.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(&root).unwrap();
        assert!(path_for_home(None).is_err());
        assert!(path_for_home(Some("relative".into())).is_err());
        assert!(path_for_home(Some(root.join("missing").into_os_string())).is_err());
        let path = path_for_home(Some(root.clone().into_os_string())).unwrap();
        assert_eq!(path, root.join("settings.json"));
        let values = update_at(&path, Map::new(), true).unwrap();
        assert_eq!(thread_preference(&values), 0);
        let fields = json!({"render_threads": 8, "future": {"value": true}}).as_object().unwrap().clone();
        update_at(&path, fields, false).unwrap();
        let fields = json!({"recent_projects": ["test.json"]}).as_object().unwrap().clone();
        let values = update_at(&path, fields, false).unwrap();
        assert_eq!(thread_preference(&values), 8);
        assert_eq!(values.get("future"), Some(&json!({"value": true})));
        fs::write(&path, b"invalid JSON").unwrap();
        assert!(update_at(&path, Map::new(), false).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"invalid JSON".to_vec());
        fs::remove_dir_all(root).unwrap();
    }
}
