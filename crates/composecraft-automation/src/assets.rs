use std::path::PathBuf;

pub fn composecraft_home() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("COMPOSECRAFT_HOME").filter(|value| !value.is_empty()).or_else(|| std::env::var_os("CC_HOME").filter(|value| !value.is_empty())) {
        return Some(PathBuf::from(value));
    }
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().skip(1).take(7).find(|root| root.join("assets").is_dir()).map(PathBuf::from)
}

pub fn asset_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(home) = composecraft_home() { roots.push(home.join("assets")); }
    for name in ["COMPOSECRAFT_ASSETS", "CC_ASSETS"] {
        if let Some(value) = std::env::var_os(name) {
            for directory in value.to_string_lossy().split(';').map(str::trim).filter(|value| !value.is_empty()) {
                let path = PathBuf::from(directory);
                if !roots.contains(&path) { roots.push(path); }
            }
        }
    }
    roots
}

pub fn user_presets_dir() -> PathBuf {
    let documents = std::env::var_os("COMPOSECRAFT_DOCUMENTS").map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DOCUMENTS_DIR").map(PathBuf::from))
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Documents")))
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Documents")))
        .unwrap_or_else(|| PathBuf::from("."));
    documents.join(".composecraft").join("presets")
}

pub fn preset_roots() -> Vec<PathBuf> {
    let mut paths = vec![user_presets_dir()];
    for root in asset_roots() {
        let folder = if root.file_name().is_some_and(|name| name.eq_ignore_ascii_case("presets")) { root } else { root.join("presets") };
        if !paths.contains(&folder) { paths.push(folder); }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_directory_is_scoped_below_document_folder() {
        assert_eq!(user_presets_dir().file_name().unwrap(), "presets");
        assert_eq!(user_presets_dir().parent().unwrap().file_name().unwrap(), ".composecraft");
    }
}
