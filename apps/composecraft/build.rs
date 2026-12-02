use std::env;
use std::fs;
use std::path::PathBuf;

fn revision_from_filename(filename: &str) -> Option<(u32, u32)> {
    let lowercase = filename.to_ascii_lowercase();
    let parts: Vec<&str> = lowercase.split(|ch: char| matches!(ch, '-' | '.' | '_')).collect();
    for pair in parts.windows(2) {
        if let (Some(major), Ok(minor)) = (pair[0].strip_prefix('r').and_then(|part| part.parse::<u32>().ok()), pair[1].parse::<u32>()) {
            return Some((major, minor));
        }
    }
    None
}

fn build_revision() -> String {
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set by Cargo"));
    let progress_dir = manifest_dir.join("../../docs/progress");
    println!("cargo:rerun-if-changed={}", progress_dir.display());
    let entries = fs::read_dir(&progress_dir).expect("ComposeCraft docs/progress is missing; cannot determine source revision");
    let mut newest: Option<(u32, u32)> = None;
    for entry in entries {
        let entry = entry.expect("Cannot read ComposeCraft revision entry");
        if !entry.file_type().expect("Cannot inspect ComposeCraft revision entry").is_file() { continue; }
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue; };
        if !name.to_ascii_lowercase().ends_with(".md") { continue; }
        if let Some(revision) = revision_from_filename(name) {
            if newest.is_none_or(|prior| revision > prior) { newest = Some(revision); }
        }
    }
    let (major, minor) = newest.expect("No R<major>-<minor> revision note in docs/progress");
    format!("CC-R{major}.{minor}")
}

fn main() {
    println!("cargo:rustc-env=COMPOSECRAFT_BUILD_REVISION={}", build_revision());
    println!("cargo:rerun-if-changed=../../assets/icons/cc-icon.ico");
    #[cfg(windows)]
    winres::WindowsResource::new().set_icon("../../assets/icons/cc-icon.ico").set("ProductName", "ComposeCraft").set("FileDescription", "ComposeCraft").compile().expect("Cannot embed ComposeCraft Windows icon");
}
