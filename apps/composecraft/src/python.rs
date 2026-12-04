use composecraft_automation::Controller;
use pyo3::prelude::*;
use pyo3::types::PyDict;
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

const OBJECTS: &str = include_str!("python_objects.py");
const QT_BRIDGE: &str = include_str!("python_qt.py");
const MENU_BRIDGE: &str = include_str!("python_menu.py");

#[pyfunction]
fn _menu_asset_roots() -> Vec<String> {
    composecraft_automation::assets::asset_roots().into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}


const BOOTSTRAP: &str = r#"
import contextlib as _contextlib
import code as _code
import importlib.machinery as _machinery
import io as _io
import json as _json
import os as _os
import sys as _sys
import traceback as _traceback
import composecraft as composecraft

# Keep handles alive: os.add_dll_directory registrations are removed when closed.
_native_dll_directory_handles = []
_native_dll_modules = []
_native_dll_diagnostics = {'directories': [], 'python3_dll': None, 'errors': []}

def _register_pyside_dll_directories():
	if _sys.platform != 'win32' or not hasattr(_os, 'add_dll_directory'):
		return
	seen = set()
	python_roots = [getattr(_sys, 'base_prefix', ''), getattr(_sys, 'prefix', '')]
	for entry in _sys.path:
		if not entry:
			continue
		entry = _os.path.normpath(entry)
		name = _os.path.basename(entry).lower()
		if name in ('lib', 'dlls'):
			python_roots.append(_os.path.dirname(entry))
		elif name == 'site-packages' and _os.path.basename(_os.path.dirname(entry)).lower() == 'lib':
			python_roots.append(_os.path.dirname(_os.path.dirname(entry)))
	folders = []
	for root in python_roots:
		if root:
			folders.extend((root, _os.path.join(root, 'DLLs')))
	for package in ('shiboken6', 'PySide6'):
		spec = _machinery.PathFinder.find_spec(package)
		if spec is None or spec.submodule_search_locations is None:
			continue
		for root in spec.submodule_search_locations:
			folders.append(root)
			if package == 'PySide6':
				folders.extend((_os.path.join(root, 'Qt', 'bin'), _os.path.join(root, 'Qt', 'lib')))
	for folder in folders:
		normalized = _os.path.normcase(_os.path.abspath(folder))
		if normalized in seen or not _os.path.isdir(folder):
			continue
		seen.add(normalized)
		try:
			_native_dll_directory_handles.append(_os.add_dll_directory(folder))
			_native_dll_diagnostics['directories'].append(folder)
		except OSError as error:
			_native_dll_diagnostics['errors'].append(f'{folder}: {error}')
	for root in python_roots:
		if not root:
			continue
		candidate = _os.path.abspath(_os.path.join(root, 'python3.dll'))
		if not _os.path.isfile(candidate):
			continue
		try:
			import ctypes as _ctypes
			_native_dll_modules.append(_ctypes.WinDLL(candidate))
			_native_dll_diagnostics['python3_dll'] = candidate
			break
		except OSError as error:
			_native_dll_diagnostics['errors'].append(f'{candidate}: {error}')
	return

_register_pyside_dll_directories()
composecraft.python_dll_diagnostics = _native_dll_diagnostics

def _execute(method, params=None):
	return _json.loads(composecraft._execute_json(method, _json.dumps(params)))

def _metadata(key, value=Ellipsis):
	if value is Ellipsis:
		return _execute('project.metadata.get', {'key': str(key)})
	return _execute('project.metadata.set', {'key': str(key), 'value': value})

def _get_metadata():
	return _execute('project.metadata.get')

def _set_metadata(value):
	serialized = _json.dumps(value, allow_nan=False)
	return _json.loads(composecraft._execute_json('project.metadata.replace', serialized))
	return

def _update_metadata(values):
	data = _get_metadata()
	if not isinstance(data, dict) or not isinstance(values, dict):
		raise TypeError('Metadata update requires dictionaries')
	data.update(values)
	return _set_metadata(data)
	return

def _delete_metadata(key):
	return _execute('project.metadata.delete', {'key': str(key)})['removed']

