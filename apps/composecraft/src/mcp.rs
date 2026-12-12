use composecraft_automation::Controller;
use serde_json::{json, Value};
use std::error::Error;
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;

const PROTOCOL_VERSION: &str = "2025-11-25";
const MAX_REQUEST_BYTES: usize = 128 * 1024;
const MAX_SCRIPT_STEPS: usize = 32;
const SAFE_COMMANDS: &[&str] = &[
    "object.document", "object.node", "object.node.set", "document.inspect", "project.settings",
    "project.configure", "project.new", "project.undo", "project.redo", "project.history",
    "project.is_dirty", "graph.add", "graph.remove", "graph.rename", "graph.bypass",
    "graph.connect", "graph.disconnect", "graph.splice", "graph.insert_after", "graph.detach",
    "graph.style", "graph.duplicate", "graph.set_op", "graph.replace", "graph.outputs.set",
    "node.parameter.set", "node.keyframe.set", "render.pixel", "render.inspect",
];
const PURE_OPERATIONS: &[&str] = &[
    "solid", "blur", "background", "checkerboard", "invert", "exposure", "merge", "channel_math", "raster_mix", "grade",
    "color_correct", "viewer", "output", "fit", "crop", "pan", "ramp",
    "poly_curve", "shape", "over",
];

pub fn serve(args: &[String]) -> Result<(), Box<dyn Error>> {
    let mut read_root = None;
    let mut write_root = None;
    let mut index = 0;
    while index < args.len() {
        let target = match args[index].as_str() {
            "--automation-read-root" => &mut read_root,
            "--automation-write-root" => &mut write_root,
            other => return Err(format!("unknown MCP argument: {other}").into()),
        };
        index += 1;
        let path = args.get(index).ok_or("automation root argument requires a directory")?;
        if target.is_some() { return Err("duplicate automation root argument".into()); }
        let resolved = std::fs::canonicalize(path).map_err(|error| format!("invalid automation root {path}: {error}"))?;
        if !resolved.is_dir() { return Err(format!("automation root is not a directory: {path}").into()); }
        *target = Some(resolved);
        index += 1;
    }
    let _roots: (PathBuf, PathBuf) = (read_root.ok_or("mcp requires --automation-read-root")?, write_root.ok_or("mcp requires --automation-write-root")?);
    let input = io::stdin();
    let mut reader = input.lock();
    let output = io::stdout();
    let mut writer = output.lock();
    let mut buffer = Vec::new();
    let mut initialized = false;
    let mut controller = Controller::new();
    loop {
        buffer.clear();
        if reader.by_ref().take((MAX_REQUEST_BYTES + 1) as u64).read_until(b'\n', &mut buffer)? == 0 { break; }
        if buffer.len() > MAX_REQUEST_BYTES {
            writeln!(writer, "{}", rpc_error(Value::Null, -32600, "MCP request exceeds size limit"))?;
            writer.flush()?;
            break;
        }
        let request: Value = match serde_json::from_slice(&buffer) {
            Ok(value) => value,
            Err(error) => {
                writeln!(writer, "{}", rpc_error(Value::Null, -32700, &error.to_string()))?;
                writer.flush()?;
                continue;
            }
        };
        if request.get("id").is_none() { continue; }
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        let params = request.get("params").unwrap_or(&Value::Null);
        let response = match method {
            "initialize" => {
                initialized = true;
                rpc_ok(id, json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {"tools": {}}, "serverInfo": {"name": "composecraft", "version": env!("CARGO_PKG_VERSION")}}))
            }
            _ if !initialized => rpc_error(id, -32000, "MCP initialize must be called first"),
            "ping" => rpc_ok(id, json!({})),
            "tools/list" => rpc_ok(id, json!({"tools": tools()})),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let arguments = params.get("arguments").unwrap_or(&Value::Null);
                match run_tool(&mut controller, name, arguments) {
                    Ok(result) => rpc_ok(id, text_result(result, false)),
                    Err(error) if !tools().iter().any(|tool| tool["name"].as_str() == Some(name)) => rpc_error(id, -32602, &error),
                    Err(error) => rpc_ok(id, text_result(json!({"error": error}), true)),
                }
            }
            _ => rpc_error(id, -32601, "unknown MCP method"),
        };
        writeln!(writer, "{response}")?;
        writer.flush()?;
    }
    Ok(())
}

fn rpc_ok(id: Value, result: Value) -> Value {
    json!({"jsonrpc":"2.0", "id":id, "result":result})
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc":"2.0", "id":id, "error":{"code":code, "message":message}})
}

fn text_result(value: Value, is_error: bool) -> Value {
    let rendered = serde_json::to_string_pretty(&value).unwrap_or_else(|_| "null".into());
    json!({"content":[{"type":"text","text":rendered}], "structuredContent":value, "isError":is_error})
}

