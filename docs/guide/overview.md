---
title: What uipilot is
description: Why semantic control of a native Rust GUI app is more reliable than screenshots, the three ways to drive an app with uipilot, and how to choose between uipilot_egui and uipilot_gpui.
---

# What uipilot is

uipilot lets an AI agent, a script, or a test drive and inspect a native Rust GUI app through
named commands and structured snapshots. This page explains why that is more reliable than
screenshots, shows the three ways to drive an app, and helps you choose the crate for your
toolkit.

## The problem with screenshots

The usual way to automate a GUI from outside is to take a screenshot, find the control in the
image, and click at pixel coordinates. For an agent, that has four costs:

- **It is slow and large.** Each step sends an image to a vision model and waits for it.
- **It guesses.** The model infers what a control is, and whether it is enabled, from pixels.
- **It breaks when the layout moves.** A new theme, a resized window, or a different display
  scale changes the coordinates.
- **It can't see state.** A value that the UI does not paint, or paints off screen, is not in
  the image.

An app already knows what its controls are. uipilot lets the app say so.

## What an agent gets instead

The agent asks for a snapshot and gets structured text: each control with a stable id, its
role, its label, its value, and the actions it accepts.

```json
{
  "nodes": [
    {"id": "new_task", "role": "text_input", "value": "", "enabled": true, "actions": ["set_value"]},
    {"id": "add", "role": "button", "label": "Add", "enabled": true, "actions": ["click"]},
    {"id": "task_count", "role": "value", "value": 0, "enabled": true}
  ],
  "data": {"tasks": [], "total_added": 0}
}
```

Then it acts by name, not by position:

```json
{"invoke": {"action": "click", "target": {"id": "add"}}}
```

The response includes the snapshot taken after the UI settled, so the agent sees the effect of
each action without a second request. There are seven commands in all: `snapshot`, `query`,
`invoke`, `set_value`, `wait_for`, `screenshot`, and `custom`. A screenshot command exists as a
fallback, and it is optional.

## Three ways to drive an app

All three send the same commands. They differ in how the commands reach the app.

### An MCP client

`uipilot-mcp` is an MCP server. Register it with an MCP host, and an agent gets seven tools that
map to the seven commands.

```console
$ claude mcp add myapp -- uipilot-mcp --socket /tmp/myapp.agent.sock
```

See [Connect an MCP client](mcp.md).

### The command line

`uipilot` is a command-line client for scripts and for trying things by hand.

```console
$ uipilot --socket /tmp/myapp.agent.sock snapshot
$ uipilot --socket /tmp/myapp.agent.sock invoke click --target '{"id":"add"}'
```

See [Drive an app from the command line](cli.md).

### In-process tests

The same commands run inside a test, with no socket and no display. This example uses the
`TestHarness` of `uipilot_egui`:

```rust
use uipilot_egui::{AgentApp, Command, Selector, TestHarness};

#[derive(Default)]
struct Counter {
    count: u32,
}

impl AgentApp for Counter {}

#[test]
fn increment_adds_one() {
    let mut harness = TestHarness::new(Counter::default(), |app, ui| {
        if uipilot_egui::widgets::button(ui, "increment", "+1").clicked() {
            app.count += 1;
        }
    });
    harness
        .send(Command::Invoke {
            target: Some(Selector::Id("increment".into())),
            action: "click".into(),
            args: None,
            quiet: false,
        })
        .unwrap();
    assert_eq!(harness.app().count, 1);
}
```

See [Test an egui app with TestHarness](../egui/testing.md) and
[Test a GPUI app](../gpui/testing.md).

## How the parts fit

Your app links one toolkit crate. That crate owns a command queue and, when you turn it on,
serves a local transport. A client connects to the transport and sends commands as JSON. The
toolkit crate runs each command on the UI thread and sends back the response.

| Part | Where it runs | What it does |
|---|---|---|
| Your app with `uipilot_egui` or `uipilot_gpui` | The app process | Exposes snapshots, runs commands on the UI thread, and serves the transport. |
| The transport | Between processes on one machine | A Unix socket or a named pipe. A WebSocket on `127.0.0.1` and stdio also exist. |
| `uipilot` | A shell or a script | Sends one command per invocation and prints the response. |
| `uipilot-mcp` | A child process of the MCP host | Turns MCP tool calls into commands. |
| A client of your own | Anywhere on the machine | Speaks the JSON protocol directly, or uses the Rust client in `uipilot_core`. |

