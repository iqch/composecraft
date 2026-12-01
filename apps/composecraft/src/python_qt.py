import asyncio as _asyncio
import os as _os
import sys as _sys
import threading as _threading
import traceback as _traceback
import time as _time

_qt_app = None
_qt_callbacks = []
_qt_busy = False
_qt_owner_thread = _threading.get_ident()
_qt_window_filter = None
_qt_windows = {}
_qt_loop = None
_qt_tasks = set()
_qt_last_native_pump = 0.0


def _require_qt_thread():
	if _threading.get_ident() != _qt_owner_thread:
		raise RuntimeError('ComposeCraft Qt integration must run on the GUI thread')
	return


def qt_application():
	global _qt_app
	_require_qt_thread()
	if _qt_app is None:
		import PySide6
		from PySide6.QtCore import QCoreApplication
		from PySide6.QtWidgets import QApplication
		plugins = _os.path.join(_os.path.dirname(PySide6.__file__), 'plugins')
		if _os.path.isdir(plugins):
			QCoreApplication.addLibraryPath(plugins)
		instance = QApplication.instance()
		if instance is not None and not isinstance(instance, QApplication):
			raise RuntimeError('An incompatible QCoreApplication is already running')
		_qt_app = instance if instance is not None else QApplication(['ComposeCraft'])
		_qt_app.setQuitOnLastWindowClosed(False)
	return _qt_app
	return


def qt_callback(callback):
	if not callable(callback):
		raise TypeError('qt_callback requires a callable')
	_require_qt_thread()
	def enqueue(*args, **kwargs):
		if len(_qt_callbacks) >= 512:
			raise RuntimeError('ComposeCraft Qt callback queue is full')
		_qt_callbacks.append((callback, args, kwargs))
		return
	return enqueue
	return


def _task_finished(task):
	_qt_tasks.discard(task)
	if not task.cancelled() and task.exception() is not None:
		print(''.join(_traceback.format_exception(task.exception())), file=_sys.stderr)
	return


def run(coroutine):
	global _qt_loop
	_require_qt_thread()
	if not _asyncio.iscoroutine(coroutine):
		raise TypeError('run expects a coroutine')
	if _qt_loop is None:
		_qt_loop = _asyncio.new_event_loop()
	task = _qt_loop.create_task(coroutine)
	_qt_tasks.add(task)
	task.add_done_callback(_task_finished)
	return task
	return


def _win32_window_id():
	if _sys.platform != 'win32':
		raise NotImplementedError('Native window ownership is Windows-only')
	import ctypes
	from ctypes import wintypes
	u32 = ctypes.WinDLL('user32', use_last_error=True)
	u32.GetWindowThreadProcessId.argtypes = (wintypes.HWND, ctypes.POINTER(wintypes.DWORD))
	u32.GetWindowThreadProcessId.restype = wintypes.DWORD
	u32.IsWindowVisible.argtypes = (wintypes.HWND,)
	u32.IsWindowVisible.restype = wintypes.BOOL
	u32.GetWindowTextLengthW.argtypes = (wintypes.HWND,)
	u32.GetWindowTextLengthW.restype = ctypes.c_int
	u32.GetWindowTextW.argtypes = (wintypes.HWND, wintypes.LPWSTR, ctypes.c_int)
	u32.GetWindowTextW.restype = ctypes.c_int
	u32.GetClassNameW.argtypes = (wintypes.HWND, wintypes.LPWSTR, ctypes.c_int)
	u32.GetClassNameW.restype = ctypes.c_int
	matches = []
	visitor_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
	@visitor_type
	def visitor(hwnd, _):
		pid = wintypes.DWORD()
		if u32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid)) and pid.value == _os.getpid() and u32.IsWindowVisible(hwnd):
			length = u32.GetWindowTextLengthW(hwnd)
			if 0 < length < 1024:
				title = ctypes.create_unicode_buffer(length + 1)
				u32.GetWindowTextW(hwnd, title, length + 1)
				cls = ctypes.create_unicode_buffer(256)
				u32.GetClassNameW(hwnd, cls, 256)
				if 'composecraft' in title.value.lower() and not cls.value.lower().startswith('qt'):
					matches.append((int(hwnd), title.value))
		return True
		return
	u32.EnumWindows.argtypes = (visitor_type, wintypes.LPARAM)
	u32.EnumWindows.restype = wintypes.BOOL
	u32.EnumWindows(visitor, 0)
	if not matches:
		raise RuntimeError('ComposeCraft native main window not found')
	return next((hwnd for hwnd, title in matches if title.lower() == 'composecraft'), matches[0][0])
	return


