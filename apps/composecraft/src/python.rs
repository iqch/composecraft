use composecraft_automation::Controller;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};
use pyo3::exceptions::PyRuntimeError;
use serde_json::Value;
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

static CONTROLLER: OnceLock<Arc<Mutex<Controller>>> = OnceLock::new();

pub fn install_controller(controller: Arc<Mutex<Controller>>) {
    let _ = CONTROLLER.set(controller);
}

#[pyfunction]
fn _execute_json(method: &str, params_json: &str) -> PyResult<String> {
    let params: Value = serde_json::from_str(params_json).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
    let controller = CONTROLLER.get().ok_or_else(|| PyRuntimeError::new_err("ComposeCraft controller is not installed"))?;
    let mut locked = controller.lock().map_err(|_| PyRuntimeError::new_err("ComposeCraft controller lock poisoned"))?;
    let value = locked.execute(method, &params).map_err(PyRuntimeError::new_err)?;
    serde_json::to_string(&value).map_err(|e| PyRuntimeError::new_err(e.to_string()))
}

const BOOTSTRAP: &str = r#"
import contextlib as _contextlib
import code as _code
import io as _io
import json as _json
import sys as _sys
import traceback as _traceback
import composecraft as composecraft

def _execute(method, params=None):
	return _json.loads(composecraft._execute_json(method, _json.dumps(params)))

def _metadata(key, value=Ellipsis):
	if value is Ellipsis:
		return composecraft._metadata.get(str(key))
	composecraft._metadata[str(key)] = value
	return value

def _menu(label, callback):
	if not callable(callback) and not isinstance(callback, str):
		raise TypeError('callback must be callable or source code string')
	composecraft._menu_items.append((str(label), callback))
	return len(composecraft._menu_items) - 1

def _repl(source):
	buffer = _io.StringIO()
	with _contextlib.redirect_stdout(buffer), _contextlib.redirect_stderr(buffer):
		try:
			try:
				code = compile(source, '<ComposeCraft Console>', 'eval')
			except SyntaxError:
				exec(compile(source, '<ComposeCraft Console>', 'exec'), globals(), globals())
			else:
				result = eval(code, globals(), globals())
				if result is not None:
					print(repr(result))
		except Exception:
			_traceback.print_exc()
	return buffer.getvalue()

_console = _code.InteractiveConsole(locals=globals(), filename='<ComposeCraft Python Console>')

def _console_push(line):
	output = _io.StringIO()
	with _contextlib.redirect_stdout(output), _contextlib.redirect_stderr(output):
		more = _console.push(line)
	return (output.getvalue(), more)

def _console_reset():
	_console.resetbuffer()

def _run_menu(index):
	label, callback = composecraft._menu_items[index]
	if isinstance(callback, str):
		return _repl(callback)
	return _repl('_composecraft_callback()') if _call_menu_callback(callback) else ''

def _call_menu_callback(callback):
	globals()['_composecraft_callback'] = callback
	return True

composecraft.execute = _execute
composecraft.metadata = _metadata
composecraft.menu = _menu
composecraft._menu_items = []
composecraft._metadata = {}
composecraft._repl = _repl
composecraft._console_push = _console_push
composecraft._console_reset = _console_reset
composecraft._run_menu = _run_menu
"#;

pub struct PythonHost {
    module: Py<PyModule>,
    namespace: Py<PyDict>,
}

impl PythonHost {
    pub fn new() -> PyResult<Self> {
        Python::attach(|py| {
            let module = PyModule::new(py, "composecraft")?;
            module.add_function(wrap_pyfunction!(_execute_json, &module)?)?;
            py.import("sys")?.getattr("modules")?.set_item("composecraft", &module)?;
            let namespace = PyDict::new(py);
            namespace.set_item("__name__", "__main__")?;
            py.run(CString::new(BOOTSTRAP).expect("static bootstrap").as_c_str(), Some(&namespace), Some(&namespace))?;
            Ok(Self { module: module.unbind(), namespace: namespace.unbind() })
        })
    }

    pub fn eval(&self, code: &str) -> PyResult<String> {
        Python::attach(|py| self.module.bind(py).getattr("_repl")?.call1((code,))?.extract())
    }

    pub fn push(&self, line: &str) -> PyResult<(String, bool)> {
        Python::attach(|py| self.module.bind(py).getattr("_console_push")?.call1((line,))?.extract())
    }

    pub fn reset_console(&self) -> PyResult<()> {
        Python::attach(|py| { self.module.bind(py).getattr("_console_reset")?.call0()?; Ok(()) })
    }

    pub fn menu_names(&self) -> PyResult<Vec<String>> {
        Python::attach(|py| {
            let module = self.module.bind(py);
            let binding = module.getattr("_menu_items")?;
            let items = binding.cast::<PyList>()?;
            let mut names = Vec::new();
            for item in items.iter() {
                let pair = item.cast::<PyTuple>()?;
                names.push(pair.get_item(0)?.extract::<String>()?);
            }
            Ok(names)
        })
    }

    pub fn run_menu(&self, index: usize) -> PyResult<String> {
        Python::attach(|py| self.module.bind(py).getattr("_run_menu")?.call1((index,))?.extract())
    }

    pub fn run_setup(&self) -> Result<Vec<String>, String> {
        let mut messages = Vec::new();
        let candidates = setup_candidates();
        for path in candidates {
            if !path.is_file() { continue; }
            let code = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let source = CString::new(code).map_err(|_| format!("{}: contains NUL", path.display()))?;
            let script_dir = path.parent().unwrap_or_else(|| Path::new(".")).to_string_lossy().to_string();
            let result: PyResult<()> = Python::attach(|py| {
                py.import("sys")?.getattr("path")?.call_method1("insert", (0, script_dir))?;
                py.run(source.as_c_str(), Some(self.namespace.bind(py)), Some(self.namespace.bind(py)))
            });
            match result {
                Ok(_) => messages.push(format!("Loaded {}", path.display())),
                Err(e) => messages.push(format!("Startup failed in {}: {e}", path.display())),
            }
            break;
        }
        Ok(messages)
    }
}

fn setup_candidates() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = std::env::var_os("COMPOSECRAFT_SCRIPTS_DIR") { roots.push(PathBuf::from(dir)); }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() { roots.push(dir.join("scripts").join("python")); }
    }
    roots.push(PathBuf::from("scripts/python"));
    roots.into_iter().map(|path| path.join("userSetup.py")).collect()
}

pub fn run_file(file: &str) -> Result<(), Box<dyn std::error::Error>> {
    install_controller(Arc::new(Mutex::new(Controller::new())));
    let host = PythonHost::new()?;
    for message in host.run_setup().map_err(std::io::Error::other)? { eprintln!("{message}"); }
    let source = std::fs::read_to_string(Path::new(file))?;
    let output = host.eval(&source)?;
    print!("{output}");
    Ok(())
}
