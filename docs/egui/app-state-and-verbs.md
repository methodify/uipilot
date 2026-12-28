---
title: Add app state and custom verbs
description: Put your egui app's own state in the snapshot, let an agent call the app's operations by name through dispatch, and emit events an agent can wait for.
---

# Add app state and custom verbs

This page shows how to expose state and operations that aren't a widget. After reading it, your
snapshot carries the app's own state, an agent can call the app's verbs by name, and the app
emits events that an agent can wait for.

Everything here goes through one trait, `uipilot_egui::AgentApp`:

```rust
pub trait AgentApp {
    fn snapshot(&self, cx: &SnapshotCtx<'_>) -> Snapshot { /* default */ }
    fn dispatch(&mut self, action: &Action, ctx: &egui::Context) -> ActionResult { /* default */ }
}
```

## When the defaults are enough

An empty `impl AgentApp for MyApp {}` gives you this:

- **Default `snapshot`:** the widgets drawn with `uipilot_egui::widgets`, then the AccessKit
  nodes when the `accesskit-introspection` feature is on, then the events from `events::emit`.
- **Default `dispatch`:** returns `ActionResult::Unhandled` for everything, so the wrapper sends
  `click`, `toggle`, and `set_value` to the widgets themselves.

To publish one value without writing `snapshot`, call `widgets::expose` in your UI code:

```rust
uipilot_egui::widgets::expose(ui.ctx(), "task_count", self.tasks.len() as u32);
```

That adds the node `{"id": "task_count", "role": "value", "value": 3, "enabled": true}` to the
default snapshot. Call it every frame.

Write `snapshot` when you want state that the UI doesn't draw, a structured payload, or control
over what the snapshot contains. Write `dispatch` when an agent should call an operation by name
in place of finding and clicking the widgets that trigger it.

## Write `snapshot`

`snapshot` returns a `Snapshot`: a list of nodes plus an optional free-form `data` value. The
`SnapshotCtx` argument gives you the automatic sources, so you add to them without rebuilding
them:

| `SnapshotCtx` method | Returns |
|---|---|
| `cx.registry_nodes()` | The nodes of the widgets drawn with `uipilot_egui::widgets` in the last completed frame. |
| `cx.accesskit_nodes()` | The nodes of egui's AccessKit tree from the last completed pass. Needs the `accesskit-introspection` feature. |
| `cx.event_nodes()` | The recent events from `events::emit`, oldest first. |
| `cx.egui()` | The `egui::Context`, for example to read focus or memory. |

A `snapshot` that you write replaces the default one. It contains only what you put in it: if you
leave out `cx.event_nodes()`, the snapshot has no events, and an agent can't wait for them.

```rust
use uipilot_egui::{AgentApp, Node, Snapshot, SnapshotCtx};

struct Editor {
    title: String,
    dirty: bool,
    word_count: u32,
}

impl AgentApp for Editor {
    fn snapshot(&self, cx: &SnapshotCtx<'_>) -> Snapshot {
        Snapshot::new()
            .nodes(cx.registry_nodes())
            .nodes(cx.event_nodes())
            .node(Node::value("document_title", self.title.clone()))
            .node(Node::value("unsaved_changes", self.dirty))
            .node(Node::value("word_count", self.word_count))
    }
}
```

The builder methods are `Snapshot::new()`, `.node(node)` for one node, `.nodes(iter)` for many,
and `.with_data(&value)` for the `data` payload.

To start from the AccessKit tree, use `Snapshot::from_accesskit`. It is a method of the
`SnapshotExt` trait, so bring the trait into scope:

```rust
use uipilot_egui::{AgentApp, Node, Snapshot, SnapshotCtx, SnapshotExt};

struct Viewer {
    zoom: f64,
}

impl AgentApp for Viewer {
    fn snapshot(&self, cx: &SnapshotCtx<'_>) -> Snapshot {
        Snapshot::from_accesskit(cx)
            .nodes(cx.registry_nodes())
            .nodes(cx.event_nodes())
            .node(Node::value("zoom", self.zoom))
    }
}
```

