---
title: Make widgets addressable
description: Give egui widgets stable ids with the registered helpers, expose plain egui widgets through AccessKit, and predict the node and actions each widget produces.
---

# Make widgets addressable

This page shows the two ways an egui widget becomes visible to an agent, and the snapshot node
and actions that each way produces. After reading it, you can choose a method for each widget and
predict what an agent sees.

## Two ways a widget becomes visible

| | Registered helpers | AccessKit introspection |
|---|---|---|
| What you change | Draw the widget with a function from `uipilot_egui::widgets`. | Nothing in the UI code. Turn on the `accesskit-introspection` cargo feature. |
| How an agent names the widget | By the stable `id` you chose: `{"id": "submit"}`. | By label, by role, or by node id: `{"label": "Submit"}`. |
| Stability | The id stays the same when the label or layout changes. | A label selector stops matching when the label text changes. Node ids are valid within one session. |
| Best for | Widgets that tests and agents use again and again. | Existing apps, third-party widgets, and discovery. |

You can use both in one app. With both on, a registered widget appears twice in the default
snapshot: once as a registry node that has an `id`, and once as an AccessKit node that has a
`node_id`. Select it by `id` to avoid an ambiguous match.

The examples on this page send commands with the `uipilot` command-line client. The JSON after
`--target` is a selector, and it is the same JSON in every client. See
[Selectors and predicates](../reference/selectors-and-predicates.md).

## Registered widgets

Each helper in `uipilot_egui::widgets` draws the normal egui widget, records a node under your
id for the snapshot, and applies any action that an agent sent to that id.

```rust
use uipilot_egui::widgets;

#[derive(Default)]
struct FormApp {
    name: String,
    subscribed: bool,
    volume: f32,
    submitted: Option<String>,
}

impl uipilot_egui::AgentApp for FormApp {}

fn form_ui(app: &mut FormApp, ui: &mut egui::Ui) {
    widgets::text_edit_singleline(ui, "name", &mut app.name);
    widgets::checkbox(ui, "subscribed", "Subscribe", &mut app.subscribed);
    widgets::slider(ui, "volume", &mut app.volume, 0.0..=100.0);
    if widgets::button(ui, "submit", "Submit").clicked() {
        app.submitted = Some(app.name.clone());
    }
    widgets::label(ui, "status", format!("volume is {}", app.volume));
    widgets::expose(ui.ctx(), "submitted", serde_json::json!(app.submitted));
}
```

With the empty `impl AgentApp`, this app needs no other code: the default `snapshot` lists these
widgets, and the default `dispatch` lets the wrapper drive them.

### What each helper produces

| Helper | Node `role` | Node `label` | Node `value` | Node `actions` |
|---|---|---|---|---|
| `button(ui, id, text)` | `button` | The button text | none | `click` |
| `checkbox(ui, id, text, &mut bool)` | `checkbox` | The checkbox text | `true` or `false` | `click`, `set_value` |
| `text_edit_singleline(ui, id, &mut String)` | `text_input` | none | The text | `set_value` |
| `text_edit_multiline(ui, id, &mut String)` | `text_input` | none | The text | `set_value` |
| `slider(ui, id, &mut N, range)` | `slider` | none | The number | `set_value` |
| `label(ui, id, text)` | `label` | The text | none | none |
| `expose(ctx, id, value)` | `value` | none | Any JSON value | none |

Every node except the one from `expose` also has `enabled`, `focused`, and `rect`. The `rect` is
`[min_x, min_y, max_x, max_y]` in egui points. `expose` draws nothing: it publishes a read-only
piece of state under an id.

The button node from the example looks like this in a snapshot. The `rect` values depend on the
layout:

```json
{
  "id": "submit",
  "role": "button",
  "label": "Submit",
  "enabled": true,
  "actions": ["click"],
  "rect": [8.0, 80.0, 62.0, 100.0]
}
```

For every node field, see [Snapshot format](../reference/snapshot.md).

### How each helper responds to a command

| Command | Widget | Effect |
|---|---|---|
| `invoke` with action `click` or `toggle` | `button` | `clicked()` returns `true` for one frame. |
| `invoke` with action `click` or `toggle` | `checkbox` | Flips the bool. |
| `set_value` with a JSON bool | `checkbox` | Sets the bool. |
| `set_value` with a JSON string | text edit | Replaces the whole text. |
| `set_value` with a JSON number | `slider` | Sets the value, clamped to the slider's range. |

