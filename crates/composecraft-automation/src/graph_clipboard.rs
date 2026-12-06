use composition_core::{Graph, Node, NodeId};
use std::collections::{HashMap, HashSet};

fn unique_name(name: &str, occupied: &mut HashSet<String>) -> String {
    let stem = if name.trim().is_empty() { "Node" } else { name.trim() };
    if occupied.insert(stem.to_lowercase()) { return stem.to_owned(); }
    let initial = format!("{stem} Copy");
    if occupied.insert(initial.to_lowercase()) { return initial; }
    for number in 2..=100_000 {
        let candidate = format!("{initial} {number}");
        if occupied.insert(candidate.to_lowercase()) { return candidate; }
    }
    format!("{initial} {}", occupied.len())
}

fn remap_binding(binding: &str, names: &HashMap<String, String>) -> String {
    let mut pairs: Vec<_> = names.iter().collect();
    pairs.sort_by_key(|(original, _)| std::cmp::Reverse(original.len()));
    binding.split(',').map(|part| {
        let value = part.trim();
        for (original, renamed) in &pairs {
            if value == original.as_str() { return renamed.to_string(); }
            if let Some(suffix) = value.strip_prefix(original.as_str()) {
                if suffix.starts_with('.') { return format!("{renamed}{suffix}"); }
            }
        }
        value.to_owned()
    }).collect::<Vec<_>>().join(", ")
}

pub fn paste_nodes(graph: &mut Graph, originals: &[Node]) -> Result<Vec<(NodeId, NodeId)>, String> {
    if originals.is_empty() { return Err("no nodes to paste".into()); }
    if originals.len() > 2048 { return Err("node paste batch is too large".into()); }
    let mut seen = HashSet::new();
    for original in originals {
        if !seen.insert(original.id) { return Err(format!("duplicate clipboard node ID {}", original.id)); }
    }
    let mut updated = graph.clone();
    let mut occupied: HashSet<String> = updated.nodes().iter().map(|node| node.name.to_lowercase()).collect();
    let mut mapping = HashMap::new();
    let mut old_to_new_names = HashMap::new();
    let mut ordered = Vec::with_capacity(originals.len());
    for original in originals {
        let name = unique_name(&original.name, &mut occupied);
        let id = updated.add(original.op.clone(), name.clone()).map_err(|error| error.to_string())?;
        old_to_new_names.entry(original.name.clone()).or_insert(name);
        mapping.insert(original.id, id);
        ordered.push((original.id, id));
    }
    for original in originals {
        let id = mapping[&original.id];
        let mut replacement = original.clone();
        replacement.id = id;
        replacement.name = updated.node(id).ok_or("missing freshly created node")?.name.clone();
        replacement.bindings = replacement.bindings.iter().map(|(parameter, binding)| (parameter.clone(), remap_binding(binding, &old_to_new_names))).collect();
        updated.replace_parameter_state(replacement).map_err(|error| error.to_string())?;
        updated.set_style(id, original.description.clone(), original.color).map_err(|error| error.to_string())?;
        updated.set_disabled(id, original.disabled).map_err(|error| error.to_string())?;
        if let Some(origin) = original.reference.clone() { updated.assign_reference(id, origin).map_err(|error| error.to_string())?; }
        if updated.node(id).is_some_and(|node| node.outputs != original.outputs) {
            updated.set_outputs(id, original.outputs.clone()).map_err(|error| error.to_string())?;
        }
    }
    for original in originals {
        let target = mapping[&original.id];
        for (index, source) in original.inputs.iter().enumerate() {
            if let Some(source) = source.and_then(|id| mapping.get(&id).copied()) {
                updated.connect_output(source, original.input_outputs.get(index).copied().unwrap_or(0), target, index).map_err(|error| error.to_string())?;
            }
        }
    }
    updated.validate().map_err(|error| error.to_string())?;
    *graph = updated;
    Ok(ordered)
}

