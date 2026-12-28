---
title: Add app state and custom verbs
description: Implement AgentView or AgentApp in a GPUI app to add your own state to the snapshot, handle custom verbs in dispatch, and emit events an agent can wait for.
---

# Add app state and custom verbs

This page shows how to put your app's own state into the snapshot, add operations that an agent
calls by name, and emit events that an agent can wait for. You do all three by implementing one
trait, `AgentView` or `AgentApp`, and attaching it with `control.attach_app`.

The examples assume the setup from the [GPUI quickstart](quickstart.md): a `Control` created with
`Control::spawn`, and an application built with `control.application()`.

## When `control.attach` alone is enough

`control.attach(cx)` gives the agent every element that has an id and a role. The agent can click
them, focus them, set their values, press keys, and type. If everything an agent needs is on
screen as an element, you don't need this page.

Implement a trait when one of these is true:

- The app has state that no element shows, such as a count of open documents or the result of the
  last operation.
- The app has an operation that takes several UI steps, or that has no UI at all.
- You want to change what an action on an element does when an agent sends it.
- Something happens that an agent should notice, such as a job that finishes.

## Implement `AgentView` on your root view

`AgentView` is for state that lives in a view or a model, which is the usual case. It has two
methods, and both have defaults:

```rust
pub trait AgentView: Sized + 'static {
    fn agent_snapshot(&mut self, cx: &mut SnapshotCx<'_>) -> Snapshot;
    fn agent_dispatch(&mut self, action: &Action, cx: &mut Context<Self>) -> ActionResult;
}
```

This implementation is the one in the demo app. It adds one node and a `data` payload to the
snapshot, and it handles two verbs, `reset` and `add`:

```rust
use uipilot_gpui::gpui::{Context, Entity};
use uipilot_gpui::serde_json::json;
use uipilot_gpui::{Action, ActionResult, AgentView, Node, Snapshot, SnapshotCx};

pub struct Demo {
    pub count: i64,
    pub dark: bool,
    pub volume: f64,
    pub name: Entity<TextField>,
}

impl Demo {
    fn reset(&mut self, cx: &mut Context<Self>) {
        self.count = 0;
        self.volume = 5.0;
        uipilot_gpui::emit(cx, "reset", json!({ "count": self.count }));
        cx.notify();
    }
}

impl AgentView for Demo {
    fn agent_snapshot(&mut self, cx: &mut SnapshotCx<'_>) -> Snapshot {
        let name = self.name.read(cx.app()).text.clone();
        cx.default_snapshot()
            // State that is not an element.
            .node(Node::value("clicks", self.count))
            .with_data(&json!({ "count": self.count, "dark": self.dark, "name": name }))
    }

    fn agent_dispatch(&mut self, action: &Action, cx: &mut Context<Self>) -> ActionResult {
        match action.name() {
            "reset" => {
                self.reset(cx);
                ActionResult::ok()
            }
            "add" => {
                let Some(amount) = action.args().and_then(|args| args.get("amount")?.as_i64())
                else {
                    return ActionResult::BadArgs("`amount` must be an integer".into());
                };
                self.count += amount;
                cx.notify();
                ActionResult::with(&self.count)
            }
            // Let the agent act on the element, or run a built-in verb.
            _ => ActionResult::Unhandled,
        }
    }
}
```