def _win32_native_owner(hwnd, owner, *, expected_owner=None, allow_missing=False):
	import ctypes
	from ctypes import wintypes
	u32 = ctypes.WinDLL('user32', use_last_error=True)
	u32.GetWindowThreadProcessId.argtypes = (wintypes.HWND, ctypes.POINTER(wintypes.DWORD))
	u32.GetWindowThreadProcessId.restype = wintypes.DWORD
	def same_process(win):
		pid = wintypes.DWORD()
		return bool(win and u32.GetWindowThreadProcessId(win, ctypes.byref(pid)) and pid.value == _os.getpid())
		return
	if not same_process(hwnd) or (owner and not same_process(owner)):
		if allow_missing:
			return None
		raise ValueError('Expected windows belonging to the ComposeCraft process')
	u32.GetWindow.argtypes = (wintypes.HWND, ctypes.c_uint)
	u32.GetWindow.restype = wintypes.HWND
	current = int(u32.GetWindow(hwnd, 4) or 0)
	if current == owner or (expected_owner is not None and current != expected_owner):
		return current
	setter = u32.SetWindowLongPtrW if ctypes.sizeof(ctypes.c_void_p) == 8 else u32.SetWindowLongW
	setter.argtypes = (wintypes.HWND, ctypes.c_int, ctypes.c_ssize_t)
	setter.restype = ctypes.c_ssize_t
	ctypes.set_last_error(0)
	previous = int(setter(hwnd, -8, owner))
	error = ctypes.get_last_error()
	if previous == 0 and error:
		if allow_missing and error == 1400:
			return None
		raise ctypes.WinError(error)
	return previous
	return


def _existing_window_id(widget):
	if not widget.isWindow() or widget.windowHandle() is None:
		return 0
	return int(widget.effectiveWinId() or 0)
	return


def _track_external_window(widget, owner):
	global _qt_window_filter
	from PySide6.QtCore import QObject, QEvent
	if _qt_window_filter is None:
		class _OwnerFilter(QObject):
			def eventFilter(self, watched, event):
				if event.type() == QEvent.Type.Hide and event.spontaneous():
					return False
				if event.type() in (QEvent.Type.Hide, QEvent.Type.Close):
					entry = _qt_windows.get(id(watched))
					if entry is not None:
						try:
							hwnd = _existing_window_id(watched)
							if hwnd:
								_win32_native_owner(hwnd, 0, expected_owner=entry[1], allow_missing=True)
							if event.type() == QEvent.Type.Close:
								_qt_windows.pop(id(watched), None)
						except (OSError, RuntimeError) as error:
							print(f'Cannot detach Qt tool window: {error}', file=_sys.stderr)
				return False
				return
		_qt_window_filter = _OwnerFilter(qt_application())
	key = id(widget)
	if key not in _qt_windows:
		widget.installEventFilter(_qt_window_filter)
		widget.destroyed.connect(lambda *_: _qt_windows.pop(key, None))
	_qt_windows[key] = (widget, owner)
	return


def _sync_external_windows():
	if not _qt_windows:
		return
	from shiboken6 import isValid
	for key, (widget, owner) in tuple(_qt_windows.items()):
		if not isValid(widget):
			_qt_windows.pop(key, None)
		elif widget.isVisible():
			hwnd = _existing_window_id(widget)
			if hwnd:
				_win32_native_owner(hwnd, owner, allow_missing=True)
	return