The registry accepts only `click`, `toggle`, and `set_value`. Any other action name on a
registered widget returns `unknown_action`, unless your `dispatch` handles it or the
`accesskit-introspection` feature can.

A registered widget ignores a command it can't apply, and the command still succeeds. Examples:
`set_value` with a string on a slider, `set_value` with a number on a checkbox, or `click` on a
text edit. A text edit that receives a value that isn't a string stores the value's JSON text.
To confirm an action, read the snapshot in the response.

From the command line:

```console
$ uipilot --socket /tmp/myapp.sock set-value '{"id":"name"}' '"Ada"'
$ uipilot --socket /tmp/myapp.sock set-value '{"id":"subscribed"}' 'true'
$ uipilot --socket /tmp/myapp.sock set-value '{"id":"volume"}' '150'
$ uipilot --socket /tmp/myapp.sock invoke click --target '{"id":"submit"}'
```

The third command leaves the slider at `100.0`, the top of its range.

### `WidgetResult`: one code path for people and agents

`button`, `checkbox`, the text edits, and `slider` return a `WidgetResult`:

```rust
pub struct WidgetResult {
    pub response: egui::Response,
    pub triggered: bool,
}
```

- `clicked()` is `true` when a person clicked the widget or an agent sent `click`.
- `changed()` is `true` when a person edited the widget or an agent sent `set_value`.
- `triggered` is `true` only when an agent acted on the widget in this frame.
- `WidgetResult` dereferences to `egui::Response`, so calls such as `.on_hover_text(...)` and
  `.has_focus()` work on it.

Write `if widgets::button(ui, "submit", "Submit").clicked() { ... }` and the same branch runs for
both kinds of input. If you call `.response.clicked()` instead, the branch misses agent clicks.

`label` returns a plain `egui::Response`.

### Register a custom widget

To make your own widget visible and drivable, use the two public functions in
`uipilot_egui::registry`:

```rust
use uipilot_egui::registry::{self, PendingActuation};
use uipilot_egui::Node;

fn favorite_button(ui: &mut egui::Ui, id: &str, on: &mut bool) {
    // An agent's click on this id, if one is waiting.
    let agent_clicked = matches!(
        registry::take_pending(ui.ctx(), id),
        Some(PendingActuation::Click)
    );
    let response = ui.button(if *on { "Remove favorite" } else { "Add favorite" });
    if agent_clicked || response.clicked() {
        *on = !*on;
    }
    registry::register_node(
        ui.ctx(),
        Node::new("toggle")
            .with_id(id)
            .with_value(*on)
            .with_actions(["click", "set_value"]),
    );
}
```

`take_pending` returns `Some(PendingActuation::Click)` for `click` and `toggle`, and
`Some(PendingActuation::SetValue(value))` for `set_value`. Call `register_node` every frame in
which the widget is drawn.

## Choose ids

- **Make ids stable.** An id is a contract with every script and agent that uses the app. Name
  the purpose, such as `save` or `search_query`, and not the position or the label text.
- **Make ids unique within a frame.** For rows in a list, build the id from a key:
  `&format!("task_{i}")`, or better, a key that survives reordering.
- **Expect an id to exist only while its widget is drawn.** A widget inside a closed section or
  an unopened window is not in the snapshot.

If two widgets share an id in one frame, both appear in the snapshot. An action sent to
`{"id": ...}` goes to whichever of them draws first. An action that names them by a label or
role that both share returns `ambiguous_selector`.

## Plain egui widgets through AccessKit

To expose widgets you draw with plain egui calls such as `ui.button("Plus")`, turn on the
feature:

```toml
uipilot_egui = { version = "0.6", features = ["accesskit-introspection"] }
```

Nothing else changes. The wrapper turns on AccessKit in the egui context, reads the
accessibility tree that egui builds on every pass, and adds its nodes to the default snapshot.
To act on a widget, it injects an AccessKit action request into egui's input. That is the path a
screen reader uses.

