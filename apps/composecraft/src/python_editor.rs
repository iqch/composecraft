use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Vec2};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, io::{self, Read, Write}, path::{Path, PathBuf}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

const AUTOSAVE: Duration = Duration::from_secs(25);
const MAX_SCRIPT: usize = 4 * 1024 * 1024;
const MAX_PROFILE: usize = 128 * 1024 * 1024;
const MAX_TABS: usize = 128;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Script { id: u64, name: Option<String>, source: String }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Drafts { version: u32, active: u64, next_id: u64, split: f32, tabs: Vec<Script> }

impl Default for Drafts {
    fn default() -> Self { Self { version: 1, active: 1, next_id: 2, split: 0.5, tabs: vec![Script { id: 1, name: None, source: String::new() }] } }
}

impl Drafts {
    fn valid(&self) -> bool {
        let mut ids = HashSet::new();
        self.version == 1 && !self.tabs.is_empty() && self.tabs.len() <= MAX_TABS && self.next_id > 1
            && self.split.is_finite() && (0.0..=1.0).contains(&self.split)
            && self.tabs.iter().all(|tab| tab.id > 0 && tab.id < self.next_id && tab.source.len() <= MAX_SCRIPT && ids.insert(tab.id))
            && ids.contains(&self.active)
    }
    fn index(&self) -> usize { self.tabs.iter().position(|tab| tab.id == self.active).unwrap_or(0) }
    fn add(&mut self, source: String, name: Option<String>) -> bool {
        if self.tabs.len() >= MAX_TABS || self.next_id == u64::MAX || source.len() > MAX_SCRIPT { return false; }
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Script { id, name, source });
        self.active = id;
        true
    }
    fn close(&mut self, id: u64) {
        if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
            if self.tabs.len() == 1 && !self.add(String::new(), None) { return; }
            self.tabs.remove(index);
            if self.active == id { self.active = self.tabs[index.min(self.tabs.len() - 1)].id; }
        }
    }
}

fn profile_path() -> Option<PathBuf> {
    if cfg!(test) { return None; }
    let key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(key).filter(|p| !p.is_empty()).map(|p| PathBuf::from(p).join(".composecraft").join("python-console.json"))
}

fn read_limited(path: &Path) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    fs::File::open(path)?.take((MAX_PROFILE + 1) as u64).read_to_end(&mut data)?;
    if data.len() > MAX_PROFILE { return Err(io::Error::new(io::ErrorKind::InvalidData, "Console profile exceeds size limit")); }
    Ok(data)
}

fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".{}.{}.tmp", std::process::id(), stamp));
    let temporary = PathBuf::from(name);
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
    let outcome = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    let outcome = outcome.and_then(|()| fs::rename(&temporary, path));
    if outcome.is_err() { let _ = fs::remove_file(&temporary); }
    outcome
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action { Run, Copy, Cut, Paste, SelectAll }

pub(super) struct PythonEditor {
    drafts: Drafts,
    profile: Option<PathBuf>,
    expected: Option<Vec<u8>>,
    dirty: bool,
    last_save: Instant,
    warning: Option<String>,
    blocked: bool,
    pending_close: Option<u64>,
    renaming: Option<u64>,
    rename_buffer: String,
}