`TextField` is the demo's text input view; it has a public `text: String` field. The full source
is in
[`uipilot_gpui/examples/demo/view.rs`](https://github.com/methodify/uipilot/blob/master/uipilot_gpui/examples/demo/view.rs).

### Attach the entity

`Entity<V>` implements `AgentApp` when `V` implements `AgentView`. Pass the view's entity to
`control.attach_app` in place of calling `control.attach`. The entity exists once the window is
open, so attach then:

```rust
control.application().run(move |cx: &mut App| {
    let control = control.clone();
    cx.spawn(async move |cx| {
        let window = cx
            .open_window(WindowOptions::default(), |_, cx| cx.new(Demo::new))
            .await
            .expect("the window opens");
        cx.update(|cx| {
            let demo = window.entity(cx).expect("the view exists");
            control.attach_app(demo, cx);
        });
    })
    .detach();
});
```

Call either `attach` or `attach_app`, not both. Commands that arrive before the call wait in the
queue, so a client that connects early loses nothing. When `Config::enabled` is false,
`attach_app` does nothing.

## Implement `AgentApp` for state outside a view

`AgentApp` is the trait underneath. Implement it directly when the state isn't in one entity, for
example when it is spread over several models. Its `dispatch` gets the `App` context:

```rust
pub trait AgentApp: 'static {
    fn snapshot(&mut self, cx: &mut SnapshotCx<'_>) -> Snapshot;
    fn dispatch(&mut self, action: &Action, cx: &mut App) -> ActionResult;
}
```

Both methods have defaults here too. An implementation holds handles to whatever it reads:

```rust
use uipilot_gpui::gpui::{App, Entity};
use uipilot_gpui::{Action, ActionResult, AgentApp, Node, Snapshot, SnapshotCx};

struct Settings {
    theme: String,
}

struct Workbench {
    settings: Entity<Settings>,
}

impl AgentApp for Workbench {
    fn snapshot(&mut self, cx: &mut SnapshotCx<'_>) -> Snapshot {
        let theme = self.settings.read(cx.app()).theme.clone();
        cx.default_snapshot().node(Node::value("theme", theme))
    }

    fn dispatch(&mut self, action: &Action, cx: &mut App) -> ActionResult {
        match action.name() {
            "set_theme" => {
                let Some(theme) = action.args().and_then(|args| args.get("theme")?.as_str())
                else {
                    return ActionResult::BadArgs("`theme` must be a string".into());
                };
                let theme = theme.to_owned();
                self.settings.update(cx, |settings, cx| {
                    settings.theme = theme;
                    cx.notify();
                });
                ActionResult::ok()
            }
            _ => ActionResult::Unhandled,
        }
    }
}
```

Attach it the same way, inside `run`: `control.attach_app(Workbench { settings }, cx)`.

## Write the snapshot

The snapshot method gets a `SnapshotCx`. It offers the agent's own sources of nodes, so that you
add to them and don't rebuild them:

| Method | Returns |
|---|---|
| `cx.default_snapshot()` | A `Snapshot` with the window nodes followed by the event nodes. This is what the default implementation returns |
| `cx.window_nodes()` | One `window` node per open window, each holding that window's elements |
| `cx.event_nodes()` | Recent events emitted with `uipilot_gpui::emit`, oldest first |
| `cx.app()` | The GPUI `App` context, for reading entities and globals |

Start from `cx.default_snapshot()` and add to it:

| To add | Call | Result in the snapshot |
|---|---|---|
| One named value | `.node(Node::value("clicks", self.count))` | A node with `id` `"clicks"`, `role` `"value"`, and the value |
| Several nodes | `.nodes(vec![...])` | The nodes, appended in order |
| Free-form JSON | `.with_data(&anything_serializable)` | The top-level `data` object |

With the `Demo` implementation shown earlier, the snapshot ends like this:

```json
{
  "nodes": [
    {"id": "window:4294967297", "role": "window", "enabled": true, "children": ["..."]},
    {"id": "clicks", "role": "value", "value": 0, "enabled": true}
  ],
  "data": {"count": 0, "dark": false, "name": ""}
}
```

An agent reads a value node with the selector `{"id": "clicks"}`, and waits on it with
`{"value_eq": {"target": {"id": "clicks"}, "value": 3}}`. It waits on `data` with a JSON pointer:
`{"data_eq": {"pointer": "/count", "value": 3}}`.

Keep the window nodes in the snapshot. The agent finds an element to act on in the accessibility
tree, not in your snapshot, but `query` and `wait_for` read your snapshot. If you leave the window
nodes out, an agent can still click an element, but it can't find the element in a snapshot
first.

[Snapshot format](../reference/snapshot.md) lists the `Node` constructors and every field.

## Write dispatch

Every `invoke`, `set_value`, and `custom` command reaches your dispatch method first, as an
`Action`:

| Command | `action.name()` | `action.target()` | `action.args()` |
|---|---|---|---|
| `invoke` | The action name | The selector, or `None` | The `args`, or `None` |
| `custom` | The verb name | `None` | The `args` (JSON `null` when the client sent none) |
| `set_value` | `"set_value"` | The selector | The value |

Return one of these results:

| Return | Meaning | What the client gets |
|---|---|---|
| `ActionResult::ok()` | Handled, with no result | An `invoked` response (`value_set` for `set_value`) |
| `ActionResult::with(&value)` | Handled, with a result. The value is anything serializable | An `invoked` response whose `result` is the value |
| `ActionResult::Unhandled` | Not yours. The agent acts on the target element, or runs a built-in verb | Whatever that step returns; `unknown_action` when nothing knows the name |
| `ActionResult::Rejected(message)` | Recognized and refused | The error `action_rejected` with your message |
| `ActionResult::BadArgs(message)` | The name matched and the arguments didn't | The error `bad_args` with your message |

`ActionResult::ok()` is `ActionResult::Handled(None)`, and `ActionResult::with` builds
`ActionResult::Handled(Some(value))`.

Dispatch sees actions on elements too, including every `click`. Match only the names you own, and
return `Unhandled` for the rest. A catch-all that returns `Handled` would stop every click.

A client calls a verb with `invoke` and no target, or with `custom`. These two calls are
equivalent:

```console
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke add --args '{"amount":5}'
$ uipilot --socket /tmp/uipilot_gpui_demo.sock custom add --args '{"amount":5}'
```

As raw commands:

```json
{"invoke": {"action": "add", "args": {"amount": 5}}}
```

```json
{"custom": {"name": "add", "args": {"amount": 5}}}
```

The response carries the result, and a snapshot taken after the UI has redrawn:

```json
{
  "invoked": {
    "result": 5,
    "snapshot": {"nodes": ["..."], "data": {"count": 5, "dark": false, "name": ""}}
  }
}
```

Call `cx.notify()` when a verb changes what a view draws, as you would in a click handler. The
agent draws a frame before it takes the snapshot, and `notify` is what makes the view render
again.

### Order of handling

1. **Your dispatch method.** It sees every `invoke`, `custom`, and `set_value`.
2. **The element.** If you return `Unhandled` and the command has a target, the agent acts on the
   element. [Make elements addressable](elements.md) lists the element actions.
3. **Built-in verbs.** If you return `Unhandled` and the command has no target, the agent tries
   `key`, `type`, `action`, `windows`, and `target_window`.

Because your method runs first, you can replace any element action or built-in verb by handling
its name. To change one element only, check `action.target()` as well as the name.

In `read_only` mode, the three commands fail with `read_only` before they reach your method.
[How a command runs](../guide/how-commands-run.md) describes the full life of a command.

## Emit events

To record a moment that an agent should notice, such as a toast, a navigation, or a finished job,
call `emit` with a name and a JSON payload:

```rust
use uipilot_gpui::serde_json::json;

uipilot_gpui::emit(cx, "query_finished", json!({ "rows": 1200 }));
```

`emit` takes any context that dereferences to `App`, including `&mut Context<Self>` inside a view.
It does nothing when no agent is attached, so you can leave the calls in a release build.

Each event becomes a node in the default snapshot:

```json
{
  "id": "event:0",
  "role": "event",
  "label": "query_finished",
  "value": {"data": {"rows": 1200}, "name": "query_finished", "seq": 0},
  "enabled": true
}
```

An agent waits for the event by its name:

```console
$ uipilot --socket /tmp/uipilot_gpui_demo.sock wait-for '{"exists":{"label":"reset"}}' --timeout 30000
```

Two points for whoever writes the agent side:

- The `label` selector matches any node with that label, not only events. Choose event names that
  no element uses as its label, or use the selector `{"role": {"role": "event", "name": "reset"}}`.
- The buffer keeps the 256 most recent events, and an event stays in it after an agent has seen
  it. `seq` counts up from 0, so an agent can ignore events up to the last `seq` it handled.

## Name GPUI types through `uipilot_gpui::gpui`

`uipilot_gpui::gpui` re-exports the GPUI engine that the crate was built against: `gpui`, or
`gpui-fast` when that feature is on. Code that names GPUI types through it, as the examples on
this page do, builds against either engine with no change. The crate also re-exports `serde_json`
and `serde_json::Value`, so the examples need no direct dependency on `serde_json`.

## The derive macro doesn't apply

`#[derive(Snapshot)]` from `uipilot_macros` serves `uipilot_egui` only. In a GPUI app, build nodes
by hand with `Node::value` and the other `Node` constructors.

## Next steps

- [Test a GPUI app](testing.md): call your verbs from an integration test.
- [Selectors and predicates](../reference/selectors-and-predicates.md): every predicate an agent
  can wait on.
- [Commands, responses, and errors](../reference/commands.md): the response and error formats.
