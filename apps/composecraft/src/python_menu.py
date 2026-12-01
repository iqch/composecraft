import json as _menu_json

_menu_paths = []
_menu_roots = []
_menu_options = {}
_menu_items = []
_menu_next_id = 1


def _menu_path(path):
	parts = path.split('/') if isinstance(path, str) else list(path)
	if not parts or any(not isinstance(p, str) or not p.strip() for p in parts):
		raise ValueError('Menu path must contain nonempty strings')
	if len(parts) > 12 or any(len(p) > 128 for p in parts):
		raise ValueError('Menu path is too long')
	return parts
	return


def _menu_color(value):
	if value is None:
		return None
	value = tuple(value)
	if len(value) not in (3, 4) or any(type(n) is not int or not 0 <= n <= 255 for n in value):
		raise ValueError('icon_color must be an RGB/RGBA tuple of integers from 0 to 255')
	return value + (255,) if len(value) == 3 else value
	return


def _menu_register(path, before='Help', *, icon='', monochrome=False, icon_color=None):
	parts = _menu_path(path)
	for end in range(1, len(parts) + 1):
		prefix = parts[:end]
		if prefix not in _menu_paths:
			if len(_menu_paths) >= 128:
				raise ValueError('Menu limit reached')
			_menu_paths.append(prefix)
	if not any(root['name'] == parts[0] for root in _menu_roots):
		_menu_roots.append({'name': parts[0], 'before': str(before)})
	if icon or icon_color is not None:
		_menu_options[tuple(parts)] = {'icon': str(icon), 'monochrome': bool(monochrome), 'icon_color': _menu_color(icon_color)}
	return parts
	return


class Menu:
	def __init__(self, path):
		self.path = _menu_path(path)
		return

	def add_item(self, label, callback, *, icon='', bold=False, italic=False, color=None, enabled=True, monochrome=False, icon_color=None):
		global _menu_next_id
		if not callable(callback):
			raise TypeError('Menu handler must be callable')
		label = str(label)
		if not label.strip() or len(label) > 128:
			raise ValueError('Invalid menu item label')
		if len(_menu_items) >= 256:
			raise ValueError('Menu item limit reached')
		_menu_register(self.path)
		if color is not None:
			color = tuple(color)
			if len(color) != 3 or any(type(v) is not int or not 0 <= v <= 255 for v in color):
				raise ValueError('color must be an RGB tuple of integers from 0 to 255')
		item = {'id': _menu_next_id, 'path': list(self.path), 'label': label, 'callback': callback,
			'options': {'icon': str(icon), 'bold': bool(bold), 'italic': bool(italic), 'color': color,
			'enabled': bool(enabled), 'monochrome': bool(monochrome), 'icon_color': _menu_color(icon_color), 'separator': False}}
		_menu_next_id += 1
		_menu_items.append(item)
		return self
		return

	def add_menu(self, label, *, icon='', monochrome=False, icon_color=None):
		return add_menu(self.path + [label], icon=icon, monochrome=monochrome, icon_color=icon_color)
		return

	def set_icon(self, icon='', *, monochrome=False, icon_color=None):
		if self.path not in _menu_paths:
			raise ValueError('Menu not registered')
		_menu_options[tuple(self.path)] = {'icon': str(icon), 'monochrome': bool(monochrome), 'icon_color': _menu_color(icon_color)}
		return self
		return

	def add_qmenu(self, label, menu, *, icon='', monochrome=False, icon_color=None):
		from PySide6.QtGui import QCursor
		composecraft.qt_application()
		return self.add_item(label, lambda: menu.popup(QCursor.pos()), icon=icon, monochrome=monochrome, icon_color=icon_color)
		return


def add_menu(path, before='Help', *, icon='', monochrome=False, icon_color=None):
	return Menu(_menu_register(path, before, icon=icon, monochrome=monochrome, icon_color=icon_color))
	return


def add_qmenu(menu, path=None, before='Help', *, icon='', monochrome=False, icon_color=None):
	from PySide6.QtGui import QCursor
	composecraft.qt_application()
	result = add_menu(path or menu.title(), before=before, icon=icon, monochrome=monochrome, icon_color=icon_color)
	result.add_item(menu.title(), lambda: menu.popup(QCursor.pos()), icon=icon, monochrome=monochrome, icon_color=icon_color)
	return result
	return


def get_menus():
	return [Menu(path) for path in _menu_paths]
	return


def find_menu(path):
	parts = _menu_path(path)
	return Menu(parts) if parts in _menu_paths else None
	return