pub fn remove_nodes(graph: &mut Graph, ids: &[NodeId]) -> Result<(), String> {
    if ids.is_empty() { return Err("no nodes selected".into()); }
    let mut unique = HashSet::new();
    for id in ids {
        if !unique.insert(*id) { return Err(format!("duplicate node ID {id}")); }
        if graph.node(*id).is_none() { return Err(format!("missing node {id}")); }
    }
    let mut updated = graph.clone();
    for id in ids { updated.remove(*id).map_err(|error| error.to_string())?; }
    updated.validate().map_err(|error| error.to_string())?;
    *graph = updated;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use composition_core::NodeOp;

    #[test]
    fn paste_preserves_internal_links_and_silently_names_copies() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::Solid { rgba: [0.2, 0.3, 0.4, 1.0] }, "Color").unwrap();
        let effect = graph.add(NodeOp::Invert, "Invert").unwrap();
        graph.connect(source, effect, 0).unwrap();
        let originals: Vec<_> = [source, effect].into_iter().map(|id| graph.node(id).unwrap().clone()).collect();
        let first = paste_nodes(&mut graph, &originals).unwrap();
        assert_eq!(graph.node(first[0].1).unwrap().name, "Color Copy");
        assert_eq!(graph.node(first[1].1).unwrap().inputs[0], Some(first[0].1));
        let second = paste_nodes(&mut graph, &originals).unwrap();
        assert_eq!(graph.node(second[0].1).unwrap().name, "Color Copy 2");
        assert_eq!(graph.node(second[1].1).unwrap().inputs[0], Some(second[0].1));
    }

    #[test]
    fn pasted_external_connections_are_not_retained() {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::Solid { rgba: [1.0; 4] }, "Source").unwrap();
        let effect = graph.add(NodeOp::Invert, "Invert").unwrap();
        graph.connect(source, effect, 0).unwrap();
        let original = graph.node(effect).unwrap().clone();
        let pasted = paste_nodes(&mut graph, &[original]).unwrap()[0].1;
        assert_eq!(graph.node(pasted).unwrap().inputs[0], None);
    }

    #[test]
    fn pasted_unbound_time_does_not_restore_default_and_carries_animation() {
        for op in [NodeOp::pattern_default(), NodeOp::vector_field_default(), NodeOp::AnimCurve { time: 0.0, splines: vec![] }] {
            let mut graph = Graph::new();
            let original_id = graph.add(op, "Animated Source").unwrap();
            graph.set_binding(original_id, "time", "").unwrap();
            let original = graph.node(original_id).unwrap().with_keyframe_value("time", serde_json::json!(9.0), 9).unwrap();
            graph.replace_parameter_state(original.clone()).unwrap();
            let new_id = paste_nodes(&mut graph, &[original.clone()]).unwrap()[0].1;
            assert!(graph.node(new_id).unwrap().bindings.is_empty());
            assert_eq!(graph.node(new_id).unwrap().animation, original.animation);
            let saved = serde_json::to_value(&graph).unwrap();
            let loaded: Graph = serde_json::from_value(saved).unwrap();
            assert!(loaded.node(new_id).unwrap().bindings.is_empty());
            assert_eq!(loaded.node(new_id).unwrap().animation, original.animation);
        }
    }

    #[test]
    fn invalid_batch_delete_is_atomic() {
        let mut graph = Graph::new();
        let a = graph.add(NodeOp::Invert, "First").unwrap();
        let before = serde_json::to_string(&graph).unwrap();
        assert!(remove_nodes(&mut graph, &[a, 9999]).is_err());
        assert_eq!(serde_json::to_string(&graph).unwrap(), before);
    }

    #[test]
    fn binding_name_rewrites_only_selected_sources() {
        let map = HashMap::from([("Colors".to_owned(), "Colors Copy".to_owned())]);
        assert_eq!(remap_binding("Colors.r, $time, Other.g", &map), "Colors Copy.r, $time, Other.g");
        assert_eq!(remap_binding("Colors", &map), "Colors Copy");
    }
}
