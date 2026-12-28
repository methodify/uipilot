---
title: Security model
description: What the uipilot control channel exposes and to whom, and the controls for an app you ship. Off unless enabled, compiled out, local-only transports, auth token, read-only mode, audit log.
---

# Security model

This page states what the uipilot control channel exposes, who can reach it, and how to apply
each control. After reading it you can decide how to ship an app that contains the channel, or
review one.

The controls are the same for `uipilot_egui` and `uipilot_gpui`. They are fields of `Config`,
which [Configuration and transports](../reference/configuration.md) lists in full.

## What the channel can do

A client that reaches the channel can do what a person at the keyboard can do in your app, and
read what that person can see:

- Read every node the app exposes: labels, text field contents, values, and the app's `data`
  payload.
- Click, type, set values, and call every verb the app's `dispatch` defines.
- Take screenshots, if the app was built with a screenshot feature.

The channel has no permission levels beyond read-only mode. A client is either allowed to send
commands or not. Treat access to the channel as access to the app with the rights of the user
who runs it.

uipilot is built for a developer's machine, test environments, and agents that run next to the
app. It is not a remote-control service, and it has no encryption of its own.

## Off unless enabled

`Config::enabled` is the main switch. Tie it to an environment variable, so that the app is
inert unless someone asks for the channel:

```rust
let control = uipilot_egui::Control::spawn(uipilot_egui::Config {
    enabled: std::env::var("MYAPP_AGENT").is_ok(),
    transport: uipilot_egui::Transport::UnixSocket("/tmp/myapp.agent.sock".into()),
    ..Default::default()
});
```

When `enabled` is `false`:

- `Control::spawn` starts no transport. No socket, pipe, or port exists.
- A command sent in process fails with the `not_supported` error.
- In `uipilot_gpui`, `control.application()` returns the plain GPUI application, and
  `control.attach` does nothing. The platform wrapper that reads the accessibility tree is not
  in the running app at all.

`Config::default()` has `enabled: true`, with `transport: Transport::None`. That default serves
no one outside the process, which is what tests need. The moment you set a transport, set
`enabled` from the environment too.

## Compile it out

The runtime switch leaves the code in the binary. To remove it from release builds, make the
dependency optional behind a cargo feature of your own:

```toml
[features]
agent = ["dep:uipilot_egui"]

[dependencies]
uipilot_egui = { version = "0.5", optional = true }
```

Then gate every use of the crate on that feature:

```rust
#[cfg(feature = "agent")]
impl uipilot_egui::AgentApp for MyApp {}

#[cfg(feature = "agent")]
fn run() -> eframe::Result {
    let control = uipilot_egui::Control::spawn(uipilot_egui::Config {
        enabled: std::env::var("MYAPP_AGENT").is_ok(),
        transport: uipilot_egui::Transport::UnixSocket("/tmp/myapp.agent.sock".into()),
        auth: uipilot_egui::Auth::from_env("MYAPP_AGENT_TOKEN"),
        ..Default::default()
    });
    eframe::run_native(
        "MyApp",
        Default::default(),
        Box::new(move |cc| {
            control.bind_context(cc.egui_ctx.clone());
            Ok(Box::new(uipilot_egui::wrap(MyApp::default(), control)))
        }),
    )
}

#[cfg(not(feature = "agent"))]
fn run() -> eframe::Result {
    eframe::run_native(
        "MyApp",
        Default::default(),
        Box::new(|_cc| Ok(Box::new(MyApp::default()))),
    )
}

fn main() -> eframe::Result {
    run()
}
```

Build with `cargo run --features agent` during development and for tests. A build without the
feature contains no uipilot code.

One thing to plan for in an egui app: the registered-widget helpers
(`uipilot_egui::widgets::button` and the others) are calls in your UI code, so they need the same
gate, or a small wrapper of your own that falls back to the plain egui widget. Widgets exposed
through the `accesskit-introspection` feature need no change in UI code.

The same pattern works for `uipilot_gpui`, with `agent = ["dep:uipilot_gpui"]`.

## Local transports only

Every transport binds to the local machine. No option makes the app listen on a network
interface.

