use eframe::egui;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone)]
struct BrowserEffect {
    identifier: String,
    binary: String,
    leaf: String,
    groups: Vec<String>,
}

enum MenuItem<'a> {
    Group(&'a str, &'a BrowserBranch),
    Effect(usize),
}

#[derive(Default)]
struct BrowserBranch {
    children: BTreeMap<String, BrowserBranch>,
    effects: Vec<usize>,
}

impl BrowserBranch {
    fn insert(&mut self, groups: &[String], index: usize) {
        let mut branch = self;
        for group in groups { branch = branch.children.entry(group.clone()).or_default(); }
        branch.effects.push(index);
    }

    fn matching_count(&self, matching: &[bool]) -> usize {
        self.effects.iter().filter(|&&index| matching[index]).count() + self.children.values().map(|child| child.matching_count(matching)).sum::<usize>()
    }
}

pub(crate) fn panel_height(height: f32) -> f32 {
    if height.is_finite() { height.clamp(140.0, 580.0) } else { 260.0 }
}

pub(crate) fn wrap_long_runs(text: &str) -> String {
    const MAX_RUN: usize = 22;
    let mut result = String::with_capacity(text.len());
    let mut run_length = 0;
    for ch in text.chars() {
        if ch.is_whitespace() {
            run_length = 0;
            result.push(ch);
        } else {
            if run_length >= MAX_RUN {
                result.push('\u{200A}');
                run_length = 0;
            }
            result.push(ch);
            run_length += 1;
            if matches!(ch, '/' | '\\' | ':' | '.') {
                result.push('\u{200A}');
                run_length = 0;
            }
        }
    }
    result
}


pub(crate) enum BrowserAction {
    Add { identifier: String, binary: String },
    Inspect { identifier: String, binary: String },
}

#[derive(Default)]
pub(crate) struct OfxBrowser {
    query: String,
    effects: Vec<BrowserEffect>,
    tree: BrowserBranch,
    matches: Vec<usize>,
    current: Option<usize>,
    expanded: HashSet<String>,
    scroll_to: Option<usize>,
}

struct DrawState<'a> {
    effects: &'a [BrowserEffect],
    matching: &'a [bool],
    selected: Option<usize>,
    expanded: &'a mut HashSet<String>,
    scroll_to: &'a mut Option<usize>,
    action: &'a mut Option<BrowserAction>,
    clicked: &'a mut Option<usize>,
}

impl OfxBrowser {
    pub(crate) fn set_scan(&mut self, scan: &Value) {
        let mut effects: Vec<BrowserEffect> = scan.get("effects").and_then(Value::as_array).into_iter().flatten().filter_map(|effect| {
            let identifier = effect.get("identifier")?.as_str()?.trim();
            if identifier.is_empty() { return None; }
            let binary = effect.get("binary").and_then(Value::as_str).unwrap_or("").to_owned();
            let components: Vec<&str> = identifier.split('.').filter(|component| !component.is_empty()).collect();
            let leaf = components.last().copied().unwrap_or(identifier).to_owned();
            let groups = components[..components.len().saturating_sub(1)].iter().map(|component| (*component).to_owned()).collect();
            Some(BrowserEffect { identifier: identifier.to_owned(), binary, leaf, groups })
        }).collect();
        effects.sort_by(|a, b| a.identifier.to_lowercase().cmp(&b.identifier.to_lowercase()).then_with(|| a.binary.cmp(&b.binary)));
        let mut tree = BrowserBranch::default();
        for (index, effect) in effects.iter().enumerate() { tree.insert(&effect.groups, index); }
        self.expanded.clear();
        self.expanded.extend(tree.children.keys().cloned());
        self.effects = effects;
        self.tree = tree;
        self.refresh_matches();
    }

    fn refresh_matches(&mut self) {
        let query = self.query.trim();
        let pattern = if query.is_empty() { String::new() } else if query.contains('*') || query.contains('?') { query.to_lowercase() } else { format!("*{}*", query.to_lowercase()) };
        self.matches = self.effects.iter().enumerate().filter_map(|(index, effect)| {
            if pattern.is_empty() || wildcard_match(&pattern, &effect.identifier.to_lowercase()) || wildcard_match(&pattern, &effect.leaf.to_lowercase()) { Some(index) } else { None }
        }).collect();
        self.current = if query.is_empty() || self.matches.is_empty() { None } else { Some(0) };
        self.scroll_to = None;
        self.reveal_current();
    }

