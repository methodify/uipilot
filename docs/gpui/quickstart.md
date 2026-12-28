---
title: GPUI quickstart
description: Add uipilot_gpui to a GPUI app, serve a control channel, then read a snapshot and click an element from the command line.
---

# GPUI quickstart

This page takes a GPUI app from no agent support to a running control channel. At the end, you
read the app's snapshot and click one of its elements with the `uipilot` command-line client.

The work is two changes to `main`, plus an id and a role on each element the agent should reach.

## Before you start

- **One GPUI in the build.** `uipilot_gpui` builds against `gpui` 0.3 from crates.io, or against
  the `gpui-fast` fork, 0.1.23 or later. Your app must use the same one. GPUI types cross the API
  boundary, so a second copy of GPUI in the build fails with errors such as
  "expected `gpui::App`, found `gpui::App`". To use `gpui-fast`, see
  [Engines, platforms, and screenshots](engines-and-platforms.md).
- **The tools.** Install the `uipilot` command-line client with `cargo install uipilot`.
  [Drive an app from the command line](../guide/cli.md) covers the client in full.
- **Platforms.** The test suite passes on Linux and Windows. On macOS (arm64), the tests, the
  live demo, and both screenshot features pass. Two macOS paths are not yet verified: the default
  build-time Metal shader path, and `screenshot-capture` when the Screen Recording permission is
  denied.
- **Metal compiler (macOS).** GPUI compiles its shaders at build time with Xcode's Metal toolchain,
  which Xcode ships as a separate download. If the build fails with
  `missing Metal Toolchain`, add the `runtime_shaders` feature.

## Add the dependency

In your app's `Cargo.toml`:

```toml
[dependencies]
uipilot_gpui = { version = "0.5", features = ["pipe"] }
```

