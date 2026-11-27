use composition_core::{Graph, NodeId, NodeOp};
use eframe::egui::{Pos2, Vec2};
use std::collections::{HashMap, HashSet};

pub(crate) const NODE_WIDTH: f32 = 168.0;
pub(crate) const NODE_HEIGHT: f32 = 80.0;
pub(crate) const INSERTION_GAP: f32 = NODE_WIDTH * 0.25;

pub(crate) fn node_height(op: &NodeOp) -> f32 {
    if matches!(op, NodeOp::Read { .. }) { 144.0 } else { NODE_HEIGHT }
}

fn traverse(graph: &Graph, start: NodeId, upstream: bool) -> HashSet<NodeId> {
    let mut visited = HashSet::from([start]);
    let mut frontier = vec![start];
    while let Some(current) = frontier.pop() {
        if upstream {
            if let Some(node) = graph.node(current) {
                for id in node.inputs.iter().flatten() {
                    if visited.insert(*id) { frontier.push(*id); }
                }
            }
        } else {
            for node in graph.nodes() {
                if node.inputs.contains(&Some(current)) && visited.insert(node.id) { frontier.push(node.id); }
            }
        }
    }
    visited
}

pub(crate) fn linked_nodes(graph: &Graph, start: NodeId, upstream: bool, downstream: bool) -> HashSet<NodeId> {
    let mut result = HashSet::from([start]);
    if upstream { result.extend(traverse(graph, start, true)); }
    if downstream { result.extend(traverse(graph, start, false)); }
    result
}

pub(crate) fn translate(positions: &mut HashMap<NodeId, Pos2>, ids: &HashSet<NodeId>, delta: Vec2) {
    for id in ids {
        if let Some(position) = positions.get_mut(id) { *position += delta; }
    }
}

pub(crate) fn place_below(graph_before: &Graph, positions: &mut HashMap<NodeId, Pos2>, source: NodeId, inserted: NodeId, inserted_height: f32) {
    let Some(source_node) = graph_before.node(source) else { return; };
    let Some(source_position) = positions.get(&source).copied() else { return; };
    let new_top = source_position.y + node_height(&source_node.op) + INSERTION_GAP;
    let descendants = linked_nodes(graph_before, source, false, true);
    let first_descendant = descendants.iter().filter(|&&id| id != source).filter_map(|id| positions.get(id).map(|position| position.y)).reduce(f32::min);
    if let Some(first_top) = first_descendant {
        let shift = (new_top + inserted_height + INSERTION_GAP - first_top).max(0.0);
        if shift > 0.0 {
            for id in &descendants {
                if *id != source {
                    if let Some(position) = positions.get_mut(id) { position.y += shift; }
                }
            }
        }
    }
    positions.insert(inserted, Pos2::new(source_position.x, new_top));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_graph() -> (Graph, [NodeId; 5]) {
        let mut graph = Graph::new();
        let source = graph.add(NodeOp::Solid { rgba: [1.0; 4] }, "Source").unwrap();
        let left = graph.add(NodeOp::Invert, "Left").unwrap();
        let right = graph.add(NodeOp::Invert, "Right").unwrap();
        let joined = graph.add(NodeOp::Over, "Joined").unwrap();
        let viewer = graph.add(NodeOp::Viewer, "Viewer").unwrap();
        graph.connect(source, left, 0).unwrap();
        graph.connect(source, right, 0).unwrap();
        graph.connect(left, joined, 0).unwrap();
        graph.connect(right, joined, 1).unwrap();
        graph.connect(joined, viewer, 0).unwrap();
        (graph, [source, left, right, joined, viewer])
    }

    #[test]
    fn modifier_groups_follow_branches_and_shared_descendants_once() {
        let (graph, [source, left, right, joined, viewer]) = sample_graph();
        assert_eq!(linked_nodes(&graph, left, false, true), HashSet::from([left, joined, viewer]));
        assert_eq!(linked_nodes(&graph, joined, true, false), HashSet::from([source, left, right, joined]));
        assert_eq!(linked_nodes(&graph, left, true, true), HashSet::from([source, left, joined, viewer]));
        let mut positions = [source, left, right, joined, viewer].into_iter().map(|id| (id, Pos2::new(10.0, 20.0))).collect();
        let selected = linked_nodes(&graph, left, true, true);
        translate(&mut positions, &selected, Vec2::new(9.0, -4.0));
        assert_eq!(positions[&right], Pos2::new(10.0, 20.0));
        assert!(selected.iter().all(|id| positions[id] == Pos2::new(19.0, 16.0)));
    }

    #[test]
    fn insertion_opens_space_under_source_without_moving_unrelated_nodes() {
        let (mut graph, [source, left, right, joined, viewer]) = sample_graph();
        let unrelated = graph.add(NodeOp::Invert, "Unrelated").unwrap();
        let mut positions = HashMap::from([
            (unrelated, Pos2::new(600.0, 390.0)),
            (source, Pos2::new(100.0, 100.0)),
            (left, Pos2::new(100.0, 270.0)),
            (right, Pos2::new(350.0, 270.0)),
            (joined, Pos2::new(180.0, 450.0)),
            (viewer, Pos2::new(180.0, 610.0)),
        ]);
        place_below(&graph, &mut positions, source, 900, NODE_HEIGHT);
        assert_eq!(positions[&900], Pos2::new(100.0, 222.0));
        assert_eq!(positions[&left].y, 344.0);
        assert_eq!(positions[&right].y, 344.0);
        assert_eq!(positions[&joined].y, 524.0);
        assert_eq!(positions[&viewer].y, 684.0);
        assert_eq!(positions[&unrelated], Pos2::new(600.0, 390.0));
    }
}