`SnapshotExt` and `cx.accesskit_nodes()` exist only with the `accesskit-introspection` feature.

## Add state

You have three ways to put state in a snapshot. Choose by how an agent uses the state.

| Way | Shape in the snapshot | An agent reads or waits with |
|---|---|---|
| `Node::value(id, value)` in `snapshot` | A node with `role: "value"`, your `id`, and a JSON `value`. | `query` with `{"id": ...}`, or the `value_eq` predicate. |
| `widgets::expose(ctx, id, value)` in UI code | The same node, added through the registry. | The same. |
| `.with_data(&value)` in `snapshot` | One JSON value in the snapshot's `data` field, next to `nodes`. | The `data_eq` predicate with a JSON pointer. `query` doesn't search `data`. |

Use nodes for single facts that an agent looks up by name. Use `data` for structured state such
as a list of records.

`Node::value` takes anything that converts into a `serde_json::Value`: numbers, bools, strings,
or a `json!` value. `with_data` takes a reference to anything that implements `serde::Serialize`.
`uipilot_egui` re-exports `serde_json` as `uipilot_egui::serde_json`.

```rust
use uipilot_egui::{AgentApp, Snapshot, SnapshotCtx};

struct Task {
    text: String,
    done: bool,
}

struct TaskApp {
    tasks: Vec<Task>,
    total_added: u32,
}

impl AgentApp for TaskApp {
    fn snapshot(&self, cx: &SnapshotCtx<'_>) -> Snapshot {
        Snapshot::new()
            .nodes(cx.registry_nodes())
            .with_data(&serde_json::json!({
                "tasks": self.tasks.iter().map(|t| {
                    serde_json::json!({ "text": t.text, "done": t.done })
                }).collect::<Vec<_>>(),
                "total_added": self.total_added,
            }))
    }
}
```

The snapshot's `data` field, which sits next to `nodes`, then holds this value:

```json
{
  "tasks": [{ "done": false, "text": "Write docs" }],
  "total_added": 1
}
```

An agent waits on it with a JSON pointer:

```console
$ uipilot --socket /tmp/myapp.sock wait-for '{"data_eq":{"pointer":"/tasks/0/done","value":true}}' --timeout 3000
```

To build other kinds of node by hand, `Node` has constructors (`Node::new(role)`,
`Node::button`, `Node::checkbox`, `Node::text_input`, `Node::slider`, `Node::label`,
`Node::value`) and `with_*` methods. See [Snapshot format](../reference/snapshot.md).

## Derive it with `#[derive(Snapshot)]`

For a struct of plain state, `uipilot_macros` writes the nodes for you. The derive serves
`uipilot_egui` only: the generated code names `uipilot_egui` paths, so your crate must depend on
`uipilot_egui` under that name. It doesn't work with `uipilot_gpui`.

```toml
[dependencies]
uipilot_egui = "0.5"
uipilot_macros = "0.5"
serde = { version = "1", features = ["derive"] }
```

```rust
use uipilot_egui::{AgentApp, Snapshot, SnapshotCtx, ToSnapshot};

#[derive(uipilot_macros::Snapshot)]
struct Settings {
    volume: u32,
    #[snapshot(id = "user_name")]
    name: String,
    #[snapshot(skip)]
    cache: Vec<u8>,
    theme: Theme,
}

#[derive(serde::Serialize)]
struct Theme {
    dark: bool,
}

struct MyApp {
    settings: Settings,
}

impl AgentApp for MyApp {
    fn snapshot(&self, cx: &SnapshotCtx<'_>) -> Snapshot {
        Snapshot::new()
            .nodes(self.settings.to_snapshot_nodes())
            .nodes(cx.registry_nodes())
            .nodes(cx.event_nodes())
    }
}
```

The derive implements the `ToSnapshot` trait, which has two methods: `to_snapshot_nodes()`
returns `Vec<Node>`, and `to_snapshot()` returns a `Snapshot` that holds those nodes.

The rules:

- It works on structs with named fields only. Enums, tuple structs, and unit structs are compile
  errors.