[How a command runs](how-commands-run.md) follows one command through these parts.

## Choose a toolkit crate

Use the crate for the toolkit your app is built with. Both speak the same wire protocol, so the
tools, the commands, and the snapshot format are the same.

| | `uipilot_egui` | `uipilot_gpui` |
|---|---|---|
| For apps built with | egui and eframe 0.37 | GPUI: `gpui` 0.3, or `gpui-fast` 0.1.23 or later |
| Setup | Implement `AgentApp` (an empty `impl` is enough), call `Control::spawn`, and wrap the app with `uipilot_egui::wrap` | Call `Control::spawn`, build the application with `control.application()`, and call `control.attach(cx)` |
| How a control becomes visible | Draw it with a helper in `uipilot_egui::widgets`. Or turn on the `accesskit-introspection` feature, which exposes every labeled egui widget with no change in UI code. | Give the element an accessibility role. uipilot reads the accessibility tree that GPUI builds. |
| Stable ids | The id you pass to a `widgets` helper. Widgets seen only through AccessKit have no id; address them by label, role, or node id. | The element's `accessibility_id` |
| App state and verbs | `AgentApp::snapshot` and `AgentApp::dispatch` | `AgentApp` or `AgentView`, with the same two methods |
| `#[derive(Snapshot)]` | Yes, from `uipilot_macros` | No. The macro serves `uipilot_egui` only. |
| In-process tests | `TestHarness`, behind the `test-harness` feature. Headless, through `egui_kittest`. | `uipilot_gpui::test::run` with the `test_main!` runner, in a test target with `harness = false`. Headless on Linux; hidden windows on Windows and macOS. |
| Windows in one app | The root viewport only | Every open window |
| Screenshots | The `screenshot` feature. Needs a backend that renders: eframe with glow or wgpu. | The `screenshot-render` or `screenshot-capture` feature. Windows and macOS only; on Linux the command returns `not_supported`. |
| Platform status | The test suite passes on Linux and Windows. | The test suite passes on Linux and Windows. On macOS (arm64), the tests, the live demo, and both screenshot features pass. Not yet verified on macOS: the default build-time Metal shader path, and `screenshot-capture` when Screen Recording permission is denied. |
| Start here | [egui quickstart](../egui/quickstart.md) | [GPUI quickstart](../gpui/quickstart.md) |

## The other crates

| Crate | What it is | When you depend on it |
|---|---|---|
| `uipilot_core` | The toolkit-neutral core: the protocol types, the command queue, the transports, and a blocking Rust client. | When you write a client in Rust. An app gets it through its toolkit crate, which re-exports it. |
| `uipilot_macros` | `#[derive(Snapshot)]` for structs of app state. | Optional, in a `uipilot_egui` app. |
| `uipilot` | The tools: `cargo install uipilot` installs the `uipilot` and `uipilot-mcp` binaries. | You install it; you don't depend on it. |

## What uipilot does not do

- **No remote control.** Every transport is local to the machine. There is no network listener
  and no encryption.
- **No pixel automation.** Commands take selectors, not coordinates. uipilot does not move the
  mouse pointer of the operating system or find controls in an image.
- **Nothing unless you turn it on.** The channel exists only when `Config::enabled` is `true`,
  and you can compile it out of release builds.
- **No control of other apps.** It works inside an app that links a uipilot crate. It can't
  drive an arbitrary program.
- **No other toolkits.** It serves egui and GPUI apps.

[Security model](security.md) describes what the channel exposes and how to restrict it.

## Next steps

- To add uipilot to an app, follow the [egui quickstart](../egui/quickstart.md) or the
  [GPUI quickstart](../gpui/quickstart.md).
- To try it first, run a demo app and drive it with the steps in
  [Drive an app from the command line](cli.md).
- To understand responses and timing, read [How a command runs](how-commands-run.md).
- To look up a message, see [Commands, responses, and errors](../reference/commands.md).