| Transport | Where it listens | Who can connect |
|---|---|---|
| Unix socket | A socket file at the path you give | Processes that can open the file. uipilot does not set its permissions; they follow the process umask and the permissions of the directory. |
| Pipe, on Windows | A named pipe | Local processes. The pipe rejects remote clients. uipilot sets no security descriptor on it, so the default access rules of Windows apply. |
| Pipe, on Linux | A socket in the abstract namespace | Any local process that knows the name. It has no file permissions. |
| Pipe, on macOS | A socket file under `/tmp` | The same as a Unix socket. |
| WebSocket | `127.0.0.1` and the port you give | Any local process. The server does not check the `Origin` header, so this includes a web page open in a browser on the same machine. |
| Stdio | The app's own stdin and stdout | The process that started the app. |

What follows from the table:

- On a machine with one user, the Unix socket and the pipe are reachable by that user's
  processes. That is the intended use.
- On a machine that other users share, put a Unix socket in a directory that only your user can
  enter, and set a token. Paths under `/tmp` are visible to everyone.
- If you serve the WebSocket transport, always set a token.
- "Local" includes anything that forwards a local port or socket, such as an SSH tunnel or a
  container port mapping. uipilot can't see that. Don't forward the channel without a token.

## The auth token

`Config::auth` makes a client prove that it knows a secret before it can send commands.

```rust
auth: uipilot_egui::Auth::from_env("MYAPP_AGENT_TOKEN"),
```

| Value | Meaning |
|---|---|
| `Auth::None` | No token. This is the default. |
| `Auth::Token(String)` | The client's first message must be `{"auth": "<token>"}`. |
| `Auth::from_env("VAR")` | `Auth::Token` with the variable's value when it is set and not empty, and `Auth::None` otherwise. |

With a token configured, the app answers a correct first message with
`{"id": 0, "ok": "authenticated"}`. For anything else, it answers
`{"id": 0, "err": {"kind": "unauthorized"}}` and closes the connection.

Give the token to the tools with `--token`:

```console
$ MYAPP_AGENT=1 MYAPP_AGENT_TOKEN=s3cret cargo run
$ uipilot --socket /tmp/myapp.agent.sock --token s3cret snapshot
```

Limits to know:

- `Auth::from_env` returns `Auth::None` when the variable is unset. If the token is required in
  your setup, check the variable yourself and refuse to enable the channel without it.
- The token crosses the local transport in clear text. It guards against other local processes
  that don't know it; it is not encryption.
- A value passed with `--token` is visible in the process list. Both tools can also read the
  token from an environment variable; `uipilot --help` lists its name.
- There is no limit on the number of attempts. Use a long random token.

## Read-only mode

`Config::read_only = true` lets a client observe and never act.

| Command | In read-only mode |
|---|---|
| `snapshot` | Works |
| `query` | Works |
| `wait_for` | Works |
| `screenshot` | Works |
| `invoke` | `read_only` error |
| `set_value` | `read_only` error |
| `custom` | `read_only` error |

The check happens before the app's `dispatch` sees the command, so no app verb runs.

Read-only mode protects the app from changes. It does not reduce what a client can read:
snapshots and screenshots still show everything the app exposes.

## The audit log

`Config::audit_log` names a file. The app appends one JSON line for each command it starts to
run:

```rust
audit_log: Some("/var/log/myapp/agent-audit.jsonl".into()),
```

```json
{"command":{"set_value":{"target":{"id":"query"},"value":"rust"}},"ts_ms":1798329600000}
```

- `ts_ms` is the time in milliseconds since the Unix epoch.
- The log records commands, including ones then refused by read-only mode. It does not record
  responses, connections, or failed auth attempts.
- `set_value` values are written in clear text. If agents type secrets into your app, protect
  the file or leave the log off.
- If the file can't be written, the app logs a warning and still runs the command.
- uipilot does not rotate or truncate the file.

Each command is also logged at debug level through the `log` crate, under the target
`agent::audit`, whether or not the file is set.

## A checklist for release builds

1. Decide whether release builds need the channel at all. If not, put the dependency behind a
   cargo feature and leave the feature out of release builds.
2. If the channel ships, set `Config::enabled` from an environment variable or an explicit
   user setting. Never hard-code `true` together with a transport.
3. Use the Unix socket or the pipe. Serve the WebSocket transport only with a token.
4. On any machine that other users or untrusted processes share, set `Config::auth` to a token.
5. Put a Unix socket in a directory only the user can enter, not directly under `/tmp`.
6. When the client only needs to observe, set `Config::read_only`.
7. When you need a record of what an agent did, set `Config::audit_log`, and protect the file.
8. Check what your snapshot exposes. A hand-written `snapshot` method and the `data` payload
   should not include secrets that the UI itself hides.