    fn selected_effect(&self) -> Option<usize> {
        self.current.and_then(|position| self.matches.get(position).copied())
    }

    fn reveal_current(&mut self) {
        let Some(index) = self.selected_effect() else { return; };
        let mut path = String::new();
        for group in &self.effects[index].groups {
            if !path.is_empty() { path.push('.'); }
            path.push_str(group);
            self.expanded.insert(path.clone());
        }
        self.scroll_to = Some(index);
    }

    fn navigate(&mut self, forward: bool) {
        if self.matches.is_empty() { return; }
        self.current = Some(match self.current {
            Some(position) if forward => (position + 1) % self.matches.len(),
            Some(0) => self.matches.len() - 1,
            Some(position) => position - 1,
            None if forward => 0,
            None => self.matches.len() - 1,
        });
        self.reveal_current();
    }

    fn select(&mut self, index: usize) {
        if let Some(position) = self.matches.iter().position(|&candidate| candidate == index) {
            self.current = Some(position);
            self.reveal_current();
        }
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui) -> Option<BrowserAction> {
        ui.horizontal(|ui| {
            ui.label("Find");
            let gap = ui.spacing().item_spacing.x;
            let width = (ui.available_width() - 56.0 - 3.0 * gap).max(48.0);
            let response = ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Name, *.Blur*, eu.gmic.*").desired_width(width));
            if response.changed() { self.refresh_matches(); }
            let enter = response.has_focus() && ui.ctx().input(|input| input.key_pressed(egui::Key::Enter));
            let shift = ui.ctx().input(|input| input.modifiers.shift);
            if ui.add_enabled(!self.matches.is_empty(), egui::Button::new("◀").min_size(egui::vec2(28.0, 22.0))).on_hover_text("Previous match (Shift+Enter)").clicked() || enter && shift { self.navigate(false); }
            if ui.add_enabled(!self.matches.is_empty(), egui::Button::new("▶").min_size(egui::vec2(28.0, 22.0))).on_hover_text("Next match (Enter)").clicked() || enter && !shift { self.navigate(true); }
        });
        let selection = self.current.map(|position| format!(" · result {} of {}", position + 1, self.matches.len())).unwrap_or_default();
        ui.small(format!("{} of {} effects{} · * any characters, ? one character", self.matches.len(), self.effects.len(), selection));
        if self.effects.is_empty() { ui.label("Scan installed OFX libraries to populate the tree."); return None; }
        if self.matches.is_empty() { ui.label("No plugins match this pattern."); return None; }
        let mut matching = vec![false; self.effects.len()];
        for &index in &self.matches { matching[index] = true; }
        let mut action = None;
        let mut clicked = None;
        let selected = self.selected_effect();
        let mut state = DrawState { effects: &self.effects, matching: &matching, selected, expanded: &mut self.expanded, scroll_to: &mut self.scroll_to, action: &mut action, clicked: &mut clicked };
        egui::ScrollArea::vertical().id_salt("composecraft-ofx-tree-scroll").auto_shrink([false, false]).max_height(ui.available_height().max(80.0)).show(ui, |ui| {
            Self::draw_branch(ui, &self.tree, "", &mut state);
        });
        if let Some(index) = clicked { self.select(index); }
        action
    }

    pub(crate) fn menu(&self, ui: &mut egui::Ui) -> Option<BrowserAction> {
        let mut action = None;
        Self::draw_menu_branch(ui, &self.tree, &self.effects, &mut action);
        action
    }

