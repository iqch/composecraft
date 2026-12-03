use crate::Controller;
use getrandom::fill;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const MAX_LINE_BYTES: u64 = 128 * 1024;
const MAX_CONNECTIONS: usize = 8;
const POLL_DELAY: Duration = Duration::from_millis(30);
const SOCKET_TIMEOUT: Duration = Duration::from_millis(300);

pub struct RemoteServer {
    enabled: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    address: SocketAddr,
    token: String,
}

impl RemoteServer {
    pub fn start(controller: Arc<Mutex<Controller>>, port: u16, token: Option<String>) -> Result<Self, String> {
        let token = match token {
            Some(value) if value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()) => value,
            Some(_) => return Err("control token must contain exactly 64 hexadecimal characters".into()),
            None => generate_token()?,
        };
        let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|error| format!("cannot bind local control port {port}: {error}"))?;
        listener.set_nonblocking(true).map_err(|error| error.to_string())?;
        let address = listener.local_addr().map_err(|error| error.to_string())?;
        let enabled = Arc::new(AtomicBool::new(true));
        let active = Arc::clone(&enabled);
        let connections = Arc::new(AtomicUsize::new(0));
        let worker_token = token.clone();
        let worker = thread::spawn(move || {
            while active.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        if connections.fetch_add(1, Ordering::AcqRel) >= MAX_CONNECTIONS {
                            connections.fetch_sub(1, Ordering::AcqRel);
                            continue;
                        }
                        let controller = Arc::clone(&controller);
                        let active = Arc::clone(&active);
                        let connections = Arc::clone(&connections);
                        let expected_token = worker_token.clone();
                        thread::spawn(move || {
                            handle_connection(stream, controller, active, &expected_token);
                            connections.fetch_sub(1, Ordering::AcqRel);
                        });
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => thread::sleep(POLL_DELAY),
                    Err(_) => thread::sleep(POLL_DELAY),
                }
            }
        });
        Ok(Self { enabled, worker: Some(worker), address, token })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn stop(&mut self) {
        self.enabled.store(false, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn generate_token() -> Result<String, String> {
    let mut random = [0_u8; 32];
    fill(&mut random).map_err(|error| format!("token generation failed: {error}"))?;
    let mut value = String::with_capacity(64);
    for byte in random {
        write!(&mut value, "{byte:02x}").map_err(|error| error.to_string())?;
    }
    Ok(value)
}

fn handle_connection(mut stream: TcpStream, controller: Arc<Mutex<Controller>>, enabled: Arc<AtomicBool>, expected_token: &str) {
    let _ = stream.set_read_timeout(Some(SOCKET_TIMEOUT));
    let _ = stream.set_write_timeout(Some(SOCKET_TIMEOUT));
    let reader_stream = match stream.try_clone() {
        Ok(stream) => stream,
        Err(_) => return,
    };
    let mut reader = BufReader::new(reader_stream);
    let mut authorized = false;
    while enabled.load(Ordering::Acquire) {
        let mut bytes = Vec::new();
        let read = reader.by_ref().take(MAX_LINE_BYTES + 1).read_until(b'\n', &mut bytes);
        match read {
            Ok(0) => break,
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut || error.kind() == std::io::ErrorKind::WouldBlock => continue,
            Err(_) => break,
            Ok(_) if bytes.len() as u64 > MAX_LINE_BYTES => break,
            Ok(_) => {}
        }
        let request: Value = match serde_json::from_slice(&bytes) {
            Ok(request) => request,
            Err(_) => break,
        };
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        if !authorized {
            let valid = request.get("method").and_then(Value::as_str) == Some("auth") && request.get("params").and_then(|params| params.get("token")).and_then(Value::as_str).is_some_and(|provided| token_matches(provided, expected_token));
            if !valid {
                let _ = writeln!(stream, "{}", json!({"id": id, "error": {"message": "authentication required"}}));
                break;
            }
            authorized = true;
            if writeln!(stream, "{}", json!({"id": id, "result": {"authenticated": true, "protocol": "composecraft-jsonl-v1"}})).is_err() { break; }
            continue;
        }
        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        let response = if !remoting_method_allowed(method, request.get("params").unwrap_or(&Value::Null)) {
            json!({"id": id, "error": {"message": "method not permitted over remote control"}}).to_string()
        } else {
            match controller.lock() {
                Ok(mut state) => state.handle_line(&String::from_utf8_lossy(&bytes)),
                Err(_) => json!({"id": id, "error": {"message": "controller unavailable"}}).to_string(),
            }
        };
        if writeln!(stream, "{response}").is_err() { break; }
    }
}

fn token_matches(provided: &str, expected: &str) -> bool {
    if provided.len() != expected.len() { return false; }
    let mut difference = 0_u8;
    for (left, right) in provided.bytes().zip(expected.bytes()) { difference |= left ^ right; }
    difference == 0
}

fn remoting_method_allowed(method: &str, params: &Value) -> bool {
    match method {
        "engine.commands" | "document.inspect" | "project.settings" | "graph.export" | "render.jobs" | "graph.reset" | "graph.demo" | "graph.remove" | "graph.rename" | "graph.style" | "graph.connect" | "graph.disconnect" | "graph.splice" | "graph.insert_after" | "graph.detach" | "graph.duplicate" | "graph.bypass" | "project.ui.get" => true,
        "graph.add" | "graph.add_after" | "graph.set_op" => !matches!(params.get("op").and_then(|op| op.get("kind")).and_then(Value::as_str), Some("read" | "write" | "image_input" | "ofx")),
        _ => false,
    }
}

impl Drop for RemoteServer {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};

    #[test]
    fn local_control_requires_authentication() {
        let controller = Arc::new(Mutex::new(Controller::new()));
        let mut server = RemoteServer::start(controller, 0, Some("a".repeat(64))).unwrap();
        let mut stream = TcpStream::connect(server.address()).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        writeln!(stream, "{}", json!({"id":1,"method":"document.inspect"})).unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        assert!(line.contains("authentication required"));
        server.stop();
    }

    #[test]
    fn remote_commands_cannot_load_native_openfx_plugins() {
        let parameters = json!({"op":{"kind":"ofx","plugin_identifier":"unsafe","plugin_path":"C:\\untrusted.ofx","inputs":1}});
        assert!(!remoting_method_allowed("graph.add", &parameters));
        assert!(!remoting_method_allowed("graph.add_after", &parameters));
        assert!(!remoting_method_allowed("graph.set_op", &parameters));
        assert!(!remoting_method_allowed("ofx.add", &json!({})));
        assert!(!remoting_method_allowed("ofx.describe", &json!({})));
    }

    #[test]
    fn authenticated_client_can_query_and_edit_graph() {
        let controller = Arc::new(Mutex::new(Controller::new()));
        let mut server = RemoteServer::start(controller, 0, Some("f".repeat(64))).unwrap();
        let mut stream = TcpStream::connect(server.address()).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        writeln!(stream, "{}", json!({"id":1,"method":"auth","params":{"token":"f".repeat(64)}})).unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.contains("authenticated"));
        writeln!(stream, "{}", json!({"id":2,"method":"graph.demo"})).unwrap();
        line.clear();
        reader.read_line(&mut line).unwrap();
        assert!(line.contains("node_count"));
        server.stop();
    }
}

#[cfg(test)]
mod listener_error_tests {
    use super::*;

    #[test]
    fn occupied_port_returns_a_descriptive_error_without_panicking() {
        let occupied = TcpListener::bind(("127.0.0.1", 0)).expect("reserve local TCP port");
        let port = occupied.local_addr().expect("port").port();
        let controller = Arc::new(Mutex::new(Controller::new()));
        let result = RemoteServer::start(controller, port, None);
        assert!(result.is_err(), "listener must not bind the already-reserved port");
        let error = result.err().expect("bind error");
        assert!(error.contains("cannot bind local control port"));
        assert!(error.contains(&port.to_string()));
    }
}