impl PythonEditor {
    pub fn new() -> Self {
        let profile = profile_path();
        let mut editor = Self { drafts: Drafts::default(), profile, expected: None, dirty: false, last_save: Instant::now(), warning: None, blocked: false, pending_close: None, renaming: None, rename_buffer: String::new() };
        if let Some(path) = &editor.profile {
            match read_limited(path) {
                Ok(bytes) => {
                    match serde_json::from_slice::<Drafts>(&bytes) {
                        Ok(drafts) if drafts.valid() => { editor.drafts = drafts; editor.expected = Some(bytes); }
                        _ => { editor.blocked = true; editor.warning = Some(format!("Invalid console profile preserved: {}", path.display())); }
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {},
                Err(error) => { editor.blocked = true; editor.warning = Some(format!("Console profile: {error}")); }
            }
        }
        editor
    }

    pub fn save(&mut self, force: bool) -> bool {
        if !self.dirty { return true; }
        if !force && self.last_save.elapsed() < AUTOSAVE { return true; }
        self.last_save = Instant::now();
        let result = self.write_profile();
        match result {
            Ok(()) => { self.dirty = false; self.warning = None; true }
            Err(error) => { self.warning = Some(error); false }
        }
    }

    fn write_profile(&mut self) -> Result<(), String> {
        if self.blocked { return Err(self.warning.clone().unwrap_or_else(|| "Console profile unavailable".into())); }
        if !self.drafts.valid() { return Err("Invalid Python console workspace; drafts were not overwritten".into()); }
        let path = self.profile.as_ref().ok_or("Cannot locate user profile for Python console")?;
        let current = match read_limited(path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.to_string()),
        };
        if current != self.expected { return Err(format!("Console profile changed externally; original preserved: {}", path.display())); }
        let data = serde_json::to_vec(&self.drafts).map_err(|error| error.to_string())?;
        if data.len() > MAX_PROFILE { return Err("Console profile too large; original preserved".into()); }
        if let Some(parent) = path.parent() { fs::create_dir_all(parent).map_err(|error| error.to_string())?; }
        atomic_write(path, &data).map_err(|error| error.to_string())?;
        self.expected = Some(data);
        Ok(())
    }

    fn mark_dirty(&mut self) { self.dirty = true; }
    fn edit_id(ui: &egui::Ui, id: u64) -> egui::Id { ui.make_persistent_id(("composecraft-python-script", id)) }

    fn selection(ui: &egui::Ui, id: egui::Id, source: &str) -> (usize, usize) {
        let count = source.chars().count();
        egui::TextEdit::load_state(ui.ctx(), id).and_then(|state| state.cursor.char_range())
            .map(|range| (range.primary.index.0.min(count).min(range.secondary.index.0.min(count)), range.primary.index.0.min(count).max(range.secondary.index.0.min(count))))
            .unwrap_or((count, count))
    }
    fn byte_index(source: &str, index: usize) -> usize { source.char_indices().nth(index).map_or(source.len(), |(byte, _)| byte) }
    fn text<'a>(source: &'a str, selection: (usize, usize)) -> &'a str {
        if selection.0 == selection.1 { source } else { &source[Self::byte_index(source, selection.0)..Self::byte_index(source, selection.1)] }
    }
    fn cursor(ui: &egui::Ui, id: egui::Id, at: usize, end: Option<usize>) {
        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
            let range = egui::text::CCursorRange::two(egui::text::CCursor::new(at), egui::text::CCursor::new(end.unwrap_or(at)));
            state.cursor.set_char_range(Some(range));
            state.store(ui.ctx(), id);
        }
        ui.memory_mut(|memory| memory.request_focus(id));
    }

    fn highlight(source: &str, wrap: f32) -> egui::text::LayoutJob {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = wrap;
        let bytes = source.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            let start = at;
            let ch = source[at..].chars().next().unwrap_or(' ');
            at += ch.len_utf8();
            let color = if ch == '#' {
                at = source[at..].find('\n').map_or(bytes.len(), |offset| at + offset);
                Color32::from_rgb(133, 158, 132)
            } else if ch == '\'' || ch == '"' {
                let quote = ch as u8;
                let triple = bytes.get(at..at + 2).is_some_and(|part| part == [quote, quote]);
                if triple { at += 2; }
                while at < bytes.len() {
                    if bytes[at] == b'\\' { at += 1; if at < bytes.len() { at += source[at..].chars().next().map_or(0, char::len_utf8); } }
                    else if bytes[at] == quote && (!triple || bytes.get(at..at + 3).is_some_and(|part| part == [quote, quote, quote])) { at += if triple { 3 } else { 1 }; break; }
                    else if !triple && bytes[at] == b'\n' { break; }
                    else { at += source[at..].chars().next().map_or(0, char::len_utf8); }
                }
                Color32::from_rgb(172, 216, 149)
            } else if ch == '_' || ch.is_alphabetic() {
                while at < bytes.len() {
                    let next = source[at..].chars().next().unwrap_or(' ');
                    if next != '_' && !next.is_alphanumeric() { break; }
                    at += next.len_utf8();
                }
                if matches!(&source[start..at], "def" | "class" | "return" | "if" | "else" | "elif" | "for" | "in" | "while" | "try" | "except" | "finally" | "with" | "as" | "import" | "from" | "pass" | "break" | "continue" | "yield" | "lambda" | "async" | "await" | "match" | "case" | "True" | "False" | "None" | "not" | "and" | "or" | "is") { Color32::from_rgb(199, 151, 249) }
                else if matches!(&source[start..at], "print" | "len" | "range" | "str" | "int" | "dict" | "list" | "float" | "bool" | "self" | "super") { Color32::from_rgb(112, 191, 241) }
                else { Color32::from_rgb(222, 225, 230) }
            } else if ch.is_ascii_digit() {
                while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || matches!(bytes[at], b'_' | b'.')) { at += 1; }
                Color32::from_rgb(246, 183, 107)
            } else { Color32::from_rgb(222, 225, 230) };
            job.append(&source[start..at], 0.0, egui::TextFormat { font_id: FontId::monospace(13.0), color, ..Default::default() });
        }
        job
    }

    fn run_editor(&mut self, ui: &mut egui::Ui, action: Option<Action>) -> Option<String> {
        let index = self.drafts.index();
        let tab = &mut self.drafts.tabs[index];
        let id = Self::edit_id(ui, tab.id);
        let selection = Self::selection(ui, id, &tab.source);
        let keyboard_run = ui.memory(|memory| memory.has_focus(id)) && ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        let run = action == Some(Action::Run) || keyboard_run;
        let code = if run { Some(Self::text(&tab.source, selection).to_owned()) } else { None };
        let mut changed_by_action = false;
        match action {
            Some(Action::Copy) => { ui.ctx().copy_text(Self::text(&tab.source, selection).to_owned()); ui.memory_mut(|memory| memory.request_focus(id)); }
            Some(Action::Cut) if selection.0 != selection.1 => {
                ui.ctx().copy_text(Self::text(&tab.source, selection).to_owned());
                let start = Self::byte_index(&tab.source, selection.0);
                let end = Self::byte_index(&tab.source, selection.1);
                tab.source.replace_range(start..end, "");
                Self::cursor(ui, id, selection.0, None);
                changed_by_action = true;
            }
            Some(Action::Paste) => {
                if let Some(text) = arboard::Clipboard::new().ok().and_then(|mut clipboard| clipboard.get_text().ok()) {
                    let start = Self::byte_index(&tab.source, selection.0);
                    let end = Self::byte_index(&tab.source, selection.1);
                    let normal = text.replace("\r\n", "\n").replace('\r', "\n");
                    if tab.source.len() - (end - start) + normal.len() <= MAX_SCRIPT {
                        tab.source.replace_range(start..end, &normal);
                        Self::cursor(ui, id, selection.0 + normal.chars().count(), None);
                        changed_by_action = true;
                    }
                }
            }
            Some(Action::SelectAll) => Self::cursor(ui, id, 0, Some(tab.source.chars().count())),
            _ => {},
        }
        let area = ui.available_rect_before_wrap();
        let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, wrap: f32| ui.fonts_mut(|fonts| fonts.layout_job(Self::highlight(buffer.as_str(), wrap)));
        let response = egui::ScrollArea::vertical().id_salt(("cc-script-editor", tab.id)).auto_shrink([false, false]).max_height(area.height().max(1.0)).show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut tab.source).id(id).code_editor().font(egui::TextStyle::Monospace)
                .desired_width(ui.available_width().max(80.0)).desired_rows(1).min_size(Vec2::new(ui.available_width().max(80.0), (area.height() - 12.0).max(45.0)))
                .layouter(&mut layouter).hint_text("Python script"))
        }).inner;
        let too_large = tab.source.len() > MAX_SCRIPT;
        if response.changed() || changed_by_action { self.mark_dirty(); }
        if too_large { self.warning = Some("Script exceeds 4 MiB; edits must be shortened before running".into()); }
        code
    }

    fn load_script(&mut self) {
        let picked = rfd::FileDialog::new().add_filter("Python script", &["py"]).pick_file();
        if let Some(path) = picked {
            let outcome = fs::read(&path).map_err(|error| error.to_string()).and_then(|bytes| {
                if bytes.len() > MAX_SCRIPT { return Err("Python script exceeds 4 MiB".into()); }
                String::from_utf8(bytes).map_err(|error| error.to_string())
            });
            match outcome {
                Ok(source) => {
                    if self.drafts.add(source, path.file_name().map(|name| name.to_string_lossy().into_owned())) { self.mark_dirty(); self.save(true); }
                    else { self.warning = Some("Too many scripts or script too large".into()); }
                }
                Err(error) => self.warning = Some(format!("Load script: {error}")),
            }
        }
    }
    fn save_script(&mut self) {
        let tab = &self.drafts.tabs[self.drafts.index()];
        let name = tab.name.as_deref().unwrap_or("script.py");
        if let Some(path) = rfd::FileDialog::new().add_filter("Python script", &["py"]).set_file_name(name).save_file() {
            let path = if path.extension().is_none() { path.with_extension("py") } else { path };
            if let Err(error) = fs::write(&path, tab.source.as_bytes()) { self.warning = Some(format!("Save script: {error}")); }
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut action = None;
        let mut selected = None;
        let mut close = None;
        let mut rename = None;
        let mut add = false;
        let mut load = false;
        let mut save = false;
        ui.horizontal(|ui| {
            ui.menu_button("Menu", |ui| {
                if ui.button("Load script...").clicked() { load = true; ui.close(); }
                if ui.button("Save script as...").clicked() { save = true; ui.close(); }
                ui.separator();
                for (label, kind) in [("Copy", Action::Copy), ("Cut", Action::Cut), ("Paste", Action::Paste), ("Select all", Action::SelectAll)] {
                    if ui.button(label).clicked() { action = Some(kind); ui.close(); }
                }
            });
            if ui.button("Run").on_hover_text("Run selection or entire script (Ctrl+Enter)").clicked() { action = Some(Action::Run); }
            if ui.small_button("+").on_hover_text("New script tab").clicked() { add = true; }
            egui::ScrollArea::horizontal().id_salt("cc-script-tabs").auto_shrink([false, true]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for tab in &self.drafts.tabs {
                        ui.push_id(tab.id, |ui| {
                            let name = tab.name.clone().unwrap_or_else(|| format!("Script {}", tab.id));
                            let response = ui.selectable_label(tab.id == self.drafts.active, name);
                            if response.clicked() { selected = Some(tab.id); }
                            if response.double_clicked() { rename = Some((tab.id, tab.name.clone().unwrap_or_default())); }
                            if ui.small_button("×").on_hover_text("Close script").clicked() { close = Some(tab.id); }
                        });
                    }
                });
            });
        });
        if load { self.load_script(); }
        if save { self.save_script(); }
        if add && self.drafts.add(String::new(), None) { self.mark_dirty(); self.save(true); }
        if let Some((id, name)) = rename { self.renaming = Some(id); self.rename_buffer = name; }
        if let Some(id) = selected {
            if self.drafts.active != id {
                let previous = Self::edit_id(ui, self.drafts.active);
                ui.memory_mut(|memory| memory.surrender_focus(previous));
                self.drafts.active = id;
                self.mark_dirty();
            }
        }
        if let Some(id) = close { if self.drafts.tabs.iter().any(|tab| tab.id == id && !tab.source.is_empty()) { self.pending_close = Some(id); } else { self.drafts.close(id); self.mark_dirty(); } }
        if let Some(id) = self.pending_close {
            ui.horizontal(|ui| {
                ui.label("Discard this console script?");
                if ui.button("Discard").clicked() { self.drafts.close(id); self.mark_dirty(); self.pending_close = None; }
                if ui.button("Cancel").clicked() { self.pending_close = None; }
            });
        }
        if let Some(id) = self.renaming {
            let mut confirmed = false;
            let mut cancelled = false;
            ui.horizontal(|ui| {
                ui.label("Script name:");
                let response = ui.add(egui::TextEdit::singleline(&mut self.rename_buffer).desired_width(200.0));
                confirmed = ui.button("OK").clicked() || (response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)));
                cancelled = ui.button("Cancel").clicked();
            });
            if confirmed {
                if let Some(tab) = self.drafts.tabs.iter_mut().find(|tab| tab.id == id) { tab.name = Some(self.rename_buffer.trim().to_owned()).filter(|name| !name.is_empty()); self.mark_dirty(); }
                self.renaming = None;
            } else if cancelled { self.renaming = None; }
        }
        action
    }

    pub fn show(&mut self, ui: &mut egui::Ui, transcript: &mut String) -> Option<String> {
        let area = ui.available_rect_before_wrap();
        if area.width() < 100.0 || area.height() < 70.0 { ui.weak("Expand the Python Console to edit scripts"); return None; }
        let gap = 8.0;
        let usable = (area.width() - gap).max(1.0);
        let min_side = (usable * 0.3).min(165.0);
        let left_size = (usable * self.drafts.split).clamp(min_side, usable - min_side);
        let separator = Rect::from_min_size(Pos2::new(area.left() + left_size, area.top()), Vec2::new(gap, area.height()));
        let handle = ui.interact(separator, ui.make_persistent_id("python-editor-divider"), Sense::drag());
        if handle.dragged() {
            if let Some(pointer) = handle.interact_pointer_pos() {
                self.drafts.split = ((pointer.x - area.left()) / usable).clamp(min_side / usable, 1.0 - min_side / usable);
                self.mark_dirty();
            }
        }
        let handle_color = if handle.hovered() || handle.dragged() { Color32::from_rgb(89, 160, 209) } else { Color32::from_gray(65) };
        ui.painter().rect_filled(separator.shrink2(Vec2::new(2.0, 0.0)), 1.0, handle_color);
        handle.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let left = Rect::from_min_max(area.min, Pos2::new(separator.left(), area.bottom()));
        let right = Rect::from_min_max(Pos2::new(separator.right(), area.top()), area.max);
        let mut code = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
            ui.set_clip_rect(left.intersect(ui.clip_rect()));
            let action = self.toolbar(ui);
            if let Some(warning) = &self.warning { ui.colored_label(ui.visuals().error_fg_color, warning); }
            code = self.run_editor(ui, action);
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
            ui.set_clip_rect(right.intersect(ui.clip_rect()));
            let active_editor = Self::edit_id(ui, self.drafts.active);
            if ui.memory(|memory| memory.has_focus(active_editor)) && ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::L)) { transcript.clear(); }
            ui.horizontal(|ui| {
                if ui.small_button("Copy output").clicked() { ui.ctx().copy_text(super::console_ansi::plain_text(transcript)); }
                if ui.small_button("Clear output").clicked() { transcript.clear(); }
                ui.weak("Ctrl+Enter · Run");
            });
            ui.separator();
            let height = ui.available_height().max(15.0);
            egui::ScrollArea::both().id_salt("cc-python-output").auto_shrink([false, false]).stick_to_bottom(true).max_height(height).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                for line in super::console_ansi::layout_lines(transcript) { ui.add(egui::Label::new(line).selectable(true)); }
            });
        });
        ui.allocate_rect(area, Sense::hover());
        if self.dirty { ui.ctx().request_repaint_after(AUTOSAVE.saturating_sub(self.last_save.elapsed())); }
        if code.is_some() && !self.save(true) { return None; }
        code
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drafts_have_stable_ids_and_survive_json_roundtrip() {
        let mut drafts = Drafts::default();
        assert!(drafts.add("print('🐍')".to_string(), Some("script.py".to_string())));
        let old = drafts.active;
        drafts.close(old);
        assert!(drafts.add("print(2)".to_string(), None));
        assert_ne!(drafts.active, old);
        let bytes = serde_json::to_vec(&drafts).unwrap();
        assert_eq!(serde_json::from_slice::<Drafts>(&bytes).unwrap(), drafts);
        assert!(drafts.valid());
    }
    #[test]
    fn invalid_profile_does_not_replace_existing_file() {
        let path = std::env::temp_dir().join(format!("cc-console-{}-{}.json", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::write(&path, "invalid").unwrap();
        let mut editor = PythonEditor::new();
        editor.profile = Some(path.clone());
        editor.expected = None;
        editor.blocked = true;
        editor.dirty = true;
        assert!(!editor.save(true));
        assert_eq!(fs::read_to_string(&path).unwrap(), "invalid");
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn selection_uses_unicode_character_indices() {
        let source = "🐍print(2)";
        assert_eq!(&source[PythonEditor::byte_index(source, 1)..], "print(2)");
    }
}