```rust
#[derive(Default)]
struct PlainApp {
    count: i32,
    dark: bool,
    text: String,
}

impl uipilot_egui::AgentApp for PlainApp {}

fn plain_ui(app: &mut PlainApp, ui: &mut egui::Ui) {
    if ui.button("Plus").clicked() {
        app.count += 1;
    }
    ui.checkbox(&mut app.dark, "Dark mode");
    ui.text_edit_singleline(&mut app.text);
    ui.label(format!("count is {}", app.count));
}
```

An agent drives this app by label and role:

```console
$ uipilot --socket /tmp/myapp.sock invoke click --target '{"label":"Plus"}'
$ uipilot --socket /tmp/myapp.sock set-value '{"label":"Dark mode"}' 'true'
$ uipilot --socket /tmp/myapp.sock set-value '{"role":{"role":"text_input"}}' '"hello"'
$ uipilot --socket /tmp/myapp.sock query '{"label":"count is 1"}'
```

### Actions on AccessKit nodes

| Command | What the wrapper injects |
|---|---|
| `invoke` with action `click` or `toggle` | An AccessKit `Click` request. |
| `invoke` with action `focus` | An AccessKit `Focus` request. |
| `invoke` with action `increment` or `decrement` | An AccessKit `Increment` or `Decrement` request. |
| `set_value` with a JSON number | An AccessKit `SetValue` request with a numeric value. Sliders handle it. |
| `set_value` with a JSON bool | Reads the node's toggle state. If it differs from the value, injects one `Click`. If it is already equal, injects nothing. |
| `set_value` with a JSON string | Text entry, described in the next section. |

Other action names return `unknown_action`. A `set_value` with a bool on a node that has no
toggle state returns `bad_args` with the detail "target is not a toggleable widget". A
`set_value` with `null`, an array, or an object returns `bad_args`.

egui decides what an injected request does. The wrapper doesn't check that the widget changed, so
read the snapshot in the response to confirm.

### How text entry works

egui's `TextEdit` doesn't handle the AccessKit `SetValue` action. To set text on a plain text
edit, the wrapper acts as a person would, over two passes:

1. It injects a `Focus` request for the text edit.
2. On the next pass, it injects select-all, then Backspace, then the new text as a text event.

The command answers after those passes and the normal settle frame, so it takes a few frames
longer than a click. The effects to know about:

- The text edit keeps keyboard focus afterwards.
- The whole text is replaced. There is no append.
- An empty string clears the field.

A text edit from `widgets::text_edit_singleline` doesn't go through this path. The helper writes
the string directly in one frame.

### Nodes, roles, and labels from AccessKit

An AccessKit node has no `id`. It has a `node_id`, and it keeps the tree shape in `children`.
The root window node is left out, so its children are the top-level nodes. egui wraps widgets in
layout containers, which appear as nodes with the role `genericcontainer`, so a widget's node is
usually a few levels down. Selectors search the whole tree, so the depth doesn't matter to a
command.

The checkbox from `ui.checkbox(&mut app.dark, "Dark mode")` produces this node:

```json
{
  "role": "checkbox",
  "label": "Dark mode",
  "value": false,
  "enabled": true,
  "actions": ["click", "focus"],
  "rect": [8.0, 118.0, 89.5, 138.0],
  "node_id": "13451790129473390638"
}
```

The `rect` and `node_id` values differ from app to app. Read them from a snapshot of your app.
One egui widget can produce more than one node: a slider, for example, produces a `slider` node
and a `spinbutton` node for its number field.

| Field | Where it comes from |
|---|---|
| `role` | The AccessKit role, mapped as in the next table. |
| `label` | The AccessKit label. For a `label` node, the text. |
| `value` | The AccessKit text value, or else the numeric value, or else the toggle state as a bool. |
| `enabled` | `false` when AccessKit marks the node disabled. |
| `focused` | `true` for the node that has keyboard focus. |
| `actions` | The subset of `click`, `focus`, `set_value`, `increment`, and `decrement` that the node declares. |
| `rect` | The node's bounds in physical pixels. Registry nodes use egui points. |
| `node_id` | The AccessKit node id, as a string. |

Roles map to the same strings that the registered helpers use:

