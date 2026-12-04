import copy as _copy


def _object_request(method, **params):
	result = composecraft.execute(method, params)
	return result
	return


class Node:
	def __init__(self, project, data, revision):
		self._project = project
		self._data = _copy.deepcopy(data)
		self._revision = revision
		return

	@property
	def id(self):
		return self._data['id']
		return

	@property
	def name(self):
		return self._data['name']
		return

	@property
	def revision(self):
		return self._revision
		return

	@property
	def disabled(self):
		return self._data['disabled']
		return

	@property
	def kind(self):
		return self._data['op']['kind']
		return

	@property
	def inputs(self):
		return _copy.deepcopy(self._data['inputs'])
		return

	@property
	def op(self):
		return _copy.deepcopy(self._data['op'])
		return

	@property
	def animation(self):
		return _copy.deepcopy(self._data.get('animation', {}))
		return

	def refresh(self, frame=None):
		params = {'id': self.id, 'scope': self._project._scope}
		if frame is not None:
			params['frame'] = int(frame)
		data = _object_request('object.node', **params)
		self._data = data['node']
		self._revision = data['revision']
		return self
		return

	def parameters(self, frame=None):
		params = {'id': self.id, 'scope': self._project._scope}
		if frame is not None:
			params['frame'] = int(frame)
		result = _object_request('object.node', **params)['parameters']
		return result
		return

	def keyframes(self, name=None):
		value = self.animation
		result = value if name is None else value.get(str(name), {})
		return result
		return

	def _set(self, field, value, **params):
		result = _object_request('object.node.set', id=self.id, scope=self._project._scope, revision=self._revision, field=field, value=value, **params)
		self.refresh()
		if self._revision != result['revision']:
			raise RuntimeError('Document changed during object update')
		return

	def rename(self, name):
		self._set('name', str(name))
		return

	def set_disabled(self, disabled):
		if type(disabled) is not bool:
			raise TypeError('disabled must be a bool')
		self._set('disabled', disabled)
		return

	def set_parameter(self, name, value, frame=None):
		params = {'name': str(name)}
		if frame is not None:
			params['frame'] = int(frame)
		self._set('parameter', value, **params)
		return

	def set_keyframe(self, name, frame, value):
		self._set('keyframe', value, name=str(name), frame=int(frame))
		return

	def __repr__(self):
		return f'<ComposeCraft Node {self.id}: {self.name!r} ({self.kind})>'
		return


class Document:
	def __init__(self, snapshot=None, scope=None):
		self._scope = list(scope or [])
		self._snapshot = snapshot if snapshot is not None else _object_request('object.document', scope=self._scope)
		return

	@property
	def revision(self):
		return self._snapshot['revision']
		return

	@property
	def settings(self):
		return _copy.deepcopy(self._snapshot['settings'])
		return

	@property
	def metadata(self):
		value = self._snapshot['metadata']
		return _copy.deepcopy({} if value is None else value)
		return

	@property
	def user_metadata(self):
		return self.metadata
		return

	def get_metadata(self, key=None, default=None):
		values = self.metadata
		return values if key is None else values.get(str(key), default)
		return

	def set_metadata(self, value):
		if self._scope:
			raise ValueError('Document metadata belongs to the root document')
		composecraft.set_metadata(value)
		self.refresh()
		return

	def update_metadata(self, values):
		if self._scope:
			raise ValueError('Document metadata belongs to the root document')
		if not isinstance(values, dict):
			raise TypeError('metadata must be a dict')
		composecraft.update_metadata(values)
		self.refresh()
		return

	def set_metadata_value(self, key, value):
		if self._scope:
			raise ValueError('Document metadata belongs to the root document')
		composecraft.metadata(str(key), value)
		self.refresh()
		return

	def delete_metadata(self, key):
		if self._scope:
			raise ValueError('Document metadata belongs to the root document')
		removed = composecraft.delete_metadata(key)
		self.refresh()
		return removed
		return

	def clear_metadata(self):
		if self._scope:
			raise ValueError('Document metadata belongs to the root document')
		composecraft.clear_metadata()
		self.refresh()
		return

	@property
	def nodes(self):
		return [Node(self, entry, self.revision) for entry in self._snapshot['nodes']]
		return

	def node(self, identifier):
		for node in self.nodes:
			if node.id == int(identifier):
				return node
				return
		raise KeyError(f'No ComposeCraft node with ID {identifier}')
		return

	def refresh(self):
		self._snapshot = _object_request('object.document', scope=self._scope)
		return self
		return

	def scope(self, path):
		result = Document(scope=self._scope + [int(part) for part in path])
		return result
		return

	def _edit(self, command, params):
		if self._scope:
			result = composecraft.execute('graph.scope.execute', {'path': self._scope, 'method': command, 'params': params})
		else:
			result = composecraft.execute(command, params)
		self.refresh()
		return result
		return

	def add(self, op, name='Node'):
		response = self._edit('graph.add', {'op': _copy.deepcopy(op), 'name': str(name)})
		return self.node(response['id'])
		return

	def connect(self, source, target, input=0, output=0):
		self._edit('graph.connect', {'from': int(source), 'to': int(target), 'input': int(input), 'output': int(output)})
		return

	def remove(self, identifier):
		self._edit('graph.remove', {'id': int(identifier)})
		return

	def undo(self):
		if self._scope:
			raise ValueError('Undo applies to the whole document; call undo on the root document')
		composecraft.execute('project.undo')
		self.refresh()
		return

	def redo(self):
		if self._scope:
			raise ValueError('Redo applies to the whole document; call redo on the root document')
		composecraft.execute('project.redo')
		self.refresh()
		return

	def ui_state(self):
		return _copy.deepcopy(composecraft.execute('project.ui.get'))
		return

	def __repr__(self):
		return f'<ComposeCraft Document revision={self.revision} nodes={len(self._snapshot["nodes"])}>'
		return


def _document():
	result = Document()
	return result
	return


def _nodes():
	result = _document().nodes
	return result
	return


def _node(identifier):
	result = _document().node(identifier)
	return result
	return


composecraft.Document = Document
composecraft.Node = Node
composecraft.document = _document
composecraft.nodes = _nodes
composecraft.node = _node