- Each field becomes one node with `role: "value"`. The node's `id` is the field name, and its
  `value` is the field serialized with serde. Every field that isn't skipped must implement
  `serde::Serialize`.
- `#[snapshot(id = "...")]` replaces the node's id.
- `#[snapshot(skip)]` leaves the field out.
- A field that fails to serialize becomes `null`.

The `Settings` value above produces three nodes:

```json
[
  { "id": "volume", "role": "value", "value": 40, "enabled": true },
  { "id": "user_name", "role": "value", "value": "Ada", "enabled": true },
  { "id": "theme", "role": "value", "value": { "dark": true }, "enabled": true }
]
```

## Write `dispatch`

`dispatch` receives every `invoke`, `set_value`, and `custom` command before any widget does. Send
each verb to the same method that your UI calls, so that a person and an agent run the same code.

```rust
use uipilot_egui::{Action, ActionResult, AgentApp};

struct Counter {
    count: i64,
    limit: i64,
}

impl Counter {
    /// The method the Increment button also calls.
    fn increment(&mut self) -> bool {
        if self.count < self.limit {
            self.count += 1;
            true
        } else {
            false
        }
    }
}

impl AgentApp for Counter {
    fn dispatch(&mut self, action: &Action, _ctx: &egui::Context) -> ActionResult {
        match action.name() {
            "increment" => {
                if self.increment() {
                    ActionResult::with(&self.count)
                } else {
                    ActionResult::Rejected("limit reached".into())
                }
            }
            "set_limit" => match action.args().and_then(|v| v.as_i64()) {
                Some(limit) => {
                    self.limit = limit;
                    ActionResult::ok()
                }
                None => ActionResult::BadArgs("set_limit needs an integer".into()),
            },
            // Clicks and set_value on widgets go on to the widgets.
            _ => ActionResult::Unhandled,
        }
    }
}
```

### The `Action` you receive

`Action` is an enum with two variants:

| Variant | Sent for | Fields |
|---|---|---|
| `Action::Invoke { target, name, args }` | `invoke` and `custom` | `target: Option<Selector>`, `name: String`, `args: Option<Value>` |
| `Action::SetValue { target, value }` | `set_value` | `target: Selector`, `value: Value` |

Three accessors cover both variants:

| Accessor | `Invoke` | `SetValue` |
|---|---|---|
| `action.name()` | The action name | The string `"set_value"` |
| `action.target()` | The target selector, if the command had one | The target selector |
| `action.args()` | The arguments, if the command had any | The value |

### The `ActionResult` you return

| Return value | What the client gets |
|---|---|
| `ActionResult::Handled(Some(value))`, or `ActionResult::with(&value)` | Success. For `invoke` and `custom`: `{"invoked": {"result": value, "snapshot": {...}}}`. For `set_value`: `{"value_set": {"snapshot": {...}}}`, and the value is dropped. |
| `ActionResult::Handled(None)`, or `ActionResult::ok()` | Success with no `result` field. |
| `ActionResult::Rejected(message)` | The error `{"kind": "action_rejected", "detail": message}`. |
| `ActionResult::BadArgs(message)` | The error `{"kind": "bad_args", "detail": message}`. |
| `ActionResult::Unhandled` | The wrapper tries the registered widgets, then AccessKit. If the action has no target, the client gets `{"kind": "unknown_action", "detail": name}`. |

`ActionResult::with` takes a reference to anything that implements `serde::Serialize`.

Return `Unhandled` for everything you don't recognize. If you return `Handled` for an unknown
name, widget clicks stop working, because the command never reaches the widgets.

The `snapshot` in a success response is taken one frame after `dispatch` returns, so it shows the
state after your change. It is absent when the command sets `quiet`, or when
`Config::post_action_snapshot` is `false`.

When `Config::read_only` is `true`, the wrapper answers `invoke`, `set_value`, and `custom` with
the `read_only` error, and `dispatch` isn't called.

From the command line, the three outcomes of the `Counter` example look like this:

