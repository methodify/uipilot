---
title: egui quickstart
description: Add uipilot_egui to an eframe app, serve a control socket or pipe, and read a snapshot and click a button from the command line.
---

# egui quickstart

This page takes an eframe app and makes it drivable by an agent. At the end, the app serves a
control socket (a named pipe on Windows), and you have read a snapshot and clicked a button with
the `uipilot` command-line client.

## Before you start

You need:

- An app built on **egui and eframe 0.37**. `uipilot_egui` 0.5 targets egui, eframe, and
  egui_kittest 0.37 and accesskit 0.25. egui types such as `egui::Context` and `egui::Ui` cross
  the API boundary, so your app and `uipilot_egui` must use the same egui version. With two
  versions in one build, the compiler reports errors such as "expected `egui::Context`, found
  `egui::Context`".
- The `uipilot` tools. To install them, run `cargo install uipilot`. That gives you the `uipilot`
  command-line client and the `uipilot-mcp` MCP server. See
  [Drive an app from the command line](../guide/cli.md).

## Add the dependency

In your app's `Cargo.toml`:

```toml
[dependencies]
eframe = "0.37"
egui = "0.37"
uipilot_egui = "0.6"
```

The default features are `eframe` and `uds`: the eframe integration and the Unix socket
transport.

### The `glow` rule

eframe's `glow` feature changes the signature of `eframe::App::on_exit`. `uipilot_egui` wraps
your app in a type that implements `eframe::App`, so its `glow` feature must match eframe's:

- If your build turns on eframe's `glow` feature, turn on `uipilot_egui`'s `glow` feature too.
  Without it, the build fails in `uipilot_egui` with a trait mismatch on `on_exit`.
- If your build doesn't turn on eframe's `glow` feature, leave `uipilot_egui`'s `glow` feature
  off. eframe 0.37's default renderer is wgpu, so a plain `eframe = "0.37"` needs nothing extra.
  `uipilot_egui`'s `glow` feature turns on eframe's `glow` feature for the whole build. That
  compiles the glow renderer and changes the `on_exit` signature that your own
  `impl eframe::App` must use.

```toml
# An app that uses the glow renderer:
eframe = { version = "0.37", features = ["glow"] }
uipilot_egui = { version = "0.6", features = ["glow"] }
```

## Wrap the app

The integration has three parts:

1. Implement the `AgentApp` trait for your app type. Both of its methods have defaults, so an
   empty `impl` is enough to start.
2. Create a `Control` with `Control::spawn` before `eframe::run_native`. `Control` owns the
   command queue and starts the transport.
3. In the eframe creation closure, call `control.bind_context` and return
   `uipilot_egui::wrap(app, control)` in place of your app.

