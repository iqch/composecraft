use composition_core::OfxParameterLayout;
use std::collections::{BTreeMap, HashSet};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FieldGroup {
    Parameter(String),
    Group { name: String, parameters: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParameterPage {
    pub name: String,
    pub items: Vec<FieldGroup>,
}

fn flush_group(page: &mut ParameterPage, pending: &mut Option<(String, Vec<String>)>) {
    if let Some((name, parameters)) = pending.take() {
        if !parameters.is_empty() { page.items.push(FieldGroup::Group { name, parameters }); }
    }
}

pub(crate) fn pages(layout: &[OfxParameterLayout], values: &BTreeMap<String, Value>) -> Vec<ParameterPage> {
    let mut result = vec![ParameterPage { name: String::new(), items: Vec::new() }];
    let mut group: Option<(String, Vec<String>)> = None;
    let mut used = HashSet::new();
    let mut containers = HashSet::new();
    for entry in layout {
        if matches!(entry.parameter_type.as_str(), "OfxParamTypePage" | "OfxParamTypeGroup") { containers.insert(entry.name.as_str()); }
    }
    for entry in layout {
        match entry.parameter_type.as_str() {
            "OfxParamTypePage" => {
                flush_group(result.last_mut().expect("page"), &mut group);
                result.push(ParameterPage { name: entry.name.clone(), items: Vec::new() });
            }
            "OfxParamTypeGroup" => {
                flush_group(result.last_mut().expect("page"), &mut group);
                group = Some((entry.name.clone(), Vec::new()));
            }
            _ if !used.contains(&entry.name) && !containers.contains(entry.name.as_str()) => {
                let belongs = group.as_ref().is_some_and(|(name, _)| if entry.parent.is_empty() { entry.name.starts_with(name) && entry.name != *name } else { entry.parent == *name });
                if belongs {
                    if let Some((_, fields)) = group.as_mut() { fields.push(entry.name.clone()); }
                } else {
                    flush_group(result.last_mut().expect("page"), &mut group);
                    result.last_mut().expect("page").items.push(FieldGroup::Parameter(entry.name.clone()));
                }
                used.insert(entry.name.clone());
            }
            _ => {}
        }
    }
    flush_group(result.last_mut().expect("page"), &mut group);
    for key in values.keys() {
        if !used.contains(key) && !containers.contains(key.as_str()) {
            result.last_mut().expect("page").items.push(FieldGroup::Parameter(key.clone()));
        }
    }
    result.retain(|page| !page.items.is_empty());
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(name: &str, kind: &str) -> OfxParameterLayout {
        OfxParameterLayout { name: name.into(), parameter_type: kind.into(), choice_options: Vec::new(), choice_order: Vec::new(), parent: String::new(), page_children: Vec::new() }
    }

    #[test]
    fn page_spans_until_next_page_and_group_collects_prefixed_fields() {
        let layout = [item("Controls", "OfxParamTypePage"), item("amount", "OfxParamTypeDouble"), item("matrix", "OfxParamTypeGroup"), item("matrix00", "OfxParamTypeDouble"), item("matrix01", "OfxParamTypeDouble"), item("mix", "OfxParamTypeDouble"), item("Advanced", "OfxParamTypePage"), item("quality", "OfxParamTypeChoice")];
        let values = BTreeMap::from([("Controls".into(), json!(0)), ("amount".into(), json!(1)), ("matrix".into(), json!(0)), ("matrix00".into(), json!(1)), ("matrix01".into(), json!(0)), ("mix".into(), json!(1)), ("quality".into(), json!(1))]);
        let sections = pages(&layout, &values);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].name, "Controls");
        assert_eq!(sections[0].items[1], FieldGroup::Group { name: "matrix".into(), parameters: vec!["matrix00".into(), "matrix01".into()] });
        assert_eq!(sections[0].items[2], FieldGroup::Parameter("mix".into()));
        assert_eq!(sections[1].name, "Advanced");
    }

    #[test]
    fn explicit_parent_contains_fields_even_when_the_name_has_no_prefix() {
        let mut member = item("weight", "OfxParamTypeDouble");
        member.parent = "matrix".into();
        let layout = [item("Controls", "OfxParamTypePage"), item("matrix", "OfxParamTypeGroup"), member];
        let values = BTreeMap::from([("weight".into(), json!(0.5))]);
        let sections = pages(&layout, &values);
        assert_eq!(sections[0].items[0], FieldGroup::Group { name: "matrix".into(), parameters: vec!["weight".into()] });
    }

    #[test]
    fn declared_parameters_without_defaults_remain_visible() {
        let layout = [item("Intensity", "OfxParamTypeDouble"), item("HiddenFlag", "OfxParamTypeBoolean"), item("CustomBlob", "OfxParamTypeCustom")];
        let values = BTreeMap::from([("Intensity".into(), json!(1.0))]);
        let pages = pages(&layout, &values);
        assert_eq!(pages[0].items, vec![FieldGroup::Parameter("Intensity".into()), FieldGroup::Parameter("HiddenFlag".into()), FieldGroup::Parameter("CustomBlob".into())]);
    }

    #[test]
    fn old_documents_without_layout_keep_their_fields() {
        let values = BTreeMap::from([("amount".into(), json!(2)), ("mix".into(), json!(1))]);
        let sections = pages(&[], &values);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].items.len(), 2);
        assert_eq!(sections[0].name, "");
    }
}

pub(crate) fn choice_items(layout: &OfxParameterLayout) -> Vec<(usize, &str)> {
    let mut options: Vec<(usize, &str)> = layout.choice_options.iter().enumerate().map(|(index, label)| (index, label.as_str())).collect();
    if layout.choice_order.len() == options.len() {
        options.sort_by_key(|(index, _)| (layout.choice_order[*index], *index));
    }
    options
}

pub(crate) fn choice_field(ui: &mut eframe::egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut Value, layout: &OfxParameterLayout) -> bool {
    let Some(index) = value.as_i64().or_else(|| value.as_f64().map(|number| number as i64)) else { return false; };
    let options = choice_items(layout);
    let label = usize::try_from(index).ok().and_then(|index| layout.choice_options.get(index)).map(String::as_str).unwrap_or("<unknown>");
    let mut selected = index;
    eframe::egui::ComboBox::from_id_salt(id).selected_text(label).show_ui(ui, |ui| {
        for (option, label) in options { ui.selectable_value(&mut selected, option as i64, label); }
    });
    if selected != index { *value = serde_json::json!(selected); return true; }
    false
}

#[cfg(test)]
mod choice_tests {
    use super::*;

    #[test]
    fn choice_items_keep_original_integer_indices_after_display_reordering() {
        let choice = OfxParameterLayout { name: "pixel".into(), parameter_type: "OfxParamTypeChoice".into(), choice_options: vec!["None".into(), "Mirror".into(), "Tile".into()], choice_order: vec![3, 1, 2], parent: String::new(), page_children: Vec::new() };
        let items = choice_items(&choice);
        assert_eq!(items, vec![(1, "Mirror"), (2, "Tile"), (0, "None")]);
        assert_eq!(choice.choice_options[2], "Tile");
    }
}
