use composition_core::NodeId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ContainerGraphLayout {
    pub positions: HashMap<NodeId, [f32; 2]>,
    pub ports: HashMap<NodeId, NodePorts>,
    pub pan: [f32; 2],
    pub zoom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Port {
    pub side: Side,
    pub t: f32,
}

impl Port {
    pub fn new(side: Side, t: f32) -> Self {
        Self { side, t }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodePorts {
    pub inputs: Vec<Port>,
    pub output: Port,
    #[serde(default)]
    pub extra_outputs: Vec<Port>,
}

impl NodePorts {
    pub fn new(input_count: usize) -> Self {
        Self {
            inputs: (0..input_count).map(|index| Port::new(Side::Top, (index + 1) as f32 / (input_count + 1) as f32)).collect(),
            output: Port::new(Side::Bottom, 0.5),
            extra_outputs: Vec::new(),
        }
    }

    pub fn ensure_outputs(&mut self, count: usize) {
        self.extra_outputs.resize(count.saturating_sub(1), Port::new(Side::Bottom, 0.5));
        if count > 1 && self.output.side == Side::Bottom {
            self.output.t = 1.0 / (count + 1) as f32;
        }
        for (index, port) in self.extra_outputs.iter_mut().enumerate() {
            if port.side == Side::Bottom { port.t = (index + 2) as f32 / (count + 1) as f32; }
        }
    }

    pub fn output_port(&self, index: usize) -> Option<Port> {
        if index == 0 { Some(self.output) } else { self.extra_outputs.get(index - 1).copied() }
    }

    pub fn relocate(&mut self, selected: Option<usize>, side: Side, target_t: f32) {
        let mut all: Vec<(Option<usize>, Port)> = self.inputs.iter().enumerate().map(|(index, port)| (Some(index), *port)).collect();
        all.push((None, self.output));
        for (key, location) in &mut all {
            if *key == selected {
                location.side = side;
                location.t = target_t.clamp(0.0, 1.0);
            }
        }
        for edge in [Side::Top, Side::Right, Side::Bottom, Side::Left] {
            let mut indices: Vec<usize> = (0..all.len()).filter(|index| all[*index].1.side == edge).collect();
            indices.sort_by(|a, b| all[*a].1.t.total_cmp(&all[*b].1.t));
            let count = indices.len();
            for (order, index) in indices.into_iter().enumerate() {
                all[index].1.t = (order + 1) as f32 / (count + 1) as f32;
            }
        }
        for (key, location) in all {
            match key {
                Some(index) => self.inputs[index] = location,
                None => self.output = location,
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct GuiDocument {
    pub positions: HashMap<NodeId, [f32; 2]>,
    pub ports: HashMap<NodeId, NodePorts>,
    pub container_layouts: HashMap<String, ContainerGraphLayout>,
    pub inspector_width: f32,
    pub viewer_height: f32,
    pub inspector_on_left: bool,
    pub graph_above_viewer: bool,
    pub timeline_pinned: bool,
    pub timeline_at_top: bool,
    pub viewer_collapsed: bool,
    pub graph_collapsed: bool,
    pub inspector_collapsed: bool,
    pub workspace_collapsed: bool,
    pub tool_dock_height: f32,
    pub console_visible: bool,
    pub editor_tab: u8,
    pub render_queue_visible: bool,
    pub active_tool_tab: u8,
    pub pinned_inspectors: Vec<NodeId>,
    pub inspector_tabs: HashMap<NodeId, u8>,
    pub onscreen_slider_positions: HashMap<NodeId, [f32; 2]>,
}

impl Default for GuiDocument {
    fn default() -> Self {
        Self {
            positions: HashMap::new(),
            ports: HashMap::new(),
            container_layouts: HashMap::new(),
            inspector_width: 420.0,
            viewer_height: 340.0,
            inspector_on_left: false,
            graph_above_viewer: false,
            timeline_pinned: false,
            timeline_at_top: false,
            viewer_collapsed: false,
            graph_collapsed: false,
            inspector_collapsed: false,
            workspace_collapsed: false,
            tool_dock_height: 245.0,
            console_visible: false,
            editor_tab: 0,
            render_queue_visible: false,
            active_tool_tab: 0,
            pinned_inspectors: Vec::new(),
            inspector_tabs: HashMap::new(),
            onscreen_slider_positions: HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_project_layout_uses_defaults_for_new_fields() {
        let layout: GuiDocument = serde_json::from_value(serde_json::json!({"positions":{},"ports":{},"inspector_width":420.0,"viewer_height":340.0})).unwrap();
        assert!(!layout.timeline_at_top);
        assert!(!layout.inspector_collapsed);
        assert!(!layout.viewer_collapsed);
    }

    #[test]
    fn timeline_and_splitter_states_survive_roundtrip() {
        let layout = GuiDocument { timeline_at_top: true, timeline_pinned: true, graph_collapsed: true, ..GuiDocument::default() };
        let decoded: GuiDocument = serde_json::from_value(serde_json::to_value(layout).unwrap()).unwrap();
        assert!(decoded.timeline_at_top);
        assert!(decoded.timeline_pinned);
        assert!(decoded.graph_collapsed);
    }

    #[test]
    fn each_node_block_keeps_its_own_tab() {
        let mut layout = GuiDocument::default();
        layout.inspector_tabs.insert(3, 0);
        layout.inspector_tabs.insert(7, 1);
        let decoded: GuiDocument = serde_json::from_value(serde_json::to_value(layout).unwrap()).unwrap();
        assert_eq!(decoded.inspector_tabs.get(&3), Some(&0));
        assert_eq!(decoded.inspector_tabs.get(&7), Some(&1));
    }

    #[test]
    fn onscreen_slider_position_survives_roundtrip() {
        let mut layout = GuiDocument::default();
        layout.onscreen_slider_positions.insert(9, [0.24, 0.37]);
        let decoded: GuiDocument = serde_json::from_value(serde_json::to_value(layout).unwrap()).unwrap();
        assert_eq!(decoded.onscreen_slider_positions.get(&9), Some(&[0.24, 0.37]));
    }

    #[test]
    fn tool_dock_tabs_and_height_roundtrip() {
        let layout = GuiDocument { tool_dock_height: 330.0, console_visible: true, render_queue_visible: true, active_tool_tab: 1, ..GuiDocument::default() };
        let decoded: GuiDocument = serde_json::from_value(serde_json::to_value(layout).unwrap()).unwrap();
        assert_eq!(decoded.tool_dock_height, 330.0);
        assert_eq!(decoded.active_tool_tab, 1);
        assert!(decoded.console_visible && decoded.render_queue_visible);
    }

    #[test]
    fn previous_documents_keep_optional_bottom_tool_docks_closed() {
        let decoded: GuiDocument = serde_json::from_str(r#"{"positions":{},"ports":{}}"#).unwrap();
        assert_eq!(decoded.active_tool_tab, 0);
        assert!(!decoded.console_visible && !decoded.render_queue_visible);
    }

    #[test]
    fn editor_tab_keeps_python_console_at_graph_level() {
        let doc = GuiDocument { editor_tab: 2, console_visible: true, ..GuiDocument::default() };
        let loaded: GuiDocument = serde_json::from_value(serde_json::to_value(doc).unwrap()).unwrap();
        assert_eq!(loaded.editor_tab, 2);
        assert!(loaded.console_visible);
        assert_eq!(serde_json::from_str::<GuiDocument>("{}").unwrap().editor_tab, 0);
    }

    #[test]
    fn ports_balance_after_side_transfer() {
        let mut ports = NodePorts::new(2);
        ports.relocate(Some(0), Side::Bottom, 0.1);
        assert_eq!(ports.inputs[0].side, Side::Bottom);
        assert_eq!(ports.output.side, Side::Bottom);
        assert!((ports.inputs[0].t - 1.0 / 3.0).abs() < 0.001);
        assert!((ports.output.t - 2.0 / 3.0).abs() < 0.001);
    }

    #[test]
    fn serialized_layout_restores_connections() {
        let mut snapshot = GuiDocument::default();
        snapshot.ports.insert(7, NodePorts::new(2));
        snapshot.ports.get_mut(&7).unwrap().relocate(Some(0), Side::Right, 0.8);
        let decoded: GuiDocument = serde_json::from_str(&serde_json::to_string(&snapshot).unwrap()).unwrap();
        assert_eq!(decoded.ports.get(&7).unwrap().inputs[0].side, Side::Right);
    }
}
