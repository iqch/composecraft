import copy
import json
import pathlib
import types
import unittest


class FakeHost:
	def __init__(self):
		self.revision = 0
		self.nodes = [{'id': 7, 'name': 'Background', 'description': '', 'disabled': False, 'op': {'kind': 'background', 'rgba': [0.1, 0.2, 0.3, 1.0]}, 'animation': {}, 'inputs': [], 'outputs': []}]
		return

	def execute(self, method, params=None):
		params = params or {}
		if method == 'object.document':
			return {'revision': self.revision, 'settings': {'width': 100, 'height': 100}, 'nodes': copy.deepcopy(self.nodes)}
		if method == 'object.node':
			entry = next(item for item in self.nodes if item['id'] == params['id'])
			return {'revision': self.revision, 'node': copy.deepcopy(entry), 'parameters': copy.deepcopy(entry['op'])}
		if method == 'object.node.set':
			if params['revision'] != self.revision:
				raise RuntimeError('stale revision')
			entry = next(item for item in self.nodes if item['id'] == params['id'])
			if params['field'] == 'name':
				entry['name'] = params['value']
			elif params['field'] == 'disabled':
				entry['disabled'] = params['value']
			elif params['field'] == 'keyframe':
				entry['animation'].setdefault(params['name'], {})[str(params['frame'])] = params['value']
			elif params['field'] == 'parameter':
				entry['op'][params['name']] = params['value']
			self.revision += 1
			return {'revision': self.revision}
		if method == 'graph.add':
			identifier = max(item['id'] for item in self.nodes) + 1
			self.nodes.append({'id': identifier, 'name': params['name'], 'description': '', 'disabled': False, 'op': params['op'], 'animation': {}, 'inputs': [], 'outputs': []})
			self.revision += 1
			return {'id': identifier}
		raise AssertionError(f'Unexpected method: {method}')
		return


class ObjectAPITests(unittest.TestCase):
	def setUp(self):
		self.host = FakeHost()
		self.module = types.SimpleNamespace(execute=self.host.execute)
		self.context = {'composecraft': self.module}
		path = pathlib.Path(__file__).resolve().parents[2] / 'apps' / 'composecraft' / 'src' / 'python_objects.py'
		exec(compile(path.read_text(encoding='utf-8'), str(path), 'exec'), self.context)
		return

	def test_read_edit_refresh(self):
		document = self.module.document()
		node = document.node(7)
		self.assertEqual(node.name, 'Background')
		node.rename('BG')
		self.assertEqual(node.name, 'BG')
		node.set_keyframe('rgba', 24, [0.2, 0.3, 0.4, 1.0])
		self.assertIn('24', node.keyframes('rgba'))
		return

	def test_stale_node_rejected(self):
		document = self.module.document()
		first = document.node(7)
		second = document.node(7)
		first.rename('Live')
		with self.assertRaisesRegex(RuntimeError, 'stale'):
			second.rename('Stale')
		self.assertEqual(self.host.nodes[0]['name'], 'Live')
		return

	def test_document_add(self):
		document = self.module.document()
		node = document.add({'kind': 'background', 'rgba': [1, 0, 0, 1]}, 'Red')
		self.assertEqual(node.name, 'Red')
		self.assertEqual(len(document.nodes), 2)
		return

	def test_qt_callback_without_pyside(self):
		path = pathlib.Path(__file__).resolve().parents[2] / 'apps' / 'composecraft' / 'src' / 'python_qt.py'
		exec(compile(path.read_text(encoding='utf-8'), str(path), 'exec'), self.context)
		values = []
		self.module.qt_callback(values.append)(3)
		self.assertTrue(self.module._qt_tick() is False)
		self.assertEqual(values, [3])
		return


if __name__ == '__main__':
	unittest.main()
