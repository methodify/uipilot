---
title: Configuration and transports
description: Every Config field, the five transports, wire framing, the auth handshake, the Rust client, and the audit log format.
---

# Configuration and transports

This page lists every field of `Config`, and describes how bytes reach the app on each transport,
so you can configure the control channel and connect to it from your own client without the
uipilot tools.

`Config`, `Transport`, `Auth`, and `SettleUntil` are defined in `uipilot_core` and re-exported by
`uipilot_egui` and `uipilot_gpui`. They are the same types in both toolkits. The messages
themselves are described in [Commands, responses, and errors](commands.md).

## `Config` fields

Start from `Config::default()` and override what you need. Pass the result to `Control::spawn`.

```rust
use std::time::Duration;
use uipilot_egui::{Auth, Config, Control, SettleUntil, Transport};

let control = Control::spawn(Config {
    enabled: std::env::var("MYAPP_AGENT").is_ok(),
    transport: Transport::Pipe("myapp.agent".into()),
    auth: Auth::from_env("MYAPP_AGENT_TOKEN"),
    read_only: false,
    audit_log: Some("/tmp/myapp-agent-audit.jsonl".into()),
    settle: SettleUntil::Idle { max_frames: 5 },
    request_timeout: Duration::from_secs(30),
    ..Default::default()
});
```

For a GPUI app, write `uipilot_gpui` in place of `uipilot_egui`. `Transport::Pipe` needs the
`pipe` cargo feature.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `enabled` | `bool` | `true` | The main switch. When `false`, `Control::spawn` starts no transport, and a command sent in process fails with `not_supported`. Tie it to an environment variable so that the channel is off unless someone asks for it. |
| `transport` | `Transport` | `Transport::None` | How external clients connect. The default serves no one outside the process. |
| `auth` | `Auth` | `Auth::None` | Whether a client must present a token first. |
| `read_only` | `bool` | `false` | When `true`, the app answers `snapshot`, `query`, `wait_for`, and `screenshot`, and rejects `invoke`, `set_value`, and `custom` with the `read_only` error. |
| `audit_log` | `Option<PathBuf>` | `None` | A file to which the app appends one JSON line per command. |
| `settle` | `SettleUntil` | `SettleUntil::NextFrame` | How long the app waits after an action before it takes the snapshot for the response. |
| `post_action_snapshot` | `bool` | `true` | Whether responses to `invoke`, `set_value`, `custom`, and `wait_for` include a snapshot. A call can turn it off for itself with `quiet`. |
| `request_timeout` | `Duration` | 10 seconds | How long a transport waits for the UI thread to answer before it returns a `timeout` error. For `wait_for`, the limit is the command's `timeout_ms` plus this value. |
| `poll_interval` | `Duration` | 50 milliseconds | How often a pending `wait_for` is evaluated again when nothing else redraws the UI. |
| `actuation_grace_frames` | `u32` | `2` | `uipilot_egui` only. How many frames an action on a registered widget waits for that widget to draw before it fails with `target_not_found`. |

`Config::default()` has `enabled: true` and `transport: Transport::None`. That combination is
what in-process tests use: the command queue works, and nothing listens outside the process.

[How a command runs](../guide/how-commands-run.md) explains settling, waiting, and the timeouts.
[Security model](../guide/security.md) explains how to use `enabled`, `auth`, `read_only`, and
`audit_log` in an app you ship.

## `Transport`

Each variant except `None` exists only when its cargo feature is on.

| Variant | Cargo feature | Platforms | How a client connects | Tools that can reach it |
|---|---|---|---|---|
| `Transport::None` | none | All | In process only: `control.hub()`, or the test harness of the toolkit crate | none |
| `Transport::UnixSocket(PathBuf)` | `uds` | Linux, macOS | Connect to the socket file at the path | `uipilot --socket`, `uipilot-mcp --socket` |
| `Transport::Pipe(String)` | `pipe` | Windows, Linux, macOS | Connect to the named pipe or local socket with that name | `uipilot --pipe`, `uipilot-mcp --pipe` |
| `Transport::WebSocket { port: u16 }` | `ws` | All | Open `ws://127.0.0.1:<port>` | none |
| `Transport::Stdio` | `stdio` | All | Write to the app's stdin and read its stdout | none |