The `pipe` feature adds a transport that works on every platform: a named pipe on Windows and a
local socket elsewhere. The default features already include `uds`, a Unix socket at a file path,
for Linux and macOS. The [feature table](#features) lists the rest.

## Build the application through `Control`

Create a `Control` before the GPUI application. Then make two changes:

1. Build the application with `control.application()` in place of `gpui_platform::application()`.
   This is what lets the agent see the app's windows.
2. Call `control.attach(cx)` inside `run`. This starts answering commands.

Here is a complete app:

```rust
use uipilot_gpui::gpui::{
    App, Context, Role, SharedString, Window, WindowOptions, div, prelude::*,
};
use uipilot_gpui::{Config, Control, Transport};

struct Counter {
    count: i64,
}

impl Render for Counter {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("root")
            .role(Role::Application)
            .size_full()
            .child(
                div()
                    .id("increment")
                    .role(Role::Button)
                    .accessibility_id("increment") // what {"id": "increment"} matches
                    .aria_label("Increment") // what {"label": "Increment"} matches
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.count += 1;
                        cx.notify();
                    }))
                    .child("Increment"),
            )
            .child(
                div()
                    .id("count")
                    .role(Role::Label)
                    .accessibility_id("count")
                    .aria_label(SharedString::from(format!("Count: {}", self.count)))
                    .child(format!("Count: {}", self.count)),
            )
    }
}

fn main() {
    let control = Control::spawn(Config {
        // Off unless asked for. When this is false, `control.application()`
        // returns the plain GPUI application and `attach` does nothing.
        enabled: std::env::var_os("MYAPP_AGENT").is_some(),
        transport: Transport::Pipe("myapp.agent".into()),
        ..Default::default()
    });

    // In place of `gpui_platform::application()`:
    control.application().run(move |cx: &mut App| {
        control.attach(cx);
        cx.open_window(WindowOptions::default(), |_, cx| {
            cx.new(|_| Counter { count: 0 })
        })
        .detach();
    });
}
```

`uipilot_gpui::gpui` re-exports the GPUI that the crate was built against, so the example names
GPUI types through it. Your existing `use gpui::...` imports also work, as long as they resolve to
the same GPUI.

`Config::default()` has `enabled: true`. Tie `enabled` to an environment variable, as the example
does, so that a normal run of your app has no control channel. To require a token from clients,
set `auth: uipilot_gpui::Auth::from_env("MYAPP_AGENT_TOKEN")`. The
[Security model](../guide/security.md) page explains what to do before you ship, and
[Configuration and transports](../reference/configuration.md) lists every `Config` field.

### If you build the application yourself

If your app calls `Application::with_platform`, wrap your platform in place of calling
`control.application()`:

```rust
let platform = control.platform(gpui_platform::current_platform(false));
gpui::Application::with_platform(platform).run(/* ... */);
```

`control.platform(...)` returns the platform unchanged when the control channel is off.

For an app with no visible windows, `control.headless_application()` replaces
`control.application()`. The agent draws frames itself, so the app needs no display. GPUI's
headless platform can open windows on Linux only.

## Give elements an id and a role

The agent reads the accessibility tree that GPUI builds. An element appears in the tree when it
has both an element id (`.id(...)`) and a role (`.role(...)`). Two more properties give it names
that a selector can match:

| Property | Selector it serves |
|---|---|
| `.accessibility_id("increment")` | `{"id": "increment"}` |
| `.aria_label("Increment")` | `{"label": "Increment"}` |

The same properties serve screen readers, so this work is not agent-specific.
[Make elements addressable](elements.md) covers values, toggles, text inputs, and every action.

## Run it and drive it

Start the app with the channel on:

```console
$ MYAPP_AGENT=1 cargo run
```

In a second terminal, read the snapshot:

```console
$ uipilot --pipe myapp.agent snapshot
```

The snapshot holds one `window` node per open window, with the window's elements as children.
The button looks like this, with other values for `rect` and `node_id`:

```json
{
  "id": "increment",
  "role": "button",
  "label": "Increment",
  "enabled": true,
  "actions": ["click"],
  "rect": [0.0, 0.0, 480.0, 24.0],
  "node_id": "1311768467463790320"
}
```

Click the button, then read the label:

```console
$ uipilot --pipe myapp.agent invoke click --target '{"id":"increment"}'
$ uipilot --pipe myapp.agent query '{"id":"count"}'
```

The `invoke` response includes a snapshot taken after the click, so the new count is already in
it. The `query` response is a list with one node, whose `label` is `"Count: 1"`.

If you chose the `uds` transport with `Transport::UnixSocket("/tmp/myapp.sock".into())`, pass
`--socket /tmp/myapp.sock` in place of `--pipe myapp.agent`.

To connect an AI agent in place of the command line, see
[Connect an MCP client](../guide/mcp.md).

## Features

| Feature | Default | What you get |
|---|---|---|
| `gpui-pre` | Yes | Builds against `gpui` 0.3 from crates.io |
| `gpui-fast` | No | Builds against the `gpui-fast` fork. Turn default features off to select it alone, which Windows and macOS require |
| `font-kit` | Yes | GPUI's text backend on macOS. Without it, a macOS app draws no text. No effect elsewhere |
| `x11` | Yes | Mirrors GPUI's Linux feature of the same name |
| `wayland` | Yes | Mirrors GPUI's Linux feature of the same name |
| `uds` | Yes | Unix-socket transport, `Transport::UnixSocket` (Linux and macOS) |
| `pipe` | No | `Transport::Pipe`: a named pipe on Windows, a local socket elsewhere |
| `ws` | No | `Transport::WebSocket`, bound to `127.0.0.1` |
| `stdio` | No | `Transport::Stdio`: one JSON object per line on stdin and stdout |
| `runtime_shaders` | No | Compiles GPUI's Metal shaders when the app starts, not at build time. For a Mac without Xcode's Metal toolchain. No effect elsewhere |
| `screenshot-render` | No | The `screenshot` command, drawn by GPUI's renderer. Turns on GPUI's `test-support` feature. Windows and macOS |
| `screenshot-capture` | No | The `screenshot` command, captured from the operating system. Windows and macOS |
| `test-support` | No | Turns on GPUI's `test-support` feature. `screenshot-render` enables it for you |

The crate needs one engine feature: a build with neither `gpui-pre` nor `gpui-fast` stops with a
compile error. If you turn default features off, list `font-kit` again, or a macOS build of your
app draws no text.

The `uipilot` and `uipilot-mcp` tools connect over a Unix socket or a pipe. No tool speaks the
`ws` or `stdio` transport; those are for your own clients.

## Next steps

- [Make elements addressable](elements.md): expose values, toggles, and text inputs, and learn
  every action and built-in verb.
- [Add app state and custom verbs](app-state-and-verbs.md): put your own state in the snapshot
  and add operations that aren't an element.
- [Test a GPUI app](testing.md): drive the app from an integration test with no socket.
- [Engines, platforms, and screenshots](engines-and-platforms.md): `gpui-fast`, per-platform
  feature lists, screenshots, and troubleshooting.
- [Commands, responses, and errors](../reference/commands.md): the full wire protocol.