def _clear_metadata():
	return _execute('project.metadata.clear')['removed']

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
				code = None
			# Run statements outside the SyntaxError handler, so failed imports
			# do not inherit a misleading 'eval' parsing exception.
			if code is None:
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
composecraft.get_metadata = _get_metadata
composecraft.set_metadata = _set_metadata
composecraft.update_metadata = _update_metadata
composecraft.delete_metadata = _delete_metadata
composecraft.clear_metadata = _clear_metadata
composecraft.menu = _menu
composecraft._menu_items = []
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
            module.add_function(wrap_pyfunction!(_menu_asset_roots, &module)?)?;
            py.import("sys")?.getattr("modules")?.set_item("composecraft", &module)?;
            let namespace = PyDict::new(py);
            namespace.set_item("__name__", "__main__")?;
            py.run(CString::new(BOOTSTRAP).expect("static bootstrap").as_c_str(), Some(&namespace), Some(&namespace))?;
            py.run(CString::new(OBJECTS).expect("embedded objects").as_c_str(), Some(&namespace), Some(&namespace))?;
            py.run(CString::new(QT_BRIDGE).expect("embedded Qt bridge").as_c_str(), Some(&namespace), Some(&namespace))?;
            py.run(CString::new(MENU_BRIDGE).expect("embedded menu bridge").as_c_str(), Some(&namespace), Some(&namespace))?;
            Ok(Self { module: module.unbind(), namespace: namespace.unbind() })
        })
    }

    pub fn eval(&self, code: &str) -> PyResult<String> {
        Python::attach(|py| self.module.bind(py).getattr("_repl")?.call1((code,))?.extract())
    }

    pub fn push(&self, line: &str) -> PyResult<(String, bool)> {
        Python::attach(|py| self.module.bind(py).getattr("_console_push")?.call1((line,))?.extract())
    }

    pub fn shutdown_qt(&self) -> PyResult<()> {
        Python::attach(|py| { self.module.bind(py).getattr("_qt_shutdown")?.call0()?; Ok(()) })
    }

    pub fn pump_qt(&self) -> PyResult<bool> {
        Python::attach(|py| self.module.bind(py).getattr("_qt_tick")?.call0()?.extract())
    }

    pub fn reset_console(&self) -> PyResult<()> {
        Python::attach(|py| { self.module.bind(py).getattr("_console_reset")?.call0()?; Ok(()) })
    }

    pub fn drain_ui_events(&self) -> PyResult<(Vec<String>, bool)> {
        Python::attach(|py| self.module.bind(py).getattr("_drain_ui_events")?.call0()?.extract())
    }

    pub fn menu_snapshot(&self) -> PyResult<Value> {
        Python::attach(|py| {
            let raw: String = self.module.bind(py).getattr("_menu_snapshot")?.call0()?.extract()?;
            serde_json::from_str(&raw).map_err(|e| PyRuntimeError::new_err(e.to_string()))
        })
    }

    pub fn run_menu_id(&self, id: u64) -> PyResult<String> {
        self.eval(&format!("composecraft._menu_invoke({id})"))
    }

    pub fn run_setup(&self) -> Result<Vec<String>, String> {
        let mut messages = Vec::new();
        let roots = setup_roots();
        Python::attach(|py| -> PyResult<()> {
            let path = py.import("sys")?.getattr("path")?;
            for root in roots.iter().rev().filter(|root| root.is_dir()) {
                path.call_method1("insert", (0, root.to_string_lossy().as_ref()))?;
            }
            Ok(())
        }).map_err(|error| error.to_string())?;
        for path in unique_setup_files(&roots) {
            let result: Result<(), String> = (|| {
                let code = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
                let source = CString::new(code).map_err(|_| "contains NUL".to_owned())?;
                Python::attach(|py| {
                    let namespace = self.namespace.bind(py);
                    namespace.set_item("__file__", path.to_string_lossy().as_ref())?;
                    py.run(source.as_c_str(), Some(namespace), Some(namespace))
                }).map_err(|error| error.to_string())
            })();
            match result {
                Ok(()) => messages.push(format!("Loaded {}", path.display())),
                Err(error) => messages.push(format!("Startup failed in {}: {error}", path.display())),
            }
        }
        Ok(messages)
    }
}

fn path_identity(path: &Path) -> String {
    let normalized = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let text = normalized.to_string_lossy().into_owned();
    if cfg!(windows) { text.to_lowercase() } else { text }
}

fn dedup_roots(paths: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    paths.into_iter().filter(|path| seen.insert(path_identity(path))).collect()
}

fn unique_setup_files(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    roots.iter().map(|root| root.join("userSetup.py"))
        .filter(|path| path.is_file() && seen.insert(path_identity(path))).collect()
}

fn split_script_roots(value: &std::ffi::OsStr) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for entry in value.to_string_lossy().split(';') {
        let entry = entry.trim().trim_matches('"');
        if entry.is_empty() { continue; }
        let path = PathBuf::from(entry);
        if !roots.contains(&path) { roots.push(path); }
    }
    dedup_roots(roots)
}

fn setup_roots() -> Vec<PathBuf> {
    let mut roots = std::env::var_os("COMPOSECRAFT_SCRIPTS_DIR")
        .map(|value| split_script_roots(&value)).unwrap_or_default();
    let mut fallback = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() { fallback.push(dir.join("scripts").join("python")); }
    }
    fallback.push(PathBuf::from("scripts/python"));
    roots.extend(fallback);
    dedup_roots(roots)
}

#[cfg(test)]
mod script_roots_tests {
    use super::*;

    #[test]
    fn semicolon_paths_trim_quotes_deduplicate_and_keep_priority() {
        let roots = split_script_roots(std::ffi::OsStr::new(r#" C:\first ; "D:\second" ; ; C:\first "#));
        assert_eq!(roots, vec![PathBuf::from(r"C:\first"), PathBuf::from(r"D:\second")]);
    }

    #[test]
    fn startup_files_execute_in_root_order_once() {
        let base = std::env::temp_dir().join(format!("cc-python-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let first = base.join("first");
        let second = base.join("second");
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        std::fs::write(first.join("userSetup.py"), "pass").unwrap();
        std::fs::write(second.join("userSetup.py"), "pass").unwrap();
        let files = unique_setup_files(&[first.clone(), second.clone(), first.join("."), second]);
        assert_eq!(files, vec![first.join("userSetup.py"), base.join("second/userSetup.py")]);
        std::fs::remove_dir_all(base).unwrap();
    }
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
