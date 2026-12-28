---
title: Commands, responses, and errors
description: The uipilot wire protocol. The JSON form of all seven commands, every response body, and all eleven error kinds.
---

# Commands, responses, and errors

This page gives the exact JSON of every message in the uipilot wire protocol, so you can write any
command, read any response, and act on any error. The protocol is the same for `uipilot_egui` and
`uipilot_gpui` apps. The Rust types are in
[`uipilot_core/src/protocol.rs`](https://github.com/methodify/uipilot/blob/master/uipilot_core/src/protocol.rs).

If you use the `uipilot` command-line client or the `uipilot-mcp` server, they build these messages
for you. See [Drive an app from the command line](../guide/cli.md) and
[Connect an MCP client](../guide/mcp.md).

## The request and response envelope

A client sends one JSON object per request and gets one JSON object back. On the socket, pipe, and
stdio transports, each object is one line. On the WebSocket transport, each object is one text
frame. See [Configuration and transports](configuration.md) for framing and the auth handshake.

A request has an `id` and a `command`:

```json
{"id": 1, "command": "snapshot"}
```

A response repeats the `id` and has exactly one of `ok` or `err`:

```json
{"id": 1, "ok": {"snapshot": {"nodes": []}}}
```

```json
{"id": 1, "err": {"kind": "target_not_found", "detail": "id=save"}}
```

| Field | Type | Meaning |
|---|---|---|
| `id` | unsigned integer | Chosen by the client. The response carries the same value. |
| `command` | string or object | One of the seven commands on this page. |
| `ok` | object | The response body, when the command succeeded. |
| `err` | object | The error, when the command failed. |

When the app can't parse a request line, it answers with `id` `0` and a `bad_request` error,
because it could not read the request's `id`.

Each connection handles one request at a time: the app reads the next request after it has
answered the previous one.

## Commands at a glance

| Command | JSON form | Successful response | Blocked in read-only mode |
|---|---|---|---|
| `snapshot` | `"snapshot"` | `snapshot` | No |
| `query` | `{"query": {"target": SELECTOR}}` | `nodes` | No |
| `invoke` | `{"invoke": {"action": "...", "target": SELECTOR, "args": ..., "quiet": false}}` | `invoked` | Yes |
| `set_value` | `{"set_value": {"target": SELECTOR, "value": ..., "quiet": false}}` | `value_set` | Yes |
| `wait_for` | `{"wait_for": {"predicate": PREDICATE, "timeout_ms": 5000, "quiet": false}}` | `satisfied` | No |
| `screenshot` | `"screenshot"` | `image` | No |
| `custom` | `{"custom": {"name": "...", "args": ...}}` | `invoked` | Yes |

`SELECTOR` and `PREDICATE` are described in [Selectors and predicates](selectors-and-predicates.md).
The two commands with no fields, `snapshot` and `screenshot`, are bare JSON strings. The other
five are objects with one key, the command name.

## `snapshot`

Returns the full structured view of the app: every node the app exposes, plus the app's free-form
`data` payload if it has one.

```json
{"id": 1, "command": "snapshot"}
```

Response:

```json
{"id": 1, "ok": {"snapshot": {
  "nodes": [
    {"id": "add", "role": "button", "label": "Add", "enabled": true, "actions": ["click"]}
  ],
  "data": {"total_added": 0}
}}}
```

[Snapshot format](snapshot.md) describes every field.

## `query`

Returns every node that matches a selector. Use it to read one value without fetching the whole
snapshot.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `target` | selector | Yes | The nodes to return. |

```json
{"id": 2, "command": {"query": {"target": {"id": "task_count"}}}}
```

Response:

```json
{"id": 2, "ok": {"nodes": [
  {"id": "task_count", "role": "value", "value": 2, "enabled": true}
]}}
```

`query` never fails because of the number of matches. No match gives an empty list, and several
matches give several nodes, in depth-first order.

## `invoke`

Runs a named action. With a `target`, the action applies to one node, for example a click on a
button. With no `target`, the action is a verb of the app itself.

| Field | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `action` | string | Yes | | The action name. |
| `target` | selector | No | none | The node to act on. Must match exactly one node. |
| `args` | any JSON value | No | none | Arguments for the action. |
| `quiet` | boolean | No | `false` | When `true`, the response has no snapshot. |

Click a button:

```json
{"id": 3, "command": {"invoke": {"action": "click", "target": {"id": "add"}}}}
```

Call an app verb with an argument and no echoed snapshot:

```json
{"id": 4, "command": {"invoke": {"action": "add_task", "args": "ship it", "quiet": true}}}
```

Response:

```json
{"id": 4, "ok": {"invoked": {"result": 2}}}
```

The `invoked` body has two optional fields:

| Field | Present when | Meaning |
|---|---|---|
| `result` | The handler returned a value | The value the app's `dispatch` returned, or the result of a built-in verb. |
| `snapshot` | `quiet` is `false` and the app's `Config::post_action_snapshot` is `true` (the default) | The snapshot taken after the UI settled. |

With neither, the body is `{"invoked": {}}`.

The app's own `dispatch` sees the action first. When it doesn't handle the action, the toolkit
crate acts on the target itself. [How a command runs](../guide/how-commands-run.md) explains the
order.

## `set_value`

Sets the value of one node: the text of a text input, the position of a slider, or the state of a
checkbox or toggle.

| Field | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `target` | selector | Yes | | The node to change. Must match exactly one node. |
| `value` | any JSON value | Yes | | The new value. Use a string for text, a number for a slider, and a boolean for a checkbox or toggle. |
| `quiet` | boolean | No | `false` | When `true`, the response has no snapshot. |

```json
{"id": 5, "command": {"set_value": {"target": {"id": "new_task"}, "value": "write docs"}}}
```

Response, with `quiet` set to `true`:

```json
{"id": 5, "ok": {"value_set": {}}}
```

Without `quiet`, the body is `{"value_set": {"snapshot": {...}}}`.

Send the value with its JSON type. `"true"` is a string and sets a text field to the text `true`.
`true` sets a checkbox.

## `wait_for`

Blocks until a predicate over the snapshot holds, or until the timeout passes. Use it in place of
polling with `snapshot`.

| Field | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `predicate` | predicate | Yes | | The condition to wait for. |
| `timeout_ms` | unsigned integer | Yes | | How long to wait, in milliseconds. |
| `quiet` | boolean | No | `false` | When `true`, the response has no snapshot. |

`timeout_ms` is required on the wire. The command-line client and the MCP server fill in 5000
when you leave it out.

```json
{"id": 6, "command": {"wait_for": {
  "predicate": {"value_eq": {"target": {"id": "task_count"}, "value": 2}},
  "timeout_ms": 3000,
  "quiet": true
}}}
```

Response:

```json
{"id": 6, "ok": {"satisfied": {"waited_ms": 0}}}
```

| Field | Meaning |
|---|---|
| `waited_ms` | Milliseconds from when the app started the wait to when the predicate held. `0` means that it already held. |
| `snapshot` | The snapshot in which the predicate held. Present under the same rule as for `invoke`. |

When the timeout passes first, the response is a `timeout` error:

```json
{"id": 6, "err": {"kind": "timeout", "detail": "predicate not satisfied after 3004 ms"}}
```

## `screenshot`

Returns a PNG of the current frame. It is a fallback for cases where the structured snapshot is
not enough. It works only when the app was built with a screenshot feature.

```json
{"id": 7, "command": "screenshot"}
```

Response:

```json
{"id": 7, "ok": {"image": {"format": "png", "width": 800, "height": 600, "data": "iVBORw0KGgo..."}}}
```

| Field | Type | Meaning |
|---|---|---|
| `format` | string | Always `"png"`. |
| `width`, `height` | unsigned integer | Size of the image in pixels. |
| `data` | string | The PNG file, base64-encoded with the standard alphabet. |

When the app can't produce an image, the response is a `not_supported` error. The causes differ
by toolkit:

| Toolkit | Requirement | When it returns `not_supported` |
|---|---|---|
| `uipilot_egui` | The `screenshot` cargo feature, and a backend that renders (eframe with glow or wgpu) | Built without the feature, or the backend delivered no image within 10 frames. The in-process `TestHarness` has no renderer, so it always returns `not_supported`. |
| `uipilot_gpui` | The `screenshot-render` or `screenshot-capture` cargo feature | Built without either feature, or on Linux. GPUI screenshots work on Windows and macOS only. |

See [Screenshots, viewports, and troubleshooting](../egui/screenshots-and-viewports.md) for egui
and [Engines, platforms, and screenshots](../gpui/engines-and-platforms.md) for GPUI.

## `custom`

Calls an app-specific verb by name. It reaches the same handler as an `invoke` with no `target`,
so `{"custom": {"name": "reset", "args": null}}` and `{"invoke": {"action": "reset"}}` do the same
thing.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `name` | string | Yes | The verb name. The app receives it as the action name. |
| `args` | any JSON value | Yes | Arguments for the verb. Send `null` when there are none. |

`args` is required on the wire. A request without it fails with `bad_request`. `custom` has no
`quiet` field, so its response always follows the app's `Config::post_action_snapshot` setting.
To suppress the snapshot for one call, use `invoke` with `quiet`.

```json
{"id": 8, "command": {"custom": {"name": "add", "args": {"amount": 5}}}}
```

Response (snapshot shortened):

```json
{"id": 8, "ok": {"invoked": {"result": 6, "snapshot": {"nodes": []}}}}
```

## The `quiet` field

`invoke`, `set_value`, and `wait_for` accept `"quiet": true`. It removes the snapshot from that
one response. Use it when the snapshot is large and you don't need it, for example in a run of
several actions where only the last result matters.

`quiet` is per call. The app can also turn the echoed snapshot off for every call with
`Config::post_action_snapshot = false`. When either applies, the response has no `snapshot` field.

## Response bodies

The value of `ok` is an object with one key that names the kind of body.

| Body | JSON form | Sent in reply to |
|---|---|---|
| `snapshot` | `{"snapshot": {"nodes": [...], "data": ...}}` | `snapshot` |
| `nodes` | `{"nodes": [...]}` | `query` |
| `invoked` | `{"invoked": {"result": ..., "snapshot": {...}}}` | `invoke`, `custom` |
| `value_set` | `{"value_set": {"snapshot": {...}}}` | `set_value` |
| `satisfied` | `{"satisfied": {"waited_ms": 12, "snapshot": {...}}}` | `wait_for` |
| `image` | `{"image": {"format": "png", "width": 800, "height": 600, "data": "..."}}` | `screenshot` |

A `snapshot` field inside `invoked`, `value_set`, or `satisfied` has the same shape as the body of
the `snapshot` command. Optional fields are left out when they have no value; they are never
`null`.

## Errors

The value of `err` is an object with a `kind` and, for most kinds, a `detail` string:

```json
{"kind": "ambiguous_selector", "detail": "role=button"}
```

`unauthorized` and `read_only` have no `detail`:

```json
{"kind": "read_only"}
```

For the selector errors, `detail` is the selector in a short text form: `id=save`, `label=Save`,
`role=button`, `role=button name=Save`, or `node=12345`.

The **Message** column is the text that the `uipilot` command-line client prints after
`agent error: `. The MCP server returns the same text followed by the JSON form.

| `kind` | Message | Cause | What to do |
|---|---|---|---|
| `target_not_found` | `no node matches selector: <detail>` | No node matches the `target`. In `uipilot_egui`, also sent when a registered widget with that id did not draw, or was disabled, within the grace frames. In `uipilot_gpui`, also sent when no window is open or `target_window` names a window that doesn't exist. | Take a `snapshot` and check the id, label, or role. If the node appears later, `wait_for` it first. |
| `ambiguous_selector` | `selector matches more than one node: <detail>` | The `target` of an `invoke` or `set_value` matches more than one node. | Use an `id`, add `name` to a `role` selector, or use the `node` selector. In a GPUI app with several windows, scope with the `target_window` verb. |
| `action_rejected` | `action rejected: <detail>` | The app recognized the action and refused it. In `uipilot_gpui`, also sent when the target is disabled, which only the `gpui-fast` engine can express. | Read `detail`. Change the app state that blocks the action, then retry. |
| `unknown_action` | `unknown action: <detail>` | Nothing handles an action with this name: the app's `dispatch` did not handle it, and it is not an action the toolkit crate knows for that target. | Check the node's `actions` list and the app's verbs. Check the spelling. |
| `bad_args` | `bad arguments: <detail>` | The action exists, but `args` or `value` has the wrong type or lacks a required field. | Fix the arguments as `detail` says. |
| `timeout` | `timed out: <detail>` | A `wait_for` predicate did not hold within `timeout_ms`. Or the UI thread did not answer within `Config::request_timeout` (10 seconds by default). | For `wait_for`, take a `snapshot` to see the actual state, then correct the predicate or raise `timeout_ms`. For other commands, the app is busy or stopped. |
| `unauthorized` | `unauthorized` | The app requires an auth token, and the first message on the connection was not the right token. The app closes the connection. | Reconnect with the token. See [Security model](../guide/security.md). |
| `read_only` | `control channel is in read-only mode` | The app set `Config::read_only`, and the command was `invoke`, `set_value`, or `custom`. | Use `snapshot`, `query`, `wait_for`, or `screenshot`. Actions need an app that is not read-only. |
| `not_supported` | `not supported: <detail>` | The app can't do this at all: `screenshot` without the feature or the renderer, an action the target has no listener for, `set_value` on a node that has no settable value, or a command sent in process to a disabled channel. | Read `detail`. It names what is missing. Use another action, or change the app's build. |
| `bad_request` | `bad request: <detail>` | The app could not parse the request. The response has `id` `0`. | Fix the JSON. `detail` holds the parser's message, for example ``missing field `args` ``. |
| `internal` | `internal error: <detail>` | Something failed inside uipilot or the toolkit: the UI thread dropped the command, a window closed during the command, or PNG encoding failed. The Rust client also reports a response whose `id` does not match the request this way. | Retry once. If it repeats, report it with `detail`. |

Two errors come from the client side and can be misleading:

- If the app requires a token and the client sends none, the app answers the first request with
  `unauthorized` and `id` `0`. The Rust client and the tools then report
  `internal error: response id 0 does not match request id 1`.
- If a transport reports `timeout` for a command other than `wait_for`, the command is still in
  the app's queue. It can run later, when the UI thread is free.

## Standard action names

Action names are strings, and an app can define any verb in its `dispatch`. The names below are
the ones the toolkit crates handle themselves when the app's `dispatch` does not. A node's
`actions` field lists what that node supports.

| Action | Needs a target | `uipilot_egui` | `uipilot_gpui` |
|---|---|---|---|
| `click` | Yes | Registered widgets and AccessKit widgets | Any element with a click handler |
| `toggle` | Yes | The same as `click` | Not built in |
| `press` | Yes | Not built in | The same as `click` |
| `focus` | Yes | AccessKit widgets | Any element |
| `blur` | Yes | Not built in | Any element |
| `increment`, `decrement` | Yes | AccessKit widgets | Elements that listen for it |
| `mouse_click`, `double_click`, `right_click`, `hover`, `scroll` | Yes | Not built in | Mouse events at the element's centre |
| `drag`, `drop_files` | Yes (0.6.0+) | Not built in | A drag to another element or point; files dropped from outside the window |
| `expand`, `collapse`, `scroll_into_view`, `scroll_up`, `scroll_down`, `scroll_left`, `scroll_right`, `show_context_menu`, `show_tooltip`, `hide_tooltip`, `replace_selected_text` | Yes | Not built in | Elements that listen for it |
| `key`, `type`, `action`, `windows`, `target_window` | No | Not built in | Built-in verbs |

Setting a value is the `set_value` command, not an `invoke` action, although nodes list
`set_value` in `actions` to show that they accept it.

For the details, see [Make widgets addressable](../egui/widgets.md) for egui and
[Make elements addressable](../gpui/elements.md) for GPUI, which also gives the arguments of the
built-in verbs.

## Compatibility between versions

The wire protocol can change between 0.x releases. Keep the app's crate (`uipilot_egui` or
`uipilot_gpui`) and the installed tools (`uipilot`) on the same version.

What has changed so far:

- Since 0.2.0, AccessKit node ids are JSON strings, in the `node_id` field and in the
  `{"node": "..."}` selector. They use the full 64-bit range, and a JSON parser that reads
  numbers as 64-bit floats corrupts any value above 2^53. This is an invariant of the protocol.
- Since 0.2.0, `invoke`, `set_value`, and `wait_for` accept `quiet`.
- Since 0.5.0, a node can carry an `attrs` map. A client that doesn't know the field can ignore
  it.

Messages that existed in 0.3 are unchanged in 0.5.0.
