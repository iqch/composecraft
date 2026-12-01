use std::path::PathBuf;

pub fn composecraft_home() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("COMPOSECRAFT_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(value));
    }
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().skip(1).take(7).find(|root| root.join("assets").is_dir()).map(PathBuf::from)
}

fn split_asset_roots(value: &std::ffi::OsStr) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for entry in value.to_string_lossy().split(';') {
        let entry = entry.trim().trim_matches('"');
        if entry.is_empty() { continue; }
        let path = PathBuf::from(entry);
        if !roots.contains(&path) { roots.push(path); }
    }
    roots
}

fn asset_roots_for(home: Option<PathBuf>, extras: Option<&std::ffi::OsStr>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    // The app-owned <home>/assets always wins over environment additions.
    if let Some(home) = home { roots.push(home.join("assets")); }
    if let Some(value) = extras { roots.extend(split_asset_roots(value)); }
    let mut seen = std::collections::HashSet::new();
    roots.into_iter().filter(|path| {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.clone());
        let key = canonical.to_string_lossy();
        seen.insert(if cfg!(windows) { key.to_lowercase() } else { key.into_owned() })
    }).collect()
}

pub fn asset_roots() -> Vec<PathBuf> {
    let extras = std::env::var_os("COMPOSECRAFT_ASSETS");
    asset_roots_for(composecraft_home(), extras.as_deref())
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
    fn asset_paths_trim_quotes_and_preserve_order() {
        let roots = split_asset_roots(std::ffi::OsStr::new(r#" C:\first ; "D:\second" ; ; C:\first "#));
        assert_eq!(roots, vec![PathBuf::from(r"C:\first"), PathBuf::from(r"D:\second")]);
    }

    #[test]
    fn application_assets_are_primary_and_legacy_aliases_are_not_read() {
        let home = PathBuf::from("application");
        let roots = asset_roots_for(Some(home.clone()), Some(std::ffi::OsStr::new("custom;second;custom")));
        assert_eq!(roots, vec![home.join("assets"), PathBuf::from("custom"), PathBuf::from("second")]);
    }

    #[test]
    fn presets_directory_is_scoped_below_document_folder() {
        assert_eq!(user_presets_dir().file_name().unwrap(), "presets");
        assert_eq!(user_presets_dir().parent().unwrap().file_name().unwrap(), ".composecraft");
    }
}
