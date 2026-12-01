use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

// Pass the image bytes directly to egui. In particular, `file://C:/...` is not
// a reliable local path representation across Windows image-loader versions.
// Each image is read once per session, not once per rendered frame.

// SVG icon artwork uses CSS currentColor. The SVG loader does not inherit
// egui's foreground color, so replace that token before the bytes are decoded.
// A case-insensitive match also handles hand-authored SVGs using other casing.
fn svg_current_color_white(source: &[u8]) -> Vec<u8> {
    const TOKEN: &[u8] = b"currentColor";
    const WHITE: &[u8] = b"#ffffff";
    let mut result = Vec::with_capacity(source.len());
    let mut offset = 0;
    while offset < source.len() {
        if source.len() - offset >= TOKEN.len() && source[offset..offset + TOKEN.len()].eq_ignore_ascii_case(TOKEN) {
            result.extend_from_slice(WHITE);
            offset += TOKEN.len();
        } else {
            result.push(source[offset]);
            offset += 1;
        }
    }
    result
}
#[derive(Clone, Default)]
pub struct IconAssets {
    directories: Vec<PathBuf>,
    byte_cache: Arc<Mutex<HashMap<PathBuf, Option<Arc<[u8]>>>>>,
}

impl IconAssets {
    pub fn from_environment() -> Self {
        let mut directories = Vec::new();
        for root in composecraft_automation::assets::asset_roots() {
            let path = if root.file_name().is_some_and(|name| name.eq_ignore_ascii_case("icons")) { root } else { root.join("icons") };
            if !directories.contains(&path) { directories.push(path); }
        }
        Self::from_directories(directories)
    }

    pub fn directories(&self) -> &[PathBuf] {
        &self.directories
    }

    pub fn find(&self, name: &str) -> Option<PathBuf> {
        let name = name.trim();
        if name.is_empty() || name.starts_with('.') || !name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_') {
            return None;
        }
        for directory in &self.directories {
            for extension in ["svg", "png"] {
                let candidate = directory.join(format!("{name}.{extension}"));
                if candidate.is_file() { return Some(candidate); }
            }
        }
        None
    }

    fn image_bytes(&self, file: &Path) -> Option<Arc<[u8]>> {
        let mut cache = self.byte_cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(cached) = cache.get(file) {
            return cached.clone();
        }
        let loaded = match std::fs::read(file) {
            Ok(bytes) if !bytes.is_empty() => {
                let is_svg = file.extension().and_then(|value| value.to_str()).is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
                let bytes = if is_svg { svg_current_color_white(&bytes) } else { bytes };
                Some(Arc::<[u8]>::from(bytes))
            }
            Ok(_) => {
                eprintln!("ComposeCraft icon file is empty: {}", file.display());
                None
            }
            Err(error) => {
                eprintln!("ComposeCraft icon read failed ({}): {error}", file.display());
                None
            }
        };
        cache.insert(file.to_path_buf(), loaded.clone());
        loaded
    }

    pub(crate) fn image(&self, name: &str, size: f32) -> Option<egui::Image<'static>> {
        let file = self.find(name)?;
        let bytes = self.image_bytes(&file)?;
        // Preserve .svg/.png in the URI: the egui image decoder uses the suffix
        // to choose the correct decoder, even when the content is supplied as bytes.
        let uri = format!("bytes://composecraft-icons/{}", file.to_string_lossy().replace('\\', "/"));
        Some(egui::Image::from_bytes(uri, bytes).fit_to_exact_size(egui::Vec2::splat(size)))
    }

    pub fn show(&self, ui: &mut egui::Ui, name: &str, size: f32) -> Option<egui::Response> {
        self.image(name, size).map(|image| ui.add(image))
    }

    pub fn button(&self, ui: &mut egui::Ui, name: &str, size: f32) -> egui::Response {
        if let Some(image) = self.image(name, size) {
            ui.add(egui::Button::image(image).min_size(egui::Vec2::splat(size + 6.0)))
        } else {
            ui.small_button(name)
        }
    }

    pub fn from_directories(directories: Vec<PathBuf>) -> Self {
        Self { directories, byte_cache: Arc::default() }
    }

    pub fn is_under(&self, path: &Path) -> bool {
        self.directories.iter().any(|directory| path.starts_with(directory))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_has_priority_in_one_directory_and_home_precedes_extra_roots() {
        let root = std::env::temp_dir().join(format!("composecraft-icon-test-{}-{}", std::process::id(), 43));
        let home = root.join("home");
        let extra = root.join("extra");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&extra).unwrap();
        std::fs::write(home.join("pin.png"), b"png").unwrap();
        std::fs::write(home.join("pin.svg"), b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
        std::fs::write(extra.join("pin.svg"), b"<svg/>").unwrap();
        std::fs::write(extra.join("eye.png"), b"png").unwrap();
        let icons = IconAssets::from_directories(vec![home.clone(), extra.clone()]);
        assert_eq!(icons.find("pin"), Some(home.join("pin.svg")));
        assert_eq!(icons.find("eye"), Some(extra.join("eye.png")));
        assert_eq!(icons.find("../pin"), None);
        assert_eq!(icons.find("pin.svg"), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn svg_current_color_is_forced_white_without_touching_png() {
        let root = std::env::temp_dir().join(format!("composecraft-icon-white-test-{}-{}", std::process::id(), 46));
        std::fs::create_dir_all(&root).unwrap();
        let svg = root.join("pin.svg");
        let png = root.join("bitmap.png");
        std::fs::write(&svg, br##"<svg xmlns="http://www.w3.org/2000/svg"><path fill="currentColor" stroke="CURRENTCOLOR"/><path fill="none"/></svg>"##).unwrap();
        std::fs::write(&png, b"png-currentColor-untouched").unwrap();
        let icons = IconAssets::from_directories(vec![root.clone()]);
        let processed = icons.image_bytes(&svg).unwrap();
        let processed = std::str::from_utf8(&processed).unwrap();
        assert!(processed.contains("fill=\"#ffffff\" stroke=\"#ffffff\""));
        assert!(processed.contains("fill=\"none\""));
        assert!(!processed.contains("currentColor"));
        assert_eq!(icons.image_bytes(&png).as_deref(), Some(b"png-currentColor-untouched".as_slice()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn icon_bytes_are_loaded_and_cached_without_file_uris() {
        let root = std::env::temp_dir().join(format!("composecraft-icon-bytes-test-{}-{}", std::process::id(), 44));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("pin.svg");
        let original = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
        std::fs::write(&file, original).unwrap();
        let icons = IconAssets::from_directories(vec![root.clone()]);
        assert_eq!(icons.image_bytes(&file).as_deref(), Some(original.as_slice()));
        assert!(icons.image("pin", 14.0).is_some());
        std::fs::remove_file(&file).unwrap();
        assert_eq!(icons.image_bytes(&file).as_deref(), Some(original.as_slice()));
        std::fs::remove_dir_all(root).unwrap();
    }
}