def parent_external_window_to_main(window):
	_require_qt_thread()
	if _sys.platform != 'win32':
		raise NotImplementedError('Native Qt window ownership is Windows-only')
	from PySide6.QtWidgets import QWidget, QApplication
	import ctypes
	from ctypes import wintypes
	widget = window if isinstance(window, QWidget) else None
	if widget is not None and not widget.isWindow():
		raise ValueError('Expected an independent top-level QWidget')
	hwnd = int(widget.winId()) if widget is not None else int(window)
	owner = _win32_window_id()
	if hwnd == owner or not hwnd:
		raise ValueError('Expected a separate top-level window')
	u32 = ctypes.WinDLL('user32', use_last_error=True)
	getter = u32.GetWindowLongPtrW if ctypes.sizeof(ctypes.c_void_p) == 8 else u32.GetWindowLongW
	getter.argtypes = (wintypes.HWND, ctypes.c_int)
	getter.restype = ctypes.c_ssize_t
	if getter(hwnd, -16) & 0x40000000:
		raise ValueError('Expected a top-level window, not a child widget')
	_win32_native_owner(hwnd, owner)
	if widget is None and 'PySide6.QtWidgets' in _sys.modules:
		widget = next((item for item in QApplication.topLevelWidgets() if _existing_window_id(item) == hwnd), None)
	if widget is not None:
		_track_external_window(widget, owner)
	return


def _qt_tick():
	global _qt_busy, _qt_last_native_pump
	_require_qt_thread()
	if _qt_busy:
		return bool(_qt_app or _qt_callbacks or _qt_tasks)
	_qt_busy = True
	try:
		pending, _qt_callbacks[:] = _qt_callbacks[:], []
		for callback, args, kwargs in pending:
			try:
				value = callback(*args, **kwargs)
				if _asyncio.iscoroutine(value):
					run(value)
			except BaseException:
				_traceback.print_exc()
		if _qt_loop is not None and not _qt_loop.is_running():
			_qt_loop.call_soon(_qt_loop.stop)
			_qt_loop.run_forever()
		if _qt_app is not None:
			from PySide6.QtCore import QCoreApplication, QEvent, QEventLoop
			if _sys.platform == 'win32':
				enabled = _os.getenv('COMPOSECRAFT_QT_NATIVE_EVENTS', '0').lower() in ('1', 'yes', 'true', 'on')
				now = _time.monotonic()
				if enabled and _qt_windows and now - _qt_last_native_pump >= 0.05:
					_qt_last_native_pump = now
					_qt_app.processEvents(QEventLoop.ProcessEventsFlag.AllEvents, 1)
				QCoreApplication.sendPostedEvents(None, 0)
			else:
				_qt_app.processEvents(QEventLoop.ProcessEventsFlag.AllEvents, 2)
			QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
			if _sys.platform == 'win32':
				_sync_external_windows()
	finally:
		_qt_busy = False
	return bool(_qt_app or _qt_callbacks or _qt_tasks)
	return


def _qt_shutdown():
	global _qt_loop
	_require_qt_thread()
	for widget, owner in tuple(_qt_windows.values()):
		try:
			if _sys.platform == 'win32':
				hwnd = _existing_window_id(widget)
				if hwnd:
					_win32_native_owner(hwnd, 0, expected_owner=owner, allow_missing=True)
		except (OSError, RuntimeError):
			_traceback.print_exc()
	_qt_windows.clear()
	if _qt_loop is not None:
		for task in tuple(_qt_tasks):
			task.cancel()
		_qt_loop.run_until_complete(_asyncio.gather(*tuple(_qt_tasks), return_exceptions=True)) if _qt_tasks else None
		_qt_loop.close()
		_qt_loop = None
	return


composecraft.qt_application = qt_application
composecraft.qt_callback = qt_callback
composecraft.parent_external_window_to_main = parent_external_window_to_main
composecraft.run = run
composecraft._qt_tick = _qt_tick
composecraft._qt_shutdown = _qt_shutdown