    fn menu_items(branch: &BrowserBranch) -> Vec<MenuItem<'_>> {
        let mut items = Vec::with_capacity(branch.children.len() + branch.effects.len());
        items.extend(branch.children.iter().map(|(name, child)| MenuItem::Group(name.as_str(), child)));
        items.extend(branch.effects.iter().copied().map(MenuItem::Effect));
        items
    }

    fn menu_page_limit(screen_height: f32) -> usize {
        (((screen_height - 130.0).max(130.0) / 25.0).floor() as usize).clamp(6, 20)
    }

    fn draw_menu_item(ui: &mut egui::Ui, item: &MenuItem<'_>, effects: &[BrowserEffect], action: &mut Option<BrowserAction>) {
        match item {
            MenuItem::Group(name, child) => {
                ui.menu_button(*name, |ui| Self::draw_menu_branch(ui, child, effects, action));
            }
            MenuItem::Effect(index) => {
                let effect = &effects[*index];
                if ui.button(&effect.leaf).on_hover_text(format!("{}\n{}", effect.identifier, effect.binary)).clicked() {
                    *action = Some(BrowserAction::Add { identifier: effect.identifier.clone(), binary: effect.binary.clone() });
                    ui.close();
                }
            }
        }
    }

    fn more_menu(ui: &mut egui::Ui, items: &[MenuItem<'_>], effects: &[BrowserEffect], action: &mut Option<BrowserAction>, base: usize, limit: usize) {
        let chunk_size = ((items.len() + limit - 1) / limit).max(limit);
        for (index, chunk) in items.chunks(chunk_size).enumerate() {
            let from = base + index * chunk_size;
            let to = from + chunk.len() - 1;
            ui.menu_button(format!("Entries {from}–{to}"), |ui| Self::draw_menu_page(ui, chunk, effects, action));
        }
    }

    fn draw_menu_page(ui: &mut egui::Ui, items: &[MenuItem<'_>], effects: &[BrowserEffect], action: &mut Option<BrowserAction>) {
        let height = ui.ctx().input(|input| input.content_rect().height());
        let limit = Self::menu_page_limit(height);
        let shown = if items.len() > limit { limit - 1 } else { items.len() };
        for item in &items[..shown] { Self::draw_menu_item(ui, item, effects, action); }
        if shown < items.len() {
            ui.menu_button("More…", |ui| Self::more_menu(ui, &items[shown..], effects, action, shown + 1, limit));
        }
    }

    fn draw_menu_branch(ui: &mut egui::Ui, branch: &BrowserBranch, effects: &[BrowserEffect], action: &mut Option<BrowserAction>) {
        let items = Self::menu_items(branch);
        Self::draw_menu_page(ui, &items, effects, action);
    }

    pub(crate) fn is_empty(&self) -> bool { self.effects.is_empty() }

    fn draw_branch(ui: &mut egui::Ui, branch: &BrowserBranch, parent_path: &str, state: &mut DrawState<'_>) {
        for (name, child) in &branch.children {
            let count = child.matching_count(state.matching);
            if count == 0 { continue; }
            let path = if parent_path.is_empty() { name.clone() } else { format!("{parent_path}.{name}") };
            let mut open = state.expanded.contains(&path);
            let response = egui::CollapsingHeader::new(format!("{name} ({count})")).id_salt(format!("composecraft-ofx-{path}")).open(Some(open)).show(ui, |ui| {
                Self::draw_branch(ui, child, &path, state);
            });
            if response.header_response.clicked() { open = !open; ui.ctx().request_repaint(); }
            if open { state.expanded.insert(path); } else { state.expanded.remove(&path); }
        }
        for &index in &branch.effects {
            if !state.matching[index] { continue; }
            let effect = &state.effects[index];
            let selected = state.selected == Some(index);
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 75.0).max(85.0);
                let fill = if selected { ui.visuals().selection.bg_fill } else { ui.visuals().widgets.inactive.bg_fill };
                let label = ui.add_sized([width, 24.0], egui::Button::new(effect.leaf.as_str()).fill(fill)).on_hover_text(format!("Create node: {}\n{}", effect.identifier, effect.binary));
                if label.clicked() {
                    *state.clicked = Some(index);
                    *state.action = Some(BrowserAction::Add { identifier: effect.identifier.clone(), binary: effect.binary.clone() });
                }
                if ui.small_button("Inspect").on_hover_text("Inspect without creating a node").clicked() {
                    *state.action = Some(BrowserAction::Inspect { identifier: effect.identifier.clone(), binary: effect.binary.clone() });
                }
                if *state.scroll_to == Some(index) {
                    ui.scroll_to_rect(label.rect, Some(egui::Align::Center));
                    *state.scroll_to = None;
                }
            });
        }
    }
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut pattern_pos, mut text_pos, mut star, mut resumed_text) = (0, 0, None, 0);
    while text_pos < text.len() {
        if pattern_pos < pattern.len() && (pattern[pattern_pos] == '?' || pattern[pattern_pos] == text[text_pos]) {
            pattern_pos += 1;
            text_pos += 1;
        } else if pattern_pos < pattern.len() && pattern[pattern_pos] == '*' {
            star = Some(pattern_pos);
            pattern_pos += 1;
            resumed_text = text_pos;
        } else if let Some(star_pos) = star {
            pattern_pos = star_pos + 1;
            resumed_text += 1;
            text_pos = resumed_text;
        } else {
            return false;
        }
    }
    while pattern_pos < pattern.len() && pattern[pattern_pos] == '*' { pattern_pos += 1; }
    pattern_pos == pattern.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn browser() -> OfxBrowser {
        let mut browser = OfxBrowser::default();
        browser.set_scan(&json!({"effects": [
            {"identifier": "net.fxarena.openfx.Morphology", "binary": "arena.ofx"},
            {"identifier": "eu.gmic.Chessboard", "binary": "gmic.ofx"},
            {"identifier": "eu.gmic.BlurGaussian", "binary": "gmic.ofx"},
            {"identifier": "net.fxarena.openfx.Text", "binary": "arena.ofx"}
        ]}));
        browser
    }

    #[test]
    fn browser_warning_paths_wrap_without_changing_the_original_message() {
        let error = "C:\\Program Files\\Common Files\\OFX\\Plugins\\Sapphire.ofx.bundle\\Contents\\Win64\\Sapphire.ofx: LoadLibraryExW failed";
        let wrapped = wrap_long_runs(error);
        assert!(wrapped.contains('\u{200A}'));
        assert_eq!(wrapped.replace('\u{200A}', ""), error);
        assert!(wrapped.split(|ch: char| ch.is_whitespace()).all(|run| run.chars().count() <= 22));
        assert_eq!(wrap_long_runs("Operation failed"), "Operation failed");
    }

    #[test]
    fn browser_warning_wrapping_is_safe_for_unicode_and_line_breaks() {
        let error = "ошибка_очень_длинного_идентификатора_и_пути\n次のエラー";
        let wrapped = wrap_long_runs(error);
        assert_eq!(wrapped.replace('\u{200A}', ""), error);
        assert!(wrapped.contains('\n'));
    }

    #[test]
    fn browser_content_height_stays_bounded() {
        assert_eq!(panel_height(160.0), 160.0);
        assert_eq!(panel_height(730.0), 580.0);
        assert_eq!(panel_height(40.0), 140.0);
        assert_eq!(panel_height(f32::INFINITY), 260.0);
    }

    #[test]
    fn popup_menu_page_size_is_bounded_to_fit_screen() {
        assert_eq!(OfxBrowser::menu_page_limit(180.0), 6);
        assert_eq!(OfxBrowser::menu_page_limit(800.0), 20);
        let browser = browser();
        assert_eq!(OfxBrowser::menu_items(&browser.tree.children["eu"].children["gmic"]).len(), 2);
    }

    #[test]
    fn dotted_plugin_identifiers_define_tree_groups() {
        let browser = browser();
        assert_eq!(browser.tree.children["eu"].children["gmic"].effects.len(), 2);
        assert_eq!(browser.tree.children["net"].children["fxarena"].children["openfx"].effects.len(), 2);
        assert_eq!(browser.effects.len(), 4);
    }

    #[test]
    fn wildcard_patterns_and_plain_text_find_leaf_or_identifier() {
        let mut browser = browser();
        browser.query = "*blur*".into();
        browser.refresh_matches();
        assert_eq!(browser.matches.len(), 1);
        assert_eq!(browser.effects[browser.matches[0]].leaf, "BlurGaussian");
        browser.query = "MORPH".into();
        browser.refresh_matches();
        assert_eq!(browser.matches.len(), 1);
        browser.query = "eu.gmic.???sboard".into();
        browser.refresh_matches();
        assert_eq!(browser.matches.len(), 0);
        browser.query = "eu.gmic.Chess?????".into();
        browser.refresh_matches();
        assert_eq!(browser.matches.len(), 1);
    }

    #[test]
    fn next_previous_wrap_and_reveal_selected_branch() {
        let mut browser = browser();
        browser.query = "*".into();
        browser.refresh_matches();
        browser.navigate(false);
        assert_eq!(browser.current, Some(3));
        assert!(browser.expanded.contains("net.fxarena.openfx"));
        browser.navigate(true);
        assert_eq!(browser.current, Some(0));
        assert_eq!(browser.scroll_to, browser.selected_effect());
    }

    #[test]
    fn wildcard_match_handles_unicode_and_empty_patterns() {
        assert!(wildcard_match("*blur*", "gmic.blurgaussian"));
        assert!(wildcard_match("α?c", "αβc"));
        assert!(wildcard_match("*", ""));
        assert!(!wildcard_match("", "any"));
        assert!(!wildcard_match("abc", "abcd"));
    }
}
