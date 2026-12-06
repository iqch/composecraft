use std::env;
use std::fs;
use std::path::PathBuf;

fn build_revision() -> String {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set by Cargo")).join("../..");
    let revision_file = root.join("REVISION");
    println!("cargo:rerun-if-changed={}", revision_file.display());
    let revision = fs::read_to_string(&revision_file).expect("ComposeCraft REVISION is missing");
    let revision = revision.trim();
    assert!(revision.starts_with("CC-R") && revision[4..].chars().all(|c| c.is_ascii_digit()), "Expected CC-R<integer> in REVISION");
    revision.to_owned()
}

fn core_commit() -> String {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set by Cargo")).join("../..");
    let lock = root.join("Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock.display());
    let Ok(contents) = fs::read_to_string(lock) else { return "unknown".into(); };
    contents.split("[[package]]").find_map(|package| {
        if !package.lines().any(|line| line.trim() == "name = \"composition-core\"") { return None; }
        package.lines().find_map(|line| {
            let line = line.trim();
            (line.starts_with("source = \"git+") && line.contains('#')).then(|| line.rsplit_once('#').map(|(_, hash)| hash.trim_end_matches('"').to_owned())).flatten()
        })
    }).unwrap_or_else(|| "local".into())
}

fn main() {
    println!("cargo:rustc-env=COMPOSECRAFT_BUILD_REVISION={}", build_revision());
    println!("cargo:rustc-env=COMPOSECRAFT_CORE_COMMIT={}", core_commit());
    println!("cargo:rerun-if-changed=../../assets/icons/cc-icon.ico");
    #[cfg(windows)]
    winres::WindowsResource::new().set_icon("../../assets/icons/cc-icon.ico").set("ProductName", "ComposeCraft").set("FileDescription", "ComposeCraft").compile().expect("Cannot embed ComposeCraft Windows icon");
}