The `uipilot` and `uipilot-mcp` tools connect over a Unix socket or a pipe only. No tool speaks
the `ws` or `stdio` transport; to use those, write a client with the framing described on this
page.

A `Config` holds one transport. If the transport can't start, for example because the socket
path can't be bound, the app logs an error through the `log` crate and keeps running without the
channel.

## `Auth`

| Variant | Meaning |
|---|---|
| `Auth::None` | No token. Any process that can reach the transport can send commands. |
| `Auth::Token(String)` | The client's first message must carry this token. |

`Auth::from_env("MYAPP_AGENT_TOKEN")` reads the variable. It returns `Auth::Token` when the
variable is set and not empty, and `Auth::None` otherwise. An unset variable therefore means no
auth, not a refused connection.

## `SettleUntil`

| Variant | Meaning |
|---|---|
| `SettleUntil::NextFrame` | Take the response snapshot one frame after the action ran. This is the default. |
| `SettleUntil::Idle { max_frames: u32 }` | Keep drawing frames until the UI is idle, or until `max_frames` frames have passed, and then take the snapshot. In `uipilot_egui`, idle means that egui has no repaint requested. In `uipilot_gpui`, idle means that two frames in a row produced the same accessibility tree. |

When one action starts work that takes several frames to show, such as an animation or a layout
that settles in steps, use `Idle`. For work that finishes at an unknown later time, use `wait_for`.

## Wire framing

- On the Unix socket, pipe, and stdio transports, each message is one JSON object on one line,
  ended by a newline (`\n`). The app skips empty lines. A JSON object must not contain a raw
  newline; a JSON encoder never produces one unless you ask for pretty printing.
- On the WebSocket transport, each message is one text frame. The app ignores binary, ping, and
  pong frames.

The JSON is the same on every transport: a request `{"id": 1, "command": ...}` and a response
`{"id": 1, "ok": ...}` or `{"id": 1, "err": ...}`.

The app answers the requests of one connection in order, one at a time. It accepts several
connections at once, each on its own thread.

## The auth handshake

The handshake happens only when the app's `Config::auth` is `Auth::Token`. The client's first
message must be:

```json
{"auth": "the-token"}
```

When the token matches, the app replies with this message, and the client can send requests:

```json
{"id": 0, "ok": "authenticated"}
```

When the token is wrong, or the first message is anything else, the app replies with this message
and closes the connection:

```json
{"id": 0, "err": {"kind": "unauthorized"}}
```

When the app has no token configured, there is no handshake. Don't send the `auth` message then:
the app reads it as a request and answers `bad_request`.

## Per-transport details

### Unix socket

- The app removes any existing file at the path and then binds the socket.
- The app does not set permissions on the socket file. They follow the process umask. Put the
  socket in a directory only your user can enter if other users share the machine.
- The app does not remove the file when it exits.

A complete client in Python, with no dependencies:

```python
import json, socket

sock = socket.socket(socket.AF_UNIX)
sock.connect("/tmp/uipilot_egui_demo.sock")
stream = sock.makefile("rw")

def request(id, command):
    stream.write(json.dumps({"id": id, "command": command}) + "\n")
    stream.flush()
    return json.loads(stream.readline())

print(request(1, "snapshot"))
print(request(2, {"invoke": {"action": "click", "target": {"id": "add"}, "quiet": True}}))
```

### Pipe

