use crate::icon_assets::IconAssets;
use crate::python::PythonHost;
use eframe::egui;
use serde_json::Value;

const BUILTIN: [&str; 6] = ["File", "Edit", "Render", "Cache", "Window", "Help"];

fn path_of(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|part| part.as_str().map(str::to_owned)).collect()
}

fn icon_label(label: &str, icon: &str) -> String {
    if !icon.is_empty() && !icon.is_ascii() && icon.chars().count() <= 4 {
        format!("{icon}  {label}")
    } else {
        label.to_owned()
    }
}

fn menu_icon<'a>(icons: &'a IconAssets, icon: &str, monochrome: bool, tint: &Value) -> Option<egui::Image<'static>> {
    let mut image = icons.image(icon, 16.0)?;
    if monochrome {
        let parts = tint.as_array();
        let rgba = parts.and_then(|values| {
            if values.len() != 4 { return None; }
            Some(values.iter().map(|entry| u8::try_from(entry.as_u64()?).ok()).collect::<Option<Vec<_>>>()?)
        }).unwrap_or_else(|| vec![220, 220, 220, 255]);
        image = image.tint(egui::Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]));
    }
    Some(image)
}

fn menu_options<'a>(snapshot: &'a Value, path: &[String]) -> &'a Value {
    snapshot["menus"].as_array().and_then(|menus| menus.iter().find(|menu| path_of(&menu["path"]) == path)).unwrap_or(&Value::Null)
}

pub(crate) fn render_contents(ui: &mut egui::Ui, path: &[String], snapshot: &Value, host: &PythonHost, log: &mut String, icons: &IconAssets) {
    let mut shown = Vec::<String>::new();
    if let Some(paths) = snapshot["paths"].as_array() {
        for entry in paths {
            let pieces = path_of(entry);
            if pieces.len() == path.len() + 1 && pieces.starts_with(path) && !shown.contains(&pieces[path.len()]) {
                shown.push(pieces[path.len()].clone());
            }
        }
    }
    for label in shown {
        let mut child = path.to_vec();
        child.push(label.clone());
        let opts = menu_options(snapshot, &child);
        let shown_label = icon_label(&label, opts["icon"].as_str().unwrap_or(""));
        if let Some(image) = menu_icon(icons, opts["icon"].as_str().unwrap_or(""), opts["monochrome"].as_bool().unwrap_or(false), &opts["icon_color"]) {
            ui.menu_image_text_button(image, label.clone(), |ui| render_contents(ui, &child, snapshot, host, log, icons));
        } else {
            ui.menu_button(shown_label, |ui| render_contents(ui, &child, snapshot, host, log, icons));
        }
    }
    if let Some(entries) = snapshot["items"].as_array() {
        for entry in entries.iter().filter(|entry| path_of(&entry["path"]) == path) {
            let opts = &entry["options"];
            if opts["separator"].as_bool().unwrap_or(false) { ui.separator(); continue; }
            let Some(label) = entry["label"].as_str() else { continue; };
            let icon = opts["icon"].as_str().unwrap_or("");
            let mut text = egui::RichText::new(icon_label(label, icon));
            if opts["bold"].as_bool().unwrap_or(false) { text = text.strong(); }
            if opts["italic"].as_bool().unwrap_or(false) { text = text.italics(); }
            if let Some(rgb) = opts["color"].as_array().filter(|color| color.len() == 3) {
                if let Some(color) = rgb.iter().map(|v| u8::try_from(v.as_u64()?).ok()).collect::<Option<Vec<_>>>() {
                    text = text.color(egui::Color32::from_rgb(color[0], color[1], color[2]));
                }
            }
            let enabled = opts["enabled"].as_bool().unwrap_or(true);
            let button = if let Some(image) = menu_icon(icons, icon, opts["monochrome"].as_bool().unwrap_or(false), &opts["icon_color"]) {
                egui::Button::image_and_text(image, text)
            } else {
                egui::Button::new(text)
            };
            if ui.add_enabled(enabled, button).clicked() {
                if let Some(id) = entry["id"].as_u64() {
                    match host.run_menu_id(id) {
                        Ok(output) => log.push_str(&output),
                        Err(error) => log.push_str(&format!("Python menu: {error}\n")),
                    }
                }
                ui.close();
            }
        }
    }
}

pub(crate) fn render_roots(ui: &mut egui::Ui, before: &str, snapshot: &Value, host: Option<&PythonHost>, log: &mut String, icons: &IconAssets) {
    let Some(host) = host else { return; };
    let Some(roots) = snapshot["roots"].as_array() else { return; };
    for entry in roots {
        let Some(root) = entry["name"].as_str() else { continue; };
        if BUILTIN.contains(&root) { continue; }
        let anchor = entry["before"].as_str().unwrap_or("Help");
        let anchor = if BUILTIN.contains(&anchor) { anchor } else { "Help" };
        if anchor != before { continue; }
        let path = vec![root.to_owned()];
        let opts = menu_options(snapshot, &path);
        if let Some(image) = menu_icon(icons, opts["icon"].as_str().unwrap_or(""), opts["monochrome"].as_bool().unwrap_or(false), &opts["icon_color"]) {
            ui.menu_image_text_button(image, root, |ui| render_contents(ui, &path, snapshot, host, log, icons));
        } else {
            ui.menu_button(icon_label(root, opts["icon"].as_str().unwrap_or("")), |ui| render_contents(ui, &path, snapshot, host, log, icons));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_and_labels_preserve_menu_hierarchy() {
        let path = serde_json::json!(["Tools", "Custom"]);
        assert_eq!(path_of(&path), vec!["Tools", "Custom"]);
        assert_eq!(icon_label("Tools", "🔧"), "🔧  Tools");
        assert_eq!(icon_label("Tools", "pin"), "Tools");
    }
}
