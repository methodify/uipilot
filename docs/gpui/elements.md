---
title: Make elements addressable
description: Mark up GPUI elements so an agent can find them, read and set their state, and act on them, with every element action and built-in verb of uipilot_gpui.
---

# Make elements addressable

This page shows how to mark up GPUI elements so that an agent can find them, read their state,
and act on them. It also lists everything an agent can do to an element in a `uipilot_gpui` app,
and the built-in verbs that need no element: `key`, `type`, `action`, `windows`, and
`target_window`.

The command-line examples use the GPUI demo app and its socket, `/tmp/uipilot_gpui_demo.sock`. To
start the demo, run `GPUI_DEMO_AGENT=1 cargo run --example demo` in the `uipilot_gpui/` directory
of the [repository](https://github.com/methodify/uipilot).

## What the agent sees

The agent reads the accessibility tree that GPUI builds for each window. An element becomes a
node in that tree when it has both:

- an element id, set with `.id(...)`
- a role, set with `.role(...)`

An element with no role is invisible to the agent. No per-widget registration exists: the
accessibility properties are the whole interface, and the same properties serve screen readers.

```rust
use uipilot_gpui::gpui::{Role, div, prelude::*};

div()
    .id("save")
    .role(Role::Button)
    .accessibility_id("save") // what {"id": "save"} matches
    .aria_label("Save") // what {"label": "Save"} matches
    .on_click(cx.listener(|this, _, _, cx| this.save(cx)))
    .child("Save")
```

## Stable names

| Property | Node field | Selector that matches it |
|---|---|---|
| `.accessibility_id("save")` | `id` | `{"id": "save"}` |
| `.aria_label("Save")` | `label` | `{"label": "Save"}` |
| `.role(Role::Button)` | `role` | `{"role": {"role": "button"}}`, or `{"role": {"role": "button", "name": "Save"}}` |

Use `accessibility_id` for every element that an agent or a test addresses more than once. It
doesn't change when the visible text changes. Keep each id unique within a window: a command that
needs one element fails with `ambiguous_selector` when its selector matches two.

The element id from `.id(...)` is not the node's `id`. Only `accessibility_id` sets it.

Every node also has a `node_id`, which is the AccessKit node id as a string. The selector
`{"node": "<node_id>"}` matches it. Node ids are valid within one session only.

### How labels are filled

When an element has no `aria_label`, `uipilot_gpui` still fills `label` in two cases:

- A `Role::Label` element takes its text as its label.
- An element whose role is named from its content takes the text inside it, joined with spaces.
  These roles are `Button`, `CheckBox`, `RadioButton`, `Switch`, `Link`, `MenuItem`,
  `MenuItemCheckBox`, `MenuItemRadio`, `Tab`, `ListItem`, `ListBoxOption`, `TreeItem`, `Cell`,
  `GridCell`, `ColumnHeader`, `RowHeader`, and `Heading`.

A text child that only repeats its parent's label is left out of the snapshot. That way
`{"label": "Save"}` matches the button and not also the text inside it.

### How roles are named

| GPUI role | `role` in the snapshot |
|---|---|
| `Role::Button` | `button` |
| `Role::CheckBox` | `checkbox` |
| `Role::TextInput`, `Role::MultilineTextInput` | `text_input` |
| `Role::Slider` | `slider` |
| `Role::Label` | `label` |
| `Role::Window` | `window` |
| Any other role | The variant name in lower case, for example `switch`, `application`, `listitem` |

These are the names `uipilot_egui` uses, so one selector works against either toolkit.

## Expose state

| To expose | Use | What the agent gets |
|---|---|---|
| A text value | `.aria_value(...)` | `value` as a string |
| A number | `.aria_numeric_value(...)`, with `.aria_min_numeric_value(...)` and `.aria_max_numeric_value(...)` | `value` as a number; `min` and `max` in `attrs` |
| A toggle state | `.aria_toggled(Toggled::True)` or `Toggled::False` | `value` as `true` or `false`. `Toggled::Mixed` gives the string `"mixed"` |
| A value the agent can set | `.on_a11y_action(accesskit::Action::SetValue, ...)` | `set_value` in the node's `actions` |
| A toggle the agent can set | `.aria_toggled(...)` plus `.on_click(...)` | `set_value` with `true` or `false` clicks the element only when the state differs |
| A text input | `Role::TextInput` on an element that registers a GPUI input handler | `set_value` with a string replaces the whole text |
| Expanded or selected state | `.aria_expanded(...)`, `.aria_selected(...)` | `expanded` and `selected` in `attrs` |

When an element has more than one kind of value, `value` holds the toggle state first, then the
number, then the text.

A switch that the agent can read and set:

```rust
div()
    .id("dark")
    .role(Role::Switch)
    .accessibility_id("dark")
    .aria_label("Dark mode")
    .aria_toggled(if self.dark { Toggled::True } else { Toggled::False })
    .on_click(cx.listener(|this, _, _, cx| {
        this.dark = !this.dark;
        cx.notify();
    }))
```

A slider that says how to set its value. The listener gets the value as
`accesskit::ActionData::NumericValue` when the agent sends a number:

```rust
div()
    .id("volume")
    .role(Role::Slider)
    .accessibility_id("volume")
    .aria_label("Volume")
    .aria_numeric_value(self.volume)
    .aria_min_numeric_value(0.0)
    .aria_max_numeric_value(10.0)
    .on_a11y_action(accesskit::Action::SetValue, {
        let this = cx.entity().downgrade();
        move |data, _, cx| {
            let Some(accesskit::ActionData::NumericValue(value)) = data else {
                return;
            };
            let value = value.clamp(0.0, 10.0);
            this.update(cx, |this, cx| {
                this.volume = value;
                cx.notify();
            })
            .ok();
        }
    })
```

`Role`, `Toggled`, and `accesskit` come from `uipilot_gpui::gpui`.

A text input needs `Role::TextInput`, a focus handle tracked with `.track_focus(...)`, and an input
handler registered with `window.handle_input(...)` during paint. The handler is the one GPUI uses
for the platform's input method, so an input that accepts typed text already has it. Add
`.aria_value(...)` with the current text so that the agent can read it. The demo's `TextField` in
[`uipilot_gpui/examples/demo/view.rs`](https://github.com/methodify/uipilot/blob/master/uipilot_gpui/examples/demo/view.rs)
is a complete example.

`gpui` 0.3 has no disabled state in its accessibility API, so with that engine `enabled` is
`true` on every node. `gpui-fast` adds `.aria_disabled(true)`. An element that sets it has
`"enabled": false` in the snapshot, and `invoke` or `set_value` on it fails with
`action_rejected`.

## How `set_value` resolves

The `set_value` command takes a target and a value:

```json
{"set_value": {"target": {"id": "volume"}, "value": 8.5}}
```

```console
$ uipilot --socket /tmp/uipilot_gpui_demo.sock set-value '{"id":"volume"}' 8.5
$ uipilot --socket /tmp/uipilot_gpui_demo.sock set-value '{"id":"dark"}' true
$ uipilot --socket /tmp/uipilot_gpui_demo.sock set-value '{"id":"name"}' '"Ada"'
```

On the command line, the value is JSON, so a string needs its own double quotes inside the shell
quotes.

Your app's `dispatch` sees the command first; see
[Add app state and custom verbs](app-state-and-verbs.md). If it returns `Unhandled`, the agent
takes the first of these steps that applies:

1. **The node lists `set_value` in `actions`.** The agent sends AccessKit `SetValue` to the
   element's listener. A JSON string arrives as `ActionData::Value`, a number as
   `ActionData::NumericValue`, and a boolean as `ActionData::Value` holding `"true"` or `"false"`.
   Any other JSON type fails with `bad_args`.
2. **The value is a boolean, and the node's `value` is a boolean.** The agent clicks the element
   when the two differ, and does nothing when they are equal.
3. **The value is a string or a number.** The agent treats the element as a text input. It focuses
   the element, clicks it if focus didn't arrive, then replaces the whole text through GPUI's
   input handler. A number is written as its decimal text. Setting a value twice replaces the
   text; it doesn't append.

Anything else fails with `not_supported`. Step 3 also fails with `not_supported` when no text
input took focus, or when the input handler doesn't report its text. To fix either case, register
`on_a11y_action(accesskit::Action::SetValue, ...)` on the element, or handle `set_value` in your
app's `dispatch`.

## Actions on an element

An `invoke` command with a target acts on one element:

```json
{"invoke": {"target": {"id": "increment"}, "action": "click"}}
```

```console
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke click --target '{"id":"increment"}'
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke scroll --target '{"id":"volume"}' --args '{"dx":0,"dy":-120}'
```

The selector must match one element. No match fails with `target_not_found`.

| Action | Arguments | Effect | Needs |
|---|---|---|---|
| `click` (or `press`) | none | Sends AccessKit `Click`. GPUI runs the element's click handling. It does no hit test, so it also reaches an element that another element covers | Nothing more |
| `click` with `modifiers` or `"mouse": true` | `{"modifiers": ["shift"]}` or `{"mouse": true}` | The same as `mouse_click` | The node has a `rect` |
| `mouse_click` | optional `modifiers` | A left-button press and release at the element's centre, through GPUI's hit test. A covered element doesn't receive it, as with a person's click | The node has a `rect` |
| `drag` | `{"to": <selector>}` or `{"to": {"x": 200, "y": 80}}`; optional `modifiers` | Presses the left button at the element's centre, moves to the destination in eight steps, and releases there. The destination must be in the same window | The node has a `rect` |
| `drop_files` | `{"paths": ["/tmp/a.sql"]}` | Drops files from outside the window onto the element's centre | The node has a `rect` |
| `focus` | none | Moves keyboard focus to the element | Nothing more |
| `blur` | none | Removes keyboard focus | Nothing more |
| `double_click` | none | Mouse events at the element's centre | The node has a `rect` |
| `right_click` | none | A right-button press and release at the element's centre | The node has a `rect` |
| `hover` | none | A mouse move to the element's centre | The node has a `rect` |
| `scroll` | `{"dx": 0, "dy": -120}`, in pixels; a missing key counts as 0 | A scroll event at the element's centre | The node has a `rect` |
| `increment`, `decrement` | none | Sends the AccessKit action of that name | The node lists it in `actions` |
| `expand`, `collapse` | none | Sends the AccessKit action of that name | The node lists it in `actions` |
| `scroll_into_view`, `scroll_up`, `scroll_down`, `scroll_left`, `scroll_right` | none | Sends the AccessKit action of that name | The node lists it in `actions` |
| `show_context_menu`, `show_tooltip`, `hide_tooltip` | none | Sends the AccessKit action of that name | The node lists it in `actions` |
| `replace_selected_text` | A bare string, such as `"new text"` | Sends the AccessKit action with the string as its data | The node lists it in `actions` |
| `set_value` | A bare string, number, or boolean | Sends AccessKit `SetValue`. Prefer the `set_value` command, which also handles toggles and text inputs | The node lists it in `actions` |

Every pointer action (`mouse_click`, `double_click`, `right_click`, `hover`, `scroll`, `drag`)
takes an optional `modifiers` list: the keys held during the action. The names are `shift`,
`ctrl`, `alt`, `cmd`, `fn`, and `secondary`, which is `cmd` on macOS and `ctrl` elsewhere. An
unknown name fails with `bad_args`.

```console
$ uipilot --socket /tmp/myapp.sock invoke click --target '{"id":"row_3"}' --args '{"modifiers":["shift"]}'
$ uipilot --socket /tmp/myapp.sock invoke drag --target '{"id":"tab_2"}' --args '{"to":{"id":"right_group"}}'
$ uipilot --socket /tmp/myapp.sock invoke drop_files --target '{"id":"editor"}' --args '{"paths":["/tmp/query.sql"]}'
```

On macOS, a person's ctrl-click is a right click: the system turns it into a right-button press
before the app sees it. The agent's events enter after that step, so a `click` with
`"modifiers": ["ctrl"]` reaches the element as a left click with ctrl held, which no person's
click on a Mac does. On macOS, use `right_click` for a context menu, and `secondary` for the
click that adds to a selection.

`mouse_click`, `drag`, `drop_files`, and `modifiers` are new in 0.6.0. `drag` and `drop_files`
draw a frame between their steps, so drop highlights and drop targets are current when the
release arrives.

A node lists an action in `actions` when the element registered a listener for it with
`.on_a11y_action(...)`, or when GPUI handles it for that element. Read the node's `actions`
before you send one of the actions in the lower rows.

Errors:

| Situation | Error kind |
|---|---|
| The action name is none of the names in the table | `unknown_action` |
| The name is an AccessKit action, and the node doesn't list it | `not_supported`; the detail lists what the node supports |
| A pointer action on a node with no `rect` | `not_supported` |
| The selector matches nothing | `target_not_found` |
| The selector matches more than one element | `ambiguous_selector` |
| The app runs with `read_only` set | `read_only` |

[Commands, responses, and errors](../reference/commands.md) describes the error format.

## Built-in verbs with no target

An `invoke` command with no target, or a `custom` command, calls a verb. Your app's `dispatch`
sees it first. If `dispatch` returns `Unhandled`, the agent tries these five names. Any other name
fails with `unknown_action`.

| Verb | Arguments | Effect | Result |
|---|---|---|---|
| `key` | `{"keys": "ctrl-s"}` | Presses keystrokes in GPUI's keystroke syntax. Separate a sequence with spaces, as in `"g g"` | `{"handled": true}` or `{"handled": false}`: whether GPUI handled the last keystroke |
| `type` | `{"text": "select 1"}` | Types the text into the focused element, one character at a time. A newline presses Enter, and a tab presses Tab | none |
| `action` | `{"name": "editor::Save"}`, with an optional `"data"` field | Builds a registered GPUI action by name and dispatches it, as a key binding would | none |
| `windows` | none | Lists the open windows | An array of `{"id", "title", "active", "targeted"}` |
| `target_window` | `{"id": "window:4294967297"}` or `{"title": "Results"}` | Scopes later commands to one window. Send neither to clear the scope | none |

For `key`, `type`, and `action`, `args` can also be a bare string in place of the object:
`"ctrl-s"` means `{"keys": "ctrl-s"}`. `target_window` accepts a bare window id the same way.

```console
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke focus --target '{"id":"name"}'
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke type --args '{"text":"Ada"}'
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke key --args '{"keys":"ctrl-s"}'
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke windows
```

The same `type` call as a raw command:

```json
{"invoke": {"action": "type", "args": {"text": "Ada"}}}
```

`key`, `type`, and `action` go to one window: the window chosen with `target_window`, or else the
active window, or else the first open window. With no window open, they fail with
`target_not_found`.

Errors: `key` fails with `bad_args` when `keys` is missing, empty, or not a valid keystroke. `type`
fails with `bad_args` when `text` is missing. `action` fails with `bad_args` when `name` is
missing or GPUI can't build the action.

To type into a text input, prefer `set_value` when you want to replace the whole text. Use `focus`
followed by `type` when the keystrokes themselves matter.

## Several windows

The snapshot has one `window` node per open window. Each holds that window's elements as
`children`.

| Field of a `window` node | Meaning |
|---|---|
| `id` | `window:<n>`, where `<n>` is GPUI's window id. The number is often large, as in `window:4294967297`. Read it from the snapshot or from the `windows` verb |
| `label` | The window title. Absent when the title is empty |
| `focused` | `true` when the window is active |
| `rect` | `[0, 0, width, height]` in logical pixels |

A command that acts on an element resolves its selector like this:

1. With no targeted window, the selector searches every window.
2. If it matches one element, that element is the target.
3. If it matches more than one, and exactly one of the matches is in the active window, that
   match wins.
4. Otherwise the command fails with `ambiguous_selector`.

To remove the ambiguity for one command, scope the selector to a window with `within`. A window
node matches by its id, or by its role and title:

```console
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke click --target '{"within":{"scope":{"role":{"role":"window","name":"Results"}},"target":{"id":"increment"}}}'
```

To remove it for a run of commands, list the windows and target one:

```console
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke windows
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke target_window --args '{"id":"window:4294967298"}'
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke click --target '{"id":"increment"}'
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke target_window
```

The `windows` result has one entry per window. `title` is `null` for a window with no title:

```json
[
  {"id": "window:4294967297", "title": "Editor", "active": true, "targeted": false},
  {"id": "window:4294967298", "title": null, "active": false, "targeted": true}
]
```

While a window is targeted:

- `invoke` and `set_value` with a target search only that window.
- `key`, `type`, `action`, and `screenshot` go to that window.
- `snapshot`, `query`, and `wait_for` still cover every window.

`target_window` with an id or a title that no open window has fails with `target_not_found`, and
a title that several windows share fails with `ambiguous_selector`. The last command in the
example clears the scope.

The title is the one the app set, in `WindowOptions` or later with `set_window_title`. Before
0.6.0, titles were empty on Windows.

## Node `attrs` that GPUI fills

A node's `attrs` object holds state that has no field of its own. Each key is present only when
the element sets it.

| Key | Type | Set with |
|---|---|---|
| `expanded` | boolean | `.aria_expanded(...)` |
| `selected` | boolean | `.aria_selected(...)` |
| `description` | string | `.aria_description(...)` |
| `placeholder` | string | `.aria_placeholder(...)` |
| `keyboard_shortcut` | string | `.aria_keyshortcuts(...)` |
| `level` | number | `.aria_level(...)` |
| `min` | number | `.aria_min_numeric_value(...)` |
| `max` | number | `.aria_max_numeric_value(...)` |

A node's `rect` is `[min_x, min_y, max_x, max_y]` in logical pixels, relative to its window.
[Snapshot format](../reference/snapshot.md) describes every node field.

## A worked example: the demo view

The demo app in
[`uipilot_gpui/examples/demo/`](https://github.com/methodify/uipilot/tree/master/uipilot_gpui/examples/demo)
has one of each kind of element:

| `id` | Role | What it shows | What an agent does with it |
|---|---|---|---|
| `increment` | `button` | A click handler | `invoke click` |
| `reset` | `button` | A click handler that also emits an event | `invoke click` |
| `count` | `label` | Text that changes | `query`, or wait with a predicate |
| `dark` | `switch` | `aria_toggled` plus `on_click` | `set-value '{"id":"dark"}' true` |
| `volume` | `slider` | `aria_numeric_value` plus a `SetValue` listener | `set-value '{"id":"volume"}' 8.5` |
| `name` | `text_input` | A GPUI input handler | `set-value '{"id":"name"}' '"Ada"'`, or `focus` then `type` |
| `greeting` | `label` | Text derived from `name` | `query` |

A session against it:

```console
$ uipilot --socket /tmp/uipilot_gpui_demo.sock snapshot
$ uipilot --socket /tmp/uipilot_gpui_demo.sock invoke click --target '{"id":"increment"}'
$ uipilot --socket /tmp/uipilot_gpui_demo.sock set-value '{"id":"name"}' '"Ada"'
$ uipilot --socket /tmp/uipilot_gpui_demo.sock query '{"id":"greeting"}'
$ uipilot --socket /tmp/uipilot_gpui_demo.sock wait-for '{"value_eq":{"target":{"id":"volume"},"value":5.0}}' --timeout 2000
```

After `set-value` on `name`, the `greeting` node's `label` is `"Hello, Ada"`.

On Windows, the demo serves the pipe `uipilot_gpui_demo`: pass `--pipe uipilot_gpui_demo` in place
of `--socket /tmp/uipilot_gpui_demo.sock`.

## Next steps

- [Add app state and custom verbs](app-state-and-verbs.md): state and operations that aren't an
  element.
- [Selectors and predicates](../reference/selectors-and-predicates.md): every selector and
  `wait_for` predicate.
- [Drive an app from the command line](../guide/cli.md): every `uipilot` verb and option.
