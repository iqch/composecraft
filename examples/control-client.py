import json
import os
import socket

port = int(os.environ.get("COMPOSECRAFT_CONTROL_PORT", "50495"))
token = os.environ["COMPOSECRAFT_CONTROL_TOKEN"]

with socket.create_connection(("127.0.0.1", port), timeout=3) as connection:
	connection.settimeout(3)
	with connection.makefile("rwb") as channel:
		for message in (
			{"id": 1, "method": "auth", "params": {"token": token}},
			{"id": 2, "method": "document.inspect"},
			{"id": 3, "method": "graph.demo"},
			{"id": 4, "method": "document.inspect"},
		):
			channel.write((json.dumps(message) + "\n").encode("utf-8"))
			channel.flush()
			print(channel.readline().decode("utf-8").rstrip())