| AccessKit role | `role` in the snapshot |
|---|---|
| `Button`, `DisclosureTriangle` | `button` |
| `CheckBox` | `checkbox` |
| `TextInput`, `MultilineTextInput` | `text_input` |
| `Slider` | `slider` |
| `Label` | `label` |
| `Window` | `window` |
| Any other role | The AccessKit role name in lower case with no separators. For example, `RadioButton` becomes `radiobutton`. |

Two details matter when you write selectors:

- **Label text.** AccessKit stores the text of a `Label` node in its value, not its label.
  uipilot copies it into `label`, so `{"label": "count is 1"}` matches a `ui.label(...)`. The
  same text is also in the node's `value`.
- **Collapsing headers.** A `CollapsingHeader` is a `button` node with a `click` action. Its
  content is in the tree only while the section is open.

A text edit drawn with `ui.text_edit_singleline` has no label unless you give it one in egui, so
select it by role, or by `node_id`.

### Use AccessKit nodes in your own snapshot

If you write `snapshot` yourself, add the AccessKit nodes with `cx.accesskit_nodes()` or start
from `Snapshot::from_accesskit(cx)`. See
[Add app state and custom verbs](app-state-and-verbs.md).

## Which selector to use

| Selector | JSON | Use it when |
|---|---|---|
| Id | `{"id": "submit"}` | Always, for a registered widget. It is the only selector that stays valid across releases of your app. |
| Label | `{"label": "Submit"}` | You are exploring, or the widget is a plain egui widget with a unique label. |
| Role | `{"role": {"role": "button", "name": "Submit"}}` | You want all nodes of a kind, or a label is shared between kinds. `name` is optional and matches the node's label or id. |
| Node | `{"node": "13451790129473390638"}` | You read `node_id` from a snapshot in this session and the label isn't unique. Node ids are strings in JSON. Don't store them between runs. |

`invoke` and `set_value` need exactly one match. No match returns `target_not_found`, and more
than one returns `ambiguous_selector`. `query` returns every match and never fails for that
reason, so use `query` to see what a selector matches before you act on it.

## Who handles an action

For every `invoke`, `set_value`, and `custom` command, the wrapper tries three handlers in order:

1. Your `AgentApp::dispatch`. If it returns anything other than `ActionResult::Unhandled`, that
   is the answer.
2. The registry of registered widgets, for the actions `click`, `toggle`, and `set_value`. A
   selector `{"id": ...}` always goes here. Other selectors go here when they match exactly one
   snapshot node that has an `id`.
3. AccessKit, when the `accesskit-introspection` feature is on.

Because your `dispatch` runs first, you can replace the behaviour of any widget action. For the
whole lifecycle, see [How a command runs](../guide/how-commands-run.md).

## Disabled widgets and widgets that appear late

**Disabled widgets.** A registered widget inside a disabled `Ui` reports `"enabled": false` and
doesn't accept actions. A command sent to it waits for the grace frames described next, and then
returns `target_not_found`. Check `enabled` in the snapshot first, or wait for the widget:

```console
$ uipilot --socket /tmp/myapp.sock wait-for '{"enabled":{"id":"submit"}}' --timeout 3000
```

AccessKit nodes report `enabled` too. For a plain widget, egui decides what a request to a
disabled widget does.

**Widgets that appear late.** egui redraws the whole UI every frame, so a widget that isn't
drawn doesn't exist. When a command targets `{"id": ...}`, the wrapper doesn't require the
widget to exist yet. It holds the action for `Config::actuation_grace_frames` frames, which is
`2` by default, and the widget takes the action if it is drawn in that time. If no widget with
that id takes the action, the command returns `target_not_found` with the detail `id=<the id>`.

That grace period covers a widget that a previous command is about to reveal. It applies to
`{"id": ...}` selectors on registered widgets only. Label, role, and node selectors resolve
against the last completed frame, so for those, wait first:

```console
$ uipilot --socket /tmp/myapp.sock wait-for '{"exists":{"label":"Inner"}}' --timeout 2000
$ uipilot --socket /tmp/myapp.sock invoke click --target '{"label":"Inner"}'
```

For collapsed sections and other conditional UI, see
[Screenshots, viewports, and troubleshooting](screenshots-and-viewports.md).