`Transport::Pipe("myapp.agent")` takes a plain name: no `\\.\pipe\` prefix and no file path. The
client uses the same name.

| Platform | What the name becomes |
|---|---|
| Windows | The named pipe `\\.\pipe\myapp.agent` |
| Linux | A Unix socket named `myapp.agent` in the abstract namespace. It has no file and no file permissions. |
| macOS and other Unix systems | A Unix socket file at `/tmp/myapp.agent` |

The mapping comes from the `interprocess` crate (`GenericNamespaced`). A client written with that
crate connects by name on every platform. The pipe is the transport to use on Windows, where the
Unix socket transport does not exist. Because it works on every platform, one code path can
serve all of them.

### WebSocket

- The app listens on `127.0.0.1:<port>` only. It never binds another interface.
- The app does not check the `Origin` header or the request path.
- With a token configured, the `auth` message is the first text frame.

### Stdio

- The app reads requests from its stdin and writes responses to its stdout. Use it when your
  client starts the app as a child process.
- There is one connection. It ends when stdin reaches end of file.
- Nothing else in the app may write to stdout, or the client reads lines that are not responses.
  Send logs to stderr.
- With a token configured, the handshake applies here too.

## The Rust client

`uipilot_core::client` is a blocking client for the Unix socket and pipe transports. It does the
handshake, numbers the requests, and decodes the responses. `uipilot_egui::client` and
`uipilot_gpui::client` are the same module.

| Item | Signature | Needs |
|---|---|---|
| `client::connect_uds` | `fn connect_uds(path: impl AsRef<Path>, token: Option<&str>) -> io::Result<Client<UnixStream>>` | Feature `uds`, a Unix platform |
| `client::connect_pipe` | `fn connect_pipe(name: &str, token: Option<&str>) -> io::Result<Client<interprocess::local_socket::Stream>>` | Feature `pipe` |
| `Client::from_stream` | `fn from_stream(stream: S, token: Option<&str>) -> io::Result<Client<S>>` | A connected duplex stream of your own |
| `Client::request` | `fn request(&mut self, command: Command) -> io::Result<Response>` | |

`Response` is `Result<ResponseBody, AgentError>`. So `request` has two layers: the outer
`io::Result` fails when the connection fails, and the inner `Result` is the app's answer.

```toml
[dependencies]
uipilot_core = { version = "0.5", features = ["pipe"] }
```

```rust
use uipilot_core::{client, Command, Predicate, ResponseBody, Selector};

fn main() -> std::io::Result<()> {
    // On Linux and macOS you can use client::connect_uds("/tmp/uipilot_egui_demo.sock", None).
    let mut app = client::connect_pipe("uipilot_egui_demo", None)?;

    let clicked = app.request(Command::Invoke {
        target: Some(Selector::Id("add".into())),
        action: "click".into(),
        args: None,
        quiet: true,
    })?;
    if let Err(error) = clicked {
        eprintln!("click failed: {error}");
    }

    match app.request(Command::WaitFor {
        predicate: Predicate::Exists(Selector::Id("task_0".into())),
        timeout_ms: 3000,
        quiet: false,
    })? {
        Ok(ResponseBody::Satisfied { waited_ms, .. }) => println!("appeared after {waited_ms} ms"),
        Ok(other) => println!("unexpected response: {other:?}"),
        Err(error) => eprintln!("wait failed: {error}"),
    }
    Ok(())
}
```

When you pass a token and the app rejects it, or the app has no token configured,
`connect_uds` and `connect_pipe` return an `io::Error` of kind `PermissionDenied` whose message
starts with `auth rejected:`.

Inside the app's own process you don't need a transport. `control.hub()` returns a `CommandHub`,
and `hub.request(command)` sends a command and blocks for the response. Call it from a thread
other than the UI thread, because the UI thread is the one that answers.

## The audit log format

When `Config::audit_log` is set, the app appends one line to that file for each command it
starts to run:

```json
{"command":{"invoke":{"action":"click","target":{"id":"add"}}},"ts_ms":1798329600000}
```

| Field | Meaning |
|---|---|
| `command` | The command, in the same JSON form as on the wire. |
| `ts_ms` | When the command started to run, in milliseconds since the Unix epoch. |

The log holds commands, not responses. It includes commands that are then rejected because the
app is read-only. It does not include requests that failed to parse or connections that failed
auth. The values of `set_value` commands are in the log in clear text.

With or without the file, each command is also logged at debug level through the `log` crate,
under the target `agent::audit`.

## Cargo features that select transports

A transport variant exists only when the crate is built with its feature.

| Crate | `uds` | `pipe` | `ws` | `stdio` |
|---|---|---|---|---|
| `uipilot_egui` | On by default | Optional | Optional | Optional |
| `uipilot_gpui` | On by default | Optional | Optional | Optional |
| `uipilot_core` | On by default | Optional | Optional | Optional |
| `uipilot` (the tools) | Always built in | Always built in | Not available | Not available |

For example, an egui app that serves a pipe on every platform:

```toml
[dependencies]
uipilot_egui = { version = "0.5", features = ["pipe"] }
```

The `uds` feature compiles on Windows and has no effect there: `Transport::UnixSocket` and
`client::connect_uds` exist on Unix platforms only. For the other features of each crate, see the
[egui quickstart](../egui/quickstart.md) and the [GPUI quickstart](../gpui/quickstart.md).