This is a complete `src/main.rs` for Linux and macOS. For Windows, change the transport as
described in [Windows](#windows).

```rust
use uipilot_egui::{AgentApp, Auth, Config, Control, Transport};

#[derive(Default)]
struct MyApp {
    name: String,
    greeting: String,
}

// The defaults describe and drive every widget drawn with uipilot_egui::widgets.
impl AgentApp for MyApp {}

impl eframe::App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Each helper draws a normal egui widget and registers it under a stable id.
        uipilot_egui::widgets::text_edit_singleline(ui, "name", &mut self.name);
        if uipilot_egui::widgets::button(ui, "greet", "Greet").clicked() {
            self.greeting = format!("Hello, {}", self.name);
        }
        uipilot_egui::widgets::label(ui, "greeting", self.greeting.clone());
    }
}

fn main() -> eframe::Result {
    let control = Control::spawn(Config {
        transport: Transport::UnixSocket("/tmp/myapp.sock".into()),
        // Optional token. Auth::None when the variable is unset or empty.
        auth: Auth::from_env("MYAPP_AGENT_TOKEN"),
        // The channel exists only when MYAPP_AGENT is set.
        enabled: std::env::var("MYAPP_AGENT").is_ok(),
        ..Default::default()
    });

    eframe::run_native(
        "My app",
        Default::default(),
        Box::new(move |cc| {
            control.bind_context(cc.egui_ctx.clone());
            Ok(Box::new(uipilot_egui::wrap(MyApp::default(), control)))
        }),
    )
}
```

What each call does:

| Call | Purpose |
|---|---|
| `Control::spawn(config)` | Creates the command queue and starts the configured transport. When `config.enabled` is `false`, it starts nothing. |
| `control.bind_context(ctx)` | Gives the transport a way to wake the UI thread: every queued command calls `request_repaint()` on this context. If you skip the call, the wrapper binds the context on its first frame. |
| `uipilot_egui::wrap(app, control)` | Returns `Agent<MyApp>`, which implements `eframe::App` when `MyApp` does. It runs queued commands on the UI thread around your own `logic` and `ui`. |

`Config::default()` has `enabled: true`. Tie `enabled` to an environment variable, as the
example does, so that the channel stays off unless someone asks for it. For the other `Config`
fields, see [Configuration and transports](../reference/configuration.md). For what to do before
you ship, see [Security model](../guide/security.md).

## Run it with the channel on

```console
$ MYAPP_AGENT=1 cargo run
```

The app looks and behaves the same for a person. The socket `/tmp/myapp.sock` exists only when
`MYAPP_AGENT` is set.

## Drive it from the command line

Open a second terminal. First, read the snapshot:

```console
$ uipilot --socket /tmp/myapp.sock snapshot
```

```json
{
  "snapshot": {
    "nodes": [
      {
        "id": "name",
        "role": "text_input",
        "value": "",
        "enabled": true,
        "actions": ["set_value"],
        "rect": [8.0, 8.0, 288.0, 28.0]
      },
      {
        "id": "greet",
        "role": "button",
        "label": "Greet",
        "enabled": true,
        "actions": ["click"],
        "rect": [8.0, 31.0, 56.6875, 51.0]
      },
      {
        "id": "greeting",
        "role": "label",
        "label": "",
        "enabled": true,
        "rect": [8.0, 54.0, 8.0, 69.0]
      }
    ]
  }
}
```

The `rect` values depend on your layout. Next, type a name into the text field:

```console
$ uipilot --socket /tmp/myapp.sock set-value '{"id":"name"}' '"Ada"'
```

The value is JSON, so a string needs its own double quotes inside the shell quotes. Then click
the button:

```console
$ uipilot --socket /tmp/myapp.sock invoke click --target '{"id":"greet"}'
```

The response to `invoke` and `set-value` carries a snapshot taken after the action settled. In
it, the `greeting` node now has `"label": "Hello, Ada"`. You don't need a second `snapshot` call
to see the result.

For every verb and option, see [Drive an app from the command line](../guide/cli.md). To connect
an AI agent instead, see [Connect an MCP client](../guide/mcp.md).

## Windows

Windows has no Unix sockets, and `Transport::UnixSocket` doesn't exist there. Use the pipe
transport, which is a Windows named pipe.

Turn on the `pipe` feature:

```toml
uipilot_egui = { version = "0.6", features = ["pipe"] }
```

Then choose the transport by platform:

```rust
#[cfg(unix)]
let transport = uipilot_egui::Transport::UnixSocket("/tmp/myapp.sock".into());
#[cfg(not(unix))]
let transport = uipilot_egui::Transport::Pipe("myapp".into());
```

On the tool side, pass `--pipe` with the same name in place of `--socket`:

```console
> uipilot --pipe myapp snapshot
```

The pipe name is a plain name. Don't add a `\\.\pipe\` prefix or a file path. The name in
`Transport::Pipe("...")` and the name after `--pipe` must be equal.

The `pipe` transport also works on Linux and macOS, where it is a namespaced local socket. To use
one transport on every platform, use `Transport::Pipe` everywhere.

## Features

| Feature | Default | What it adds |
|---|---|---|
| `eframe` | yes | `Agent<A>` implements `eframe::App`, so `wrap` works with `eframe::run_native`. |
| `uds` | yes | `Transport::UnixSocket(path)`. Linux and macOS only. |
| `glow` | no | Matches eframe's `glow` feature. Turn it on exactly when your eframe build has `glow` on. See [The `glow` rule](#the-glow-rule). |
| `pipe` | no | `Transport::Pipe(name)`: a named pipe on Windows, a local socket elsewhere. |
| `ws` | no | `Transport::WebSocket { port }`, bound to `127.0.0.1`. |
| `stdio` | no | `Transport::Stdio`: commands on stdin, responses on stdout. |
| `accesskit-introspection` | no | Plain egui widgets appear in the snapshot and accept actions, through the AccessKit tree egui builds. See [Make widgets addressable](widgets.md). |
| `screenshot` | no | The `screenshot` command. See [Screenshots, viewports, and troubleshooting](screenshots-and-viewports.md). |
| `test-harness` | no | `TestHarness` for headless tests. Put it in `[dev-dependencies]`. See [Test an egui app with TestHarness](testing.md). |

The `uipilot` and `uipilot-mcp` tools connect over a Unix socket or a pipe only. To reach the
`ws` or `stdio` transport, you write your own client. See
[Configuration and transports](../reference/configuration.md).

## Without eframe

If your app runs egui through another integration, turn the `eframe` feature off and call the
wrapper's two lifecycle methods yourself:

```toml
uipilot_egui = { version = "0.6", default-features = false, features = ["uds"] }
```

`Agent<A>` has three methods for this:

| Method | When to call it |
|---|---|
| `agent.pre_frame(&ctx)` | On the UI thread, before your UI code. Runs queued commands and advances pending ones. |
| `agent.post_frame(&ctx)` | On the UI thread, after your UI code. Records the widgets that this frame registered. |
| `agent.run_frame(&ctx, \|app, ctx\| { ... })` | Calls `pre_frame`, then your closure, then `post_frame`. |

`agent.inner()` and `agent.inner_mut()` give you the wrapped app. A frame looks like this:

```rust
use uipilot_egui::{AgentApp, Config, Control, Transport};

#[derive(Default)]
struct MyApp {
    clicks: u32,
}

impl AgentApp for MyApp {}

fn draw(app: &mut MyApp, ui: &mut egui::Ui) {
    if uipilot_egui::widgets::button(ui, "add", "Add").clicked() {
        app.clicks += 1;
    }
}

fn main() {
    let control = Control::spawn(Config {
        transport: Transport::UnixSocket("/tmp/myapp.sock".into()),
        enabled: std::env::var("MYAPP_AGENT").is_ok(),
        ..Default::default()
    });
    let mut agent = uipilot_egui::wrap(MyApp::default(), control);
    let ctx = egui::Context::default();

    // Your integration's frame loop. Shown here as one frame.
    let raw_input = egui::RawInput::default();
    let _output = ctx.run_ui(raw_input, |ui| {
        let ctx = ui.ctx().clone();
        agent.pre_frame(&ctx);
        draw(agent.inner_mut(), ui);
        agent.post_frame(&ctx);
    });
}
```

Two rules apply to a custom loop:

- Commands run only inside `pre_frame`. A command that arrives between frames calls
  `ctx.request_repaint()`, so your integration must run a frame when egui requests a repaint.
  Don't switch to continuous rendering to work around this.
- An action needs more than one frame to answer, because the response waits for the UI to settle.
  Keep running frames while egui asks for them.

`TestHarness` uses the same two methods. See [Test an egui app with TestHarness](testing.md).

## Next steps

- [Make widgets addressable](widgets.md): give every widget a stable id, or expose plain egui
  widgets without changing them.
- [Add app state and custom verbs](app-state-and-verbs.md): put your own state in the snapshot
  and let an agent call your app's operations by name.
- [Test an egui app with TestHarness](testing.md): send the same commands from a headless test.
- [Connect an MCP client](../guide/mcp.md): let an AI agent drive the app.
- [How a command runs](../guide/how-commands-run.md): what happens between a request and its
  response.
