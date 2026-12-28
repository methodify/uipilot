---
title: Snapshot format
description: What a uipilot snapshot contains. Every node field, the role strings, attrs keys, event nodes, the shape each toolkit produces, and how to build nodes in Rust.
---

# Snapshot format

A snapshot is the structured view of an app that an agent reads in place of a screenshot. This
page describes every field, so you can read any snapshot an app returns, and shows how to build
nodes by hand in Rust.

A snapshot is the response to the `snapshot` command. It is also attached to the responses of
`invoke`, `set_value`, `wait_for`, and `custom`, unless the call or the app turns that off. See
[Commands, responses, and errors](commands.md). The Rust types are in
[`uipilot_core/src/snapshot.rs`](https://github.com/methodify/uipilot/blob/master/uipilot_core/src/snapshot.rs).

## The shape

```json
{
  "nodes": [
    {"id": "add", "role": "button", "label": "Add", "enabled": true, "actions": ["click"]}
  ],
  "data": {"total_added": 0}
}
```

| Field | Type | Absent when | Meaning |
|---|---|---|---|
| `nodes` | array of nodes | Never | The UI and state nodes. Nodes can nest through `children`, so this is a list of trees. |
| `data` | any JSON value | The app attached none | Free-form state the app chose to expose. Its shape is up to the app. Read it with the `data_eq` predicate or directly. |

## Node fields

Only `role` and `enabled` are always present. Every other field is left out when it has no value;
it is never `null`.

| Field | Type | Absent when | Meaning |
|---|---|---|---|
| `id` | string | The developer assigned none | A stable name the developer assigned. The `{"id": ...}` selector matches it. |
| `role` | string | Never | What kind of thing the node is, for example `"button"`. See "Roles". |
| `label` | string | The node has no name | The accessible name or the visible text. The `{"label": ...}` selector matches it. |
| `value` | any JSON value | The node has no value | The current value: a string for text, a number for a slider, a boolean for a checkbox or toggle, or any JSON for app state. |
| `enabled` | boolean | Never | `false` when the widget is disabled. |
| `focused` | boolean | It is `false` | `true` when the node has keyboard focus. On a GPUI `window` node, `true` when the window is active. |
| `actions` | array of strings | It is empty | The action names the node supports, for example `["click"]`. |
| `rect` | array of four numbers | The bounds are unknown | The bounds as `[min_x, min_y, max_x, max_y]`. See "Coordinates". |
| `node_id` | string | The node did not come from the accessibility tree | The AccessKit node id. The `{"node": ...}` selector matches it. |
| `attrs` | object | It is empty | Extra state that has no field of its own. See "`attrs` keys". |
| `children` | array of nodes | It is empty | Nested nodes. |

`node_id` is a JSON string, not a number. AccessKit node ids use the full unsigned 64-bit range,
and JSON parsers that read numbers as 64-bit floats corrupt values above 2^53. This is an
invariant of the wire format.

When you read a snapshot, treat a missing `focused` as `false` and a missing `actions` or
`children` as empty.

### Coordinates

| Source of the node | Units | Origin |
|---|---|---|
| `uipilot_egui` registered widgets | egui points (logical pixels) | Top left of the egui viewport |
| `uipilot_egui` AccessKit nodes | Physical pixels | Top left of the egui viewport |
| `uipilot_gpui` elements and windows | Logical pixels | Top left of the window |

You don't need `rect` to act on a node. Commands take selectors, not coordinates. `rect` is there
for layout checks and for relating a node to a screenshot.

## Roles

`role` is an open string. Nine values are defined as constants in `uipilot_core::roles` and mean
the same thing in both toolkits:

| Role | Constant | Meaning |
|---|---|---|
| `button` | `roles::BUTTON` | A button. In egui, a collapsing header is also a `button`. |
| `checkbox` | `roles::CHECKBOX` | A checkbox. `value` is a boolean. |
| `text_input` | `roles::TEXT_INPUT` | A single-line or multi-line text field. `value` is its text. |
| `slider` | `roles::SLIDER` | A slider. `value` is a number. |
| `label` | `roles::LABEL` | Static text. The text is in `label`. |
| `value` | `roles::VALUE` | A named piece of app state that is not a widget. |
| `window` | `roles::WINDOW` | A window. |
| `event` | `roles::EVENT` | A domain event the app emitted. See "Event nodes". |
| `unknown` | `roles::UNKNOWN` | Reserved for a node whose kind is not known. |

A node read from the accessibility tree whose AccessKit role is not in this table gets the
AccessKit role name in lower case with no separators: `Role::Switch` becomes `switch`,
`Role::Application` becomes `application`, `Role::MenuItem` becomes `menuitem`, and
`Role::RadioButton` becomes `radiobutton`. An app can also use any role string of its own in the
nodes it builds.

## `attrs` keys

`attrs` holds state that has no dedicated field. `uipilot_gpui` fills these keys from the
accessibility tree, each only when the element has that property:

| Key | Type | Meaning |
|---|---|---|
| `expanded` | boolean | Whether a collapsible element is open. |
| `selected` | boolean | Whether the element is selected. |
| `description` | string | The accessible description. |
| `placeholder` | string | The placeholder text of an input. |
| `keyboard_shortcut` | string | The element's keyboard shortcut. |
| `level` | unsigned integer | The heading or tree level. |
| `min` | number | The lowest numeric value. |
| `max` | number | The highest numeric value. |

`uipilot_egui` does not fill `attrs`. In either toolkit, an app can add its own keys with
`Node::with_attr`. `attrs` was added in 0.5.0; a client that doesn't know it can ignore it.

## Event nodes

An app can emit named events for moments an agent should notice, such as a finished job. The app
keeps the most recent 256. Each one is a node:

```json
{
  "id": "event:0",
  "role": "event",
  "label": "reset",
  "value": {"data": {"count": 0}, "name": "reset", "seq": 0},
  "enabled": true
}
```

| Field | Content |
|---|---|
| `id` | `event:` followed by the sequence number. |
| `role` | `event`. |
| `label` | The event name. |
| `value.seq` | The sequence number. It starts at 0 and goes up by one for each event the app emits, of any name. |
| `value.name` | The event name again. |
| `value.data` | The JSON payload the app passed. |

Event nodes are in emission order, oldest first. When the buffer is full, the oldest event is
dropped; sequence numbers are not reused. The default snapshot of both toolkits ends with the
event nodes. An app that writes its own snapshot includes them only if it adds them.

To read events, query `{"role": {"role": "event"}}`. To wait for one, see the recipes in
[Selectors and predicates](selectors-and-predicates.md).

## What each toolkit puts in a snapshot

An app can replace or extend the default snapshot, so the app decides the final content. These
are the defaults.

### `uipilot_egui`

The default snapshot is a flat list, in this order:

1. **Registered widgets.** One node for each call to a helper in `uipilot_egui::widgets` during
   the last completed frame, in draw order. Each has the `id` you passed, and no `node_id`.
2. **AccessKit nodes**, when the app is built with the `accesskit-introspection` feature. These
   are the nodes of the accessibility tree egui builds, nested as in that tree. Each has a
   `node_id` and no `id`. Text is mirrored into `label` for `label` nodes. `actions` can hold
   `click`, `focus`, `set_value`, `increment`, and `decrement`.
3. **Event nodes.**

With both sources on, a widget drawn with a helper appears twice: once as a registered node with
its `id`, and once as an AccessKit node with its `node_id`. A `label` selector then matches both.
For `query`, expect two nodes. For `invoke` and `set_value`, the registered-widget lookup finds
the selector ambiguous, and uipilot then resolves it in the AccessKit tree, where the widget
appears once.

Only the root viewport is covered. See
[Screenshots, viewports, and troubleshooting](../egui/screenshots-and-viewports.md).

The registered-widget helpers produce these nodes:

| Helper | `role` | `label` | `value` | `actions` |
|---|---|---|---|---|
| `widgets::button` | `button` | The button text | none | `click` |
| `widgets::checkbox` | `checkbox` | The checkbox text | boolean | `click`, `set_value` |
| `widgets::text_edit_singleline`, `widgets::text_edit_multiline` | `text_input` | none | string | `set_value` |
| `widgets::slider` | `slider` | none | number (float) | `set_value` |
| `widgets::label` | `label` | The text | none | none |
| `widgets::expose` | `value` | none | Any JSON | none |

[Make widgets addressable](../egui/widgets.md) explains how to use them.

### `uipilot_gpui`

The default snapshot has:

1. **One `window` node for each open window.** Its `id` is `window:` followed by GPUI's window
   id, its `label` is the window title when there is one, `focused` says whether the window is
   active, and `rect` is `[0, 0, width, height]`. Its `children` are the window's accessibility
   tree, nested as GPUI built it.
2. **Event nodes.**

An element is in the tree when it has an accessibility role. For each element:

- `id` is its `accessibility_id`.
- `label` is its accessible name. A button, checkbox, radio button, switch, link, menu item, tab,
  list item, list box option, tree item, cell, column or row header, or heading with no name of
  its own takes the text of its content.
- `value` is the toggle state as a boolean (or the string `"mixed"`), else the numeric value,
  else the text value.
- `actions` lists the AccessKit actions the element listens for.
- A text child that only repeats its parent's label is left out, so that a `label` selector
  matches one node.

[Make elements addressable](../gpui/elements.md) explains how to give elements roles, ids, and
values.

## A full example for each toolkit

Both examples are the output of the `snapshot` command against the demo apps in the repository,
right after start.

### The egui demo

The demo is a task list. Its snapshot holds the registered widgets and a `data` payload. It
writes its own `snapshot` method that leaves out AccessKit nodes and events.

```json
{
  "nodes": [
    {
      "id": "new_task",
      "role": "text_input",
      "value": "",
      "enabled": true,
      "actions": ["set_value"],
      "rect": [0.0, 24.0, 280.0, 44.0]
    },
    {
      "id": "add",
      "role": "button",
      "label": "Add",
      "enabled": true,
      "actions": ["click"],
      "rect": [288.0, 24.0, 327.5, 44.0]
    },
    {
      "id": "show_done",
      "role": "checkbox",
      "label": "Show done",
      "value": false,
      "enabled": true,
      "actions": ["click", "set_value"],
      "rect": [0.0, 47.0, 82.375, 67.0]
    },
    {
      "id": "clear_done",
      "role": "button",
      "label": "Clear done",
      "enabled": true,
      "actions": ["click"],
      "rect": [0.0, 70.0, 78.46875, 90.0]
    },
    {
      "id": "task_count",
      "role": "value",
      "value": 0,
      "enabled": true
    }
  ],
  "data": {
    "tasks": [],
    "total_added": 0
  }
}
```

After one task is added, a node `{"id": "task_0", "role": "checkbox", "label": "write docs", ...}`
appears before `task_count`, and `data.tasks` holds `{"done": false, "text": "write docs"}`.

### The GPUI demo

The demo has a counter, a switch, a slider, and a text field. Its snapshot is the default one
plus a `value` node and a `data` payload.

```json
{
  "nodes": [
    {
      "id": "window:4294967297",
      "role": "window",
      "enabled": true,
      "rect": [0.0, 0.0, 480.0, 320.0],
      "children": [
        {
          "role": "application",
          "enabled": true,
          "rect": [0.0, 0.0, 480.0, 320.0],
          "node_id": "16811438586169914814",
          "children": [
            {
              "id": "increment",
              "role": "button",
              "label": "Increment",
              "enabled": true,
              "actions": ["click"],
              "rect": [16.0, 16.0, 114.0, 50.0],
              "node_id": "14529614299240834936"
            },
            {
              "id": "count",
              "role": "label",
              "label": "Count: 0",
              "enabled": true,
              "rect": [126.0, 20.0, 187.0, 46.0],
              "node_id": "13704720469428699029"
            },
            {
              "id": "reset",
              "role": "button",
              "label": "Reset",
              "enabled": true,
              "actions": ["click"],
              "rect": [199.0, 16.0, 264.0, 50.0],
              "node_id": "14996937620124691789"
            },
            {
              "id": "dark",
              "role": "switch",
              "label": "Dark mode",
              "value": false,
              "enabled": true,
              "actions": ["click"],
              "rect": [16.0, 62.0, 464.0, 88.0],
              "node_id": "17466033019637497049"
            },
            {
              "id": "volume",
              "role": "slider",
              "label": "Volume",
              "value": 5.0,
              "enabled": true,
              "actions": ["set_value"],
              "rect": [16.0, 100.0, 464.0, 126.0],
              "node_id": "4894509332150059114",
              "attrs": {"max": 10.0, "min": 0.0}
            },
            {
              "id": "name",
              "role": "text_input",
              "label": "Name",
              "value": "",
              "enabled": true,
              "actions": ["focus"],
              "rect": [16.0, 138.0, 256.0, 166.0],
              "node_id": "3403953485738476639"
            },
            {
              "id": "greeting",
              "role": "label",
              "label": "Hello, ",
              "enabled": true,
              "rect": [16.0, 178.0, 464.0, 204.0],
              "node_id": "13667530137397173768"
            }
          ]
        }
      ]
    },
    {
      "id": "clicks",
      "role": "value",
      "value": 0,
      "enabled": true
    }
  ],
  "data": {
    "count": 0,
    "dark": false,
    "name": ""
  }
}
```

Things to see in it:

- The `window` node has no `node_id`; uipilot builds it. Its children come from the
  accessibility tree and have one.
- The `name` text input lists only `focus` in `actions`, yet `set_value` works on it: uipilot
  focuses a text input and replaces its text. `actions` lists what the element declares, and
  `set_value` can do more. See [Make elements addressable](../gpui/elements.md).
- The window and node ids differ from run to run. The `id` strings do not.

## Build nodes in Rust

An app builds nodes when it writes its own `snapshot` method. `Node` and `Snapshot` are in
`uipilot_core` and are re-exported by `uipilot_egui` and `uipilot_gpui`.

Constructors:

| Constructor | Produces |
|---|---|
| `Node::new(role)` | An enabled node with that role and nothing else. |
| `Node::button(id, label)` | Role `button`, actions `["click"]`. |
| `Node::checkbox(id, label, checked)` | Role `checkbox`, a boolean value, actions `["toggle", "set_value"]`. |
| `Node::text_input(id, text)` | Role `text_input`, a string value, actions `["set_value"]`. |
| `Node::slider(id, value)` | Role `slider`, an `f64` value, actions `["set_value"]`. |
| `Node::label(text)` | Role `label`, with the text as the label. |
| `Node::value(id, value)` | Role `value`: a named piece of app state. |

Builder methods, each of which returns the node:

| Method | Sets |
|---|---|
| `with_id(id)` | `id` |
| `with_label(label)` | `label` |
| `with_value(value)` | `value`, from anything that converts into `serde_json::Value` |
| `with_actions(actions)` | `actions`, from an iterator of strings |
| `with_enabled(bool)` | `enabled` |
| `with_focused(bool)` | `focused` |
| `with_rect([f32; 4])` | `rect` |
| `with_attr(name, value)` | One entry of `attrs` |
| `with_children(Vec<Node>)` | `children` |

`Snapshot` methods:

| Method | Does |
|---|---|
| `Snapshot::new()` | Creates an empty snapshot. |
| `.node(node)` | Appends one node. |
| `.nodes(iter)` | Appends several nodes. |
| `.with_data(&value)` | Sets `data` from any `serde::Serialize` value. |
| `.iter()` | Iterates over all nodes, depth first. |
| `.select(&selector)` | Iterates over the nodes a selector matches. |
| `.select_unique(&selector)` | Returns the one matching node, or `AgentError::TargetNotFound` or `AgentError::AmbiguousSelector`. |

An example that needs only `uipilot_core = "0.6"` and `serde_json = "1"` as dependencies:

```rust
use uipilot_core::{roles, Node, Selector, Snapshot};

fn main() {
    let snapshot = Snapshot::new()
        .node(Node::button("save", "Save").with_enabled(false))
        .node(Node::value("unsaved_changes", 3))
        .node(
            Node::new(roles::WINDOW)
                .with_id("settings")
                .with_label("Settings")
                .with_attr("expanded", true)
                .with_children(vec![Node::checkbox("autosave", "Autosave", true)]),
        )
        .with_data(&serde_json::json!({ "document": "notes.txt" }));

    let autosave = snapshot
        .select_unique(&Selector::Id("autosave".into()))
        .unwrap();
    assert_eq!(autosave.value, Some(serde_json::json!(true)));

    println!("{}", serde_json::to_string_pretty(&snapshot).unwrap());
}
```

A node you build this way is something an agent can see. It becomes something an agent can act
on when your `dispatch` handles actions for it. See the app-state pages for
[egui](../egui/app-state-and-verbs.md) and [GPUI](../gpui/app-state-and-verbs.md).

### The `ToSnapshot` trait

`ToSnapshot` is for types that describe themselves as nodes:

```rust
pub trait ToSnapshot {
    fn to_snapshot_nodes(&self) -> Vec<Node>;
    fn to_snapshot(&self) -> Snapshot { /* nodes, no data */ }
}
```

Implement it by hand in either toolkit. `#[derive(Snapshot)]` from `uipilot_macros` implements it
for a struct with named fields, and serves `uipilot_egui` apps only. See
[Add app state and custom verbs](../egui/app-state-and-verbs.md).