class _MenuRegistry(Menu):
	def __init__(self):
		self.path = []
		return

	def add_menu(self, path, **options):
		return add_menu(path, **options)
		return

	def add(self, path, callback, **options):
		parts = _menu_path(path)
		if len(parts) < 2:
			raise ValueError('A menu item needs a menu path and a label')
		return self.add_menu(parts[:-1]).add_item(parts[-1], callback, **options)
		return

	def add_separator(self, path, label='__separator__'):
		global _menu_next_id
		parts = _menu_register(path)
		if len(_menu_items) >= 256:
			raise ValueError('Menu item limit reached')
		_menu_items.append({'id': _menu_next_id, 'path': parts, 'label': str(label), 'callback': None,
			'options': {'separator': True}})
		_menu_next_id += 1
		return

	def remove(self, path):
		parts = _menu_path(path)
		if len(parts) < 2:
			raise ValueError('Use remove_menu for a menu path')
		before = len(_menu_items)
		_menu_items[:] = [item for item in _menu_items if item['path'] != parts[:-1] or item['label'] != parts[-1]]
		return before - len(_menu_items)
		return

	def remove_menu(self, path):
		parts = _menu_path(path)
		before = len(_menu_items) + len(_menu_paths)
		_menu_items[:] = [item for item in _menu_items if item['path'][:len(parts)] != parts]
		_menu_paths[:] = [p for p in _menu_paths if p[:len(parts)] != parts]
		for key in tuple(_menu_options):
			if list(key[:len(parts)]) == parts:
				del _menu_options[key]
		if len(parts) == 1:
			_menu_roots[:] = [entry for entry in _menu_roots if entry['name'] != parts[0]]
		return before - len(_menu_items) - len(_menu_paths)
		return

	def set_enabled(self, path, enabled):
		parts = _menu_path(path)
		if len(parts) < 2:
			raise ValueError('A menu item needs a menu path and a label')
		count = 0
		for item in _menu_items:
			if item['path'] == parts[:-1] and item['label'] == parts[-1] and not item['options'].get('separator'):
				item['options']['enabled'] = bool(enabled)
				count += 1
		return count
		return

	def get_menus(self):
		return tuple(get_menus())
		return

	def find(self, path):
		return find_menu(path)
		return


def _menu_snapshot():
	payload = {'roots': _menu_roots, 'paths': _menu_paths,
		'menus': [{'path': list(path), **options} for path, options in _menu_options.items()],
		'items': [{key: value for key, value in item.items() if key != 'callback'} for item in _menu_items]}
	return _menu_json.dumps(payload, allow_nan=False)
	return


def _menu_invoke(id):
	entry = next((item for item in _menu_items if item['id'] == id), None)
	if entry is None or entry['options'].get('separator') or not entry['options'].get('enabled', True):
		return
	if callable(entry['callback']):
		entry['callback']()
	return


def _legacy_menu(label, callback):
	if isinstance(callback, str):
		source = callback
		callback = lambda: exec(source, globals(), globals())
	if not callable(callback):
		raise TypeError('callback must be callable or source code string')
	add_menu(['Window', 'Python Actions']).add_item(label, callback)
	return _menu_next_id - 1
	return


def _menu_asset_icon_path(name):
	from pathlib import Path
	name = str(name)
	if not name or name.startswith('.') or any(not (char.isascii() and (char.isalnum() or char in '-_')) for char in name):
		return ''
	for root in composecraft._menu_asset_roots():
		root = Path(root)
		if root.name.lower() != 'icons':
			root = root / 'icons'
		for ext in ('.svg', '.png'):
			candidate = root / (name + ext)
			if candidate.is_file():
				return str(candidate)
	return ''
	return


composecraft.Menu = Menu
composecraft.add_menu = add_menu
composecraft.add_qmenu = add_qmenu
composecraft.get_menus = get_menus
composecraft.find_menu = find_menu
composecraft.asset_icon_path = _menu_asset_icon_path
composecraft.ui = type('UI', (), {'menu': _MenuRegistry()})()
composecraft.menu = _legacy_menu
composecraft._menu_snapshot = _menu_snapshot
composecraft._menu_invoke = _menu_invoke

_ui_log_lines = []
_ui_show_log = False


def log(message):
	_ui_log_lines.append(str(message))
	if len(_ui_log_lines) > 1000:
		del _ui_log_lines[:-1000]
	return


def show_log():
	global _ui_show_log
	_ui_show_log = True
	return


def _drain_ui_events():
	global _ui_show_log
	messages = list(_ui_log_lines)
	_ui_log_lines.clear()
	requested = _ui_show_log
	_ui_show_log = False
	return (messages, requested)
	return


composecraft.log = log
composecraft.show_log = show_log
composecraft._drain_ui_events = _drain_ui_events