```console
$ uipilot --socket /tmp/myapp.sock invoke increment --quiet
{
  "invoked": {
    "result": 1
  }
}
$ uipilot --socket /tmp/myapp.sock invoke set_limit --args '"ten"'
agent error: bad arguments: set_limit needs an integer
$ uipilot --socket /tmp/myapp.sock invoke no_such_verb
agent error: unknown action: no_such_verb
```

### Take over a widget action

Because `dispatch` runs first, it can also handle an action that has a target. This example
validates a value before a text field receives it:

```rust
use uipilot_egui::{Action, ActionResult, AgentApp, Selector};

struct Profile {
    email: String,
}

impl AgentApp for Profile {
    fn dispatch(&mut self, action: &Action, _ctx: &egui::Context) -> ActionResult {
        match action {
            Action::SetValue { target: Selector::Id(id), value } if id == "email" => {
                match value.as_str() {
                    Some(s) if s.contains('@') => {
                        self.email = s.to_owned();
                        ActionResult::ok()
                    }
                    Some(_) => ActionResult::Rejected("not an email address".into()),
                    None => ActionResult::BadArgs("email needs a string".into()),
                }
            }
            _ => ActionResult::Unhandled,
        }
    }
}
```

## `invoke` and `custom` both reach `dispatch`

Both commands arrive as `Action::Invoke`. They differ in what they can carry:

| | `invoke` | `custom` |
|---|---|---|
| JSON command | `{"invoke": {"action": "set_limit", "args": 3}}` | `{"custom": {"name": "set_limit", "args": 3}}` |
| Command line | `uipilot ... invoke set_limit --args '3'` | `uipilot ... custom set_limit --args '3'` |
| Target | Optional `target` selector | None. `action.target()` is `None`. |
| Arguments | Optional. `action.args()` is `None` when absent. | Required in JSON. The command-line client sends `null` when you leave out `--args`, so `action.args()` is `Some(Value::Null)`. |
| `quiet` | Supported | Not supported |
| Response | `invoked` | `invoked` |

Use `invoke` for most verbs. `custom` exists for clients that keep app-specific verbs apart from
widget actions. If your verb treats "no arguments" specially, handle both `None` and
`Some(Value::Null)`.

## Emit events

An event marks a moment that the snapshot's current state doesn't show: a save finished, a
notification appeared, a background job ended. To record one, call `events::emit`:

```rust
pub fn emit(ctx: &egui::Context, name: impl Into<String>, data: impl Into<Value>)
```

```rust
use uipilot_egui::{events, widgets, AgentApp};

#[derive(Default)]
struct Document {
    saves: u32,
}

impl AgentApp for Document {}

fn document_ui(app: &mut Document, ui: &mut egui::Ui) {
    if widgets::button(ui, "save", "Save").clicked() {
        app.saves += 1;
        events::emit(ui.ctx(), "saved", serde_json::json!({ "n": app.saves }));
    }
}
```

You can call `emit` from UI code, from `dispatch`, or from a background thread that holds a clone
of the `egui::Context`. It requests a repaint, so a waiting command sees the event.

Each event becomes a node in the snapshot:

```json
{
  "id": "event:0",
  "role": "event",
  "label": "saved",
  "value": { "data": { "n": 1 }, "name": "saved", "seq": 0 },
  "enabled": true
}
```

- `label` is the event name, so `{"label": "saved"}` selects it.
- `seq` counts up from `0` for the life of the app. The node's `id` is `event:` followed by
  `seq`.
- The app keeps the most recent 256 events, oldest first.
- Event nodes are in the default snapshot. In a `snapshot` that you write, add
  `cx.event_nodes()`.

### How an agent waits for an event

To wait until an event with a name exists:

```console
$ uipilot --socket /tmp/myapp.sock wait-for '{"exists":{"label":"saved"}}' --timeout 5000
```

That predicate is also true for an earlier `saved` event that is still in the buffer. To wait for
a new one, read the events first, note the highest `seq`, and wait for the id of the next
sequence number:

```console
$ uipilot --socket /tmp/myapp.sock query '{"role":{"role":"event"}}'
$ uipilot --socket /tmp/myapp.sock invoke click --target '{"id":"save"}' --quiet
$ uipilot --socket /tmp/myapp.sock wait-for '{"exists":{"id":"event:1"}}' --timeout 5000
```

The id `event:1` is the next event of any name. Check its `label` in the response's snapshot.
For all predicates, see [Selectors and predicates](../reference/selectors-and-predicates.md).

## A worked example: the task-list demo

The repository's demo app,
[`examples/demo_app`](https://github.com/methodify/uipilot/tree/master/examples/demo_app),
combines the three techniques. Its `AgentApp` implementation:

```rust
impl AgentApp for DemoApp {
    fn snapshot(&self, cx: &SnapshotCtx<'_>) -> Snapshot {
        // Registered widgets describe themselves; add domain state on top.
        Snapshot::new()
            .nodes(cx.registry_nodes())
            .with_data(&serde_json::json!({
                "tasks": self.tasks.iter().map(|t| {
                    serde_json::json!({ "text": t.text, "done": t.done })
                }).collect::<Vec<_>>(),
                "total_added": self.total_added,
            }))
    }

    fn dispatch(&mut self, action: &Action, _ctx: &egui::Context) -> ActionResult {
        match action.name() {
            "add_task" => {
                // Optional args override the text field, mirroring typing + click.
                if let Some(text) = action.args().and_then(|a| a.as_str()) {
                    self.new_task = text.to_owned();
                }
                self.add_task();
                ActionResult::with(&self.tasks.len())
            }
            "clear_done" => {
                self.clear_done();
                ActionResult::ok()
            }
            _ => ActionResult::Unhandled,
        }
    }
}
```

Its UI draws registered widgets with the ids `new_task`, `add`, `show_done`, `clear_done`, and
one checkbox per task, named `task_` and the task's index: `task_0`, `task_1`. It also calls
`widgets::expose(ui.ctx(), "task_count", ...)`.

To run it from a clone of the repository:

```console
$ DEMO_AGENT=1 cargo run -p demo_app
```

On Linux and macOS it serves the socket `/tmp/uipilot_egui_demo.sock`. On Windows it serves the
pipe `uipilot_egui_demo`, so replace `--socket /tmp/uipilot_egui_demo.sock` with
`--pipe uipilot_egui_demo` in the commands that follow.

An agent can add a task in two ways. The first way acts as a person does, through the widgets:

```console
$ uipilot --socket /tmp/uipilot_egui_demo.sock set-value '{"id":"new_task"}' '"Write docs"'
$ uipilot --socket /tmp/uipilot_egui_demo.sock invoke click --target '{"id":"add"}'
```

The second way calls the verb. `dispatch` returns the new task count as the result:

```console
$ uipilot --socket /tmp/uipilot_egui_demo.sock invoke add_task --args '"Review docs"' --quiet
{
  "invoked": {
    "result": 2
  }
}
```

Both ways run the same `add_task` method. Then the agent checks the state through the three
channels the demo provides:

```console
$ uipilot --socket /tmp/uipilot_egui_demo.sock query '{"id":"task_count"}'
$ uipilot --socket /tmp/uipilot_egui_demo.sock set-value '{"id":"task_0"}' 'true'
$ uipilot --socket /tmp/uipilot_egui_demo.sock wait-for '{"data_eq":{"pointer":"/tasks/0/done","value":true}}'
$ uipilot --socket /tmp/uipilot_egui_demo.sock invoke clear_done
```

The demo's `snapshot` doesn't add `cx.event_nodes()` or the AccessKit nodes, so its snapshot
holds the registered widgets and the `data` payload only.

## Related pages

- [Make widgets addressable](widgets.md): the widget side of the snapshot and of actions.
- [How a command runs](../guide/how-commands-run.md): the order of handlers and how a response
  settles.
- [Commands, responses, and errors](../reference/commands.md): every command and error in JSON.
- [Test an egui app with TestHarness](testing.md): test `snapshot` and `dispatch` without a
  socket.