fn tools() -> Vec<Value> {
    vec![
        json!({"name":"composecraft_commands", "title":"Supported ComposeCraft commands", "description":"List safe in-memory commands exposed to this MCP session. File, OpenFX loading and render-write operations are not exposed.", "inputSchema":{"type":"object","properties":{}}, "annotations":{"readOnlyHint":true}}),
        json!({"name":"composecraft_document", "title":"Inspect composition", "description":"Read the current graph, nodes, settings and document revision.", "inputSchema":{"type":"object","properties":{}}, "annotations":{"readOnlyHint":true}}),
        json!({"name":"composecraft_node", "title":"Inspect node", "description":"Read a node's authored properties, animation and parameter values at a frame.", "inputSchema":{"type":"object","properties":{"id":{"type":"integer","minimum":0},"frame":{"type":"integer"}},"required":["id"]}, "annotations":{"readOnlyHint":true}}),
        json!({"name":"composecraft_run", "title":"Execute composition command", "description":"Execute an allowed command, optionally requiring an exact document revision to prevent stale edits. Does not perform disk I/O.", "inputSchema":{"type":"object","properties":{"command":{"type":"string"},"params":{"type":"object"},"revision":{"type":"integer","minimum":0}},"required":["command"]},"annotations":{"readOnlyHint":false,"destructiveHint":true}}),
        json!({"name":"composecraft_run_script", "title":"Execute sequential composition edits", "description":"Execute up to 32 in-memory commands in order. Stops on first failure; earlier edits remain and may be undone.", "inputSchema":{"type":"object","properties":{"steps":{"type":"array","maxItems":32,"items":{"type":"object","properties":{"command":{"type":"string"},"params":{"type":"object"}},"required":["command"]}},"revision":{"type":"integer","minimum":0}},"required":["steps"]},"annotations":{"readOnlyHint":false,"destructiveHint":true}}),
    ]
}

fn validate(command: &str, params: &Value) -> Result<(), String> {
    if !SAFE_COMMANDS.contains(&command) { return Err(format!("command {command} is not available to MCP; filesystem and plugin operations are disabled")); }
    if matches!(command, "graph.add" | "graph.set_op" | "graph.replace") {
        let kind = params.get("op").and_then(|op| op.get("kind")).and_then(Value::as_str).ok_or("graph operation requires op.kind")?;
        if !PURE_OPERATIONS.contains(&kind) { return Err(format!("node type {kind} is not allowed in the in-memory MCP session")); }
    }
    if matches!(command, "render.pixel" | "render.inspect") {
        let width = params.get("width").and_then(Value::as_u64).ok_or("render width is required")?;
        let height = params.get("height").and_then(Value::as_u64).ok_or("render height is required")?;
        if width == 0 || height == 0 || width > 256 || height > 256 { return Err("MCP preview limited to 256x256 pixels".into()); }
    }
    Ok(())
}

fn run_command(controller: &mut Controller, command: &str, params: &Value) -> Result<Value, String> {
    if !params.is_object() { return Err("command params must be an object".into()); }
    validate(command, params)?;
    let result = controller.execute(command, params)?;
    Ok(json!({"result":result, "revision":controller.revision()}))
}

fn run_tool(controller: &mut Controller, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "composecraft_commands" => Ok(json!({"commands":SAFE_COMMANDS, "scope":"headless in-memory session"})),
        "composecraft_document" => controller.execute("object.document", &json!({})),
        "composecraft_node" => controller.execute("object.node", args),
        "composecraft_run" => {
            let command = args.get("command").and_then(Value::as_str).ok_or("required command string")?;
            if let Some(revision) = args.get("revision") {
                if revision.as_u64() != Some(controller.revision()) { return Err("stale document revision; inspect document before editing".into()); }
            }
            run_command(controller, command, args.get("params").unwrap_or(&json!({})))
        }
        "composecraft_run_script" => {
            let steps = args.get("steps").and_then(Value::as_array).ok_or("required steps array")?;
            if steps.len() > MAX_SCRIPT_STEPS { return Err("too many script steps".into()); }
            if let Some(revision) = args.get("revision") {
                if revision.as_u64() != Some(controller.revision()) { return Err("stale document revision; inspect document before editing".into()); }
            }
            let mut results = Vec::new();
            for (index, step) in steps.iter().enumerate() {
                let command = step.get("command").and_then(Value::as_str).ok_or_else(|| format!("step {index} requires command"))?;
                match run_command(controller, command, step.get("params").unwrap_or(&json!({}))) {
                    Ok(value) => results.push(value),
                    Err(error) => return Err(format!("script stopped at step {index}: {error}; {} preceding steps completed; current revision {}", results.len(), controller.revision())),
                }
            }
            Ok(json!({"results":results,"revision":controller.revision()}))
        }
        _ => Err(format!("unknown ComposeCraft tool: {name}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_rejects_external_file_nodes() {
        let mut controller = Controller::new();
        let result = run_tool(&mut controller, "composecraft_run", &json!({"command":"graph.add","params":{"op":{"kind":"read","filename":"outside.png"}}}));
        assert!(result.unwrap_err().contains("not allowed"));
        assert!(controller.graph().nodes().is_empty());
    }

    #[test]
    fn mcp_blocks_file_and_plugin_commands() {
        let mut controller = Controller::new();
        for command in ["project.load", "project.save", "ofx.add", "render.execute", "graph.import", "graph.scope.execute"] {
            assert!(run_tool(&mut controller, "composecraft_run", &json!({"command":command, "params":{}})).is_err());
        }
        assert!(controller.graph().nodes().is_empty());
    }

    #[test]
    fn mcp_builds_and_inspects_in_memory_graph() {
        let mut controller = Controller::new();
        let value = run_tool(&mut controller, "composecraft_run", &json!({"command":"graph.add","params":{"op":{"kind":"background","rgba":[0.2,0.4,0.6,1.0]}}})).unwrap();
        let id = value["result"]["id"].as_u64().unwrap();
        let node = run_tool(&mut controller, "composecraft_node", &json!({"id":id})).unwrap();
        assert_eq!(node["node"]["id"], id);
    }
}
