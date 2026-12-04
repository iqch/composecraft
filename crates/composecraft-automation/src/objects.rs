use crate::Controller;
use serde_json::{json, Value};

pub fn call(controller: &mut Controller, method: &str, params: &Value) -> Result<Value, String> {
    let scope: Vec<u64> = serde_json::from_value(params.get("scope").cloned().unwrap_or_else(|| json!([]))).map_err(|error| format!("invalid scope: {error}"))?;
    match method {
        "object.document" => {
            let graph = controller.scoped_graph(&scope)?;
            Ok(json!({
                "revision": controller.revision(),
                "scope": scope,
                "graph_version": graph.version,
                "settings": controller.settings(),
                "metadata": controller.metadata(),
                "nodes": graph.nodes(),
            }))
        },
        "object.node" => {
            let id = params.get("id").and_then(Value::as_u64).ok_or("object.node requires integer id")?;
            let frame = match params.get("frame") {
                Some(value) => i32::try_from(value.as_i64().ok_or("frame must be an integer")?).map_err(|_| "frame out of range")?,
                None => controller.settings().first_frame,
            };
            let graph = controller.scoped_graph(&scope)?;
            let node = graph.node(id).ok_or_else(|| format!("node {id} not found"))?;
            Ok(json!({
                "revision": controller.revision(),
                "scope": scope,
                "node": node,
                "frame": frame,
                "parameters": node.parameter_values_at(frame),
            }))
        }
        "object.node.set" => {
            let revision = params.get("revision").and_then(Value::as_u64).ok_or("object.node.set requires revision")?;
            if revision != controller.revision() {
                return Err(format!("stale object revision: expected {}, received {revision}; refresh before editing", controller.revision()));
            }
            let id = params.get("id").and_then(Value::as_u64).ok_or("object.node.set requires integer id")?;
            if controller.scoped_graph(&scope)?.node(id).is_none() { return Err(format!("node {id} not found")); }
            let field = params.get("field").and_then(Value::as_str).ok_or("object.node.set requires field")?;
            let value = params.get("value").ok_or("object.node.set requires value")?;
            let command = match field {
                "name" => {
                    let name = value.as_str().ok_or("name must be a string")?;
                    ("graph.rename", json!({"id": id, "name": name}))
                }
                "disabled" => {
                    let disabled = value.as_bool().ok_or("disabled must be a boolean")?;
                    ("graph.bypass", json!({"id": id, "disabled": disabled}))
                }
                "parameter" | "keyframe" => {
                    let name = params.get("name").and_then(Value::as_str).ok_or("parameter name is required")?;
                    let mut args = json!({"id": id, "name": name, "value": value});
                    if let Some(frame) = params.get("frame") {
                        let frame = i32::try_from(frame.as_i64().ok_or("frame must be an integer")?).map_err(|_| "frame out of range")?;
                        args["frame"] = json!(frame);
                    } else if field == "keyframe" {
                        return Err("keyframe requires frame".into());
                    }
                    (if field == "keyframe" { "node.keyframe.set" } else { "node.parameter.set" }, args)
                }
                _ => return Err(format!("unsupported addressed field: {field}")),
            };
            let result = if scope.is_empty() {
                controller.execute(command.0, &command.1)?
            } else {
                controller.execute("graph.scope.execute", &json!({"path": scope, "method": command.0, "params": command.1}))?
            };
            Ok(json!({"id": id, "revision": controller.revision(), "result": result}))
        }
        _ => Err(format!("unknown object method: {method}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addressed_edits_refuse_stale_revisions() {
        let mut controller = Controller::new();
        let id = controller.execute("graph.add", &json!({"name":"First", "op":{"kind":"background","rgba":[0.1,0.2,0.3,1.0]}})).unwrap()["id"].as_u64().unwrap();
        let revision = controller.revision();
        let first = call(&mut controller, "object.node.set", &json!({"id":id,"revision":revision,"field":"name","value":"Second"})).unwrap();
        assert!(first["revision"].as_u64().unwrap() > revision);
        let stale = call(&mut controller, "object.node.set", &json!({"id":id,"revision":revision,"field":"name","value":"Overwritten"}));
        assert!(stale.unwrap_err().contains("stale"));
        assert_eq!(controller.graph().node(id).unwrap().name, "Second");
    }

    #[test]
    fn addressed_node_can_be_read_inside_container() {
        let mut controller = Controller::new();
        let operation = serde_json::to_value(composition_core::new_container_operation()).unwrap();
        let container = controller.execute("graph.add", &json!({"name":"Group", "op":operation})).unwrap()["id"].as_u64().unwrap();
        let inside = call(&mut controller, "object.document", &json!({"scope":[container]})).unwrap();
        let nodes = inside["nodes"].as_array().unwrap();
        assert!(!nodes.is_empty());
        let child = nodes[0]["id"].as_u64().unwrap();
        let detail = call(&mut controller, "object.node", &json!({"scope":[container], "id":child})).unwrap();
        assert_eq!(detail["node"]["id"], child);
    }

    #[test]
    fn addressed_node_read_returns_parameters() {
        let mut controller = Controller::new();
        let id = controller.execute("graph.add", &json!({"op":{"kind":"background","rgba":[0.1,0.2,0.3,1.0]}})).unwrap()["id"].as_u64().unwrap();
        let read = call(&mut controller, "object.node", &json!({"id":id})).unwrap();
        assert_eq!(read["node"]["id"], id);
        assert_eq!(read["parameters"]["rgba"], json!([0.1,0.2,0.3,1.0]));
    }
}
