# Agent and local control protocol

## Shared command dispatcher

`composecraft-automation::Controller` owns the graph and project settings. GUI, Python and CLI call its `execute(method, params)` implementation; the socket listener forwards allowed JSON-lines requests to the same controller. Python executes through `legacy execute entry point`. A GUI action and a script command should produce identical document mutations.

## Headless stdin transport

Run `composecraft agent` or `scripts\build\build.cmd agent`. Each input line is one JSON object. A response echoes `id` and includes `result` or `error`:

```json
{"id":1,"method":"graph.demo"}
{"id":2,"method":"document.inspect"}
```

This transport has no per-request authentication because it is the local process's stdin. It is not an MCP endpoint.

## Available commands

| Category | Commands |
|---|---|
| Discover | `engine.commands`, `engine.execute`, `document.inspect` |
| Project | `project.settings`, `project.configure`, `project.save`, `project.load` |
| Graph | `graph.reset`, `graph.demo`, `graph.add`, `graph.remove`, `graph.set_op`, `graph.rename`, `graph.connect`, `graph.disconnect`, `graph.export`, `graph.import` |
| Rendering | `render.pixel`, `render.inspect`, `render.enqueue`, `render.jobs`, `render.start`, `render.execute` |

`render.enqueue` receives `{"write":NODE_ID}` and validates a Write node, filename, frame range and increment. `render.start` queues work on a worker thread and returns immediately. `render.execute` executes the queue synchronously, suitable for headless tests. `render.jobs` returns `running` and per-job status, completed and total frames, filename and error.

## Socket remoting implemented in this patch

The native GUI can listen at `127.0.0.1:50495` when manually enabled or started with an explicit control port (for example `--control 50495`). Override using `--control-port PORT` or `--control-port=PORT` (0 requests a system-assigned port). Remoting is disabled by default. Disable it from the top menu at any time; the listener stops accepting connections, and existing clients finish on the next socket timeout. The listener is local-only, with a maximum of eight simultaneous connections, a 128 KiB per-line ceiling and socket I/O timeouts.

Authentication must be the first message on every new connection:

```json
{"id":"auth","method":"auth","params":{"token":"<64-hex>"}}
```

A successful reply includes `{"authenticated":true,"protocol":"composecraft-jsonl-v1"}`. Any unauthenticated command fails and the socket closes. Generate a random token automatically or set a private 64-character hexadecimal token through `COMPOSECRAFT_CONTROL_TOKEN`. For generated tokens, the GUI's **Remote → Copy Access Token** copies the credential to the clipboard. Tokens are never printed to the build log by the server.

The socket's **explicit capabilities** in this phase are `engine.commands`, `document.inspect`, `project.settings`, `graph.export`, `render.jobs`, `graph.reset`, `graph.demo`, `graph.remove`, `graph.rename`, `graph.connect`, `graph.disconnect`, `graph.add`, and `graph.set_op`. Remote graph add/change may not create file-backed Read/Write operations or external ImageInput. It intentionally refuses `project.save/load`, `project.configure`, `render.pixel/inspect/enqueue/start/execute`, `graph.import`, `engine.execute` and any arbitrary Python invocation. File access roots are not yet supported, so network file effects remain denied even after authentication.

This is a restricted local control service, not a complete security sandbox. A valid bearer token can still mutate the in-memory graph; localhost must not be transparently bridged to an untrusted network. MCP transport, scoped filesystem capabilities and binary frame I/O are future work.

## Python and transport-neutral I/O

Use the same command objects from Python:

```python
import reference editor

result = legacy execute entry point("graph.add", {"name": "Background", "op": {"kind": "background", "rgba": [0.2, 0.3, 0.5, 1.0]}})
print(result)
```

For Read/Write fields and proposed agent-managed frames or socket stream descriptors, see [Read/Write transports](io-transports.md). Avoid embedding network or file-specific behaviour inside `compositor-core`.

## Pipeline topology commands (2026-11-21)

The shared controller also supports `graph.detach` with `{"id": 4, "mode": "all"}`, `{"id": 4, "mode": "outputs"}` and `{"id": 4, "mode": "inputs"}`; `graph.insert_after` with `{"source": 1, "inserted": 4}`; and `graph.add_after` with `{"source": 1, "name": "Invert", "op": {"kind": "invert"}}`. Existing `graph.remove` now bypasses deleted nodes, and `graph.splice` accepts a processing node with at least one input, preserving the target's other input slots. Each command is one undoable transaction. Authenticated localhost remoting allows these topology operations, but rejects file-I/O and native OpenFX node creation through `graph.add_after` just as it does through `graph.add`.

## CLI control flags and non-fatal errors (ComposeCraft R96)

For GUI startup, all of the following are supported:

```cmd
composecraft.exe --control
composecraft.exe --control 7985
composecraft.exe --control --control-port 7985
composecraft.exe --control-port 7985
composecraft.exe --control=7985
composecraft.exe --control-port=7985
composecraft.exe --no-control
```

`--control` without a port opens the GUI **without remoting**. An explicit port starts remoting; `0` requests an automatically assigned loopback port. The `--control-port` flag enables the listener without requiring `--control`. `--no-control` disables it if it occurs later in the argument list. An invalid port or unknown CLI argument is a startup error: Windows GUI builds now show a native error dialog instead of silently exiting with hidden stderr.

If a valid port cannot be bound (already in use, denied, or invalid control token), the **GUI remains open**; it records the reason in Diagnostics and shows a dismissible error window. The API menu allows changing the port and retrying the listener without restarting ComposeCraft. The listen address is strictly `127.0.0.1`.

Remote connections still require the existing 64-character hexadecimal access token. CLI support does not weaken the protocol's authorization contract or enable network access to file-backed operations.

## Window stacking and standalone launch (ComposeCraft R97)

`--control` (with an explicit port) / `--control-port` start the loopback control listener; neither
flag pins the ComposeCraft window above other applications. `--composition-session`
also uses ordinary window stacking. Plain GUI startup is **not** always-on-top.

To explicitly keep the window above other applications, launch with `--topmost`
(or its synonym `--always-on-top`):

```cmd
composecraft.exe --topmost
composecraft.exe --control 7985 --topmost
```

The editor opened with `--anicraft-effect-file SCRIPT.json` remains always-on-top
even without an explicit `--topmost`, because that mode is an editor window
belonging to an AniCraft workflow. Other AniCraft launch workflows that need
this behavior should pass `--topmost` explicitly. Neither option changes TCP
control authentication, listener behavior, or the contents of saved graphs.

## Per-instance AniCraft launch (ComposeCraft R105)

AniCraft sets `COMPOSECRAFT_CONTROL_PORT` in **each launched ComposeCraft
process environment** to a separate available loopback TCP port. ComposeCraft
reads that variable itself on GUI startup; when it contains a valid decimal
port, it enables the Control listener exactly as if `--control PORT` had been
passed. No launcher translation or extra CLI flag is needed. For example,
`COMPOSECRAFT_CONTROL_PORT=18765` makes this instance listen on 127.0.0.1:18765.
The variable is per-process, not a system-wide port setting; multiple instances
can listen on separate ports. Neither port is stored in the project document.

If neither `COMPOSECRAFT_CONTROL_PORT` nor an explicit port is set, the GUI
starts without remoting, including when `--control` has no numeric argument.
When the environment variable is set, bare `--control` preserves its selected
port. Explicit `--control PORT`, `--control-port PORT`, and the `=PORT` forms
override the environment port. `--no-control` disables the listener. An empty
environment value is treated as unset; a nonempty invalid value produces a
visible startup error instead of silently starting on the wrong port.
An unavailable port produces a Diagnostics error and does not terminate the GUI.
`ANICRAFT_CONTROL_PORT` remains reserved for AniCraft's own service.
