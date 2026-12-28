---
title: How a command runs
description: The path of a uipilot command from the client to the UI thread and back. Who handles an action, how settling makes the response snapshot current, and how wait_for and events work.
---

# How a command runs

This page gives you the model of what happens between a request and its response. With it you
can predict what a response contains, why the snapshot after an action is current, which layer
handles an action, and how `wait_for` and events behave.

The model is the same for `uipilot_egui` and `uipilot_gpui`. Where the two differ, a table says
how.

## From client to UI thread

A UI toolkit owns its state on one thread. uipilot never touches that state from another thread.
Every command runs on the UI thread, in between the app's own work.

1. **A transport thread reads the request.** The app runs one thread per connection. The thread
   parses one JSON request.
2. **The request goes into a queue.** Every connection and every in-process caller shares the one
   queue.
3. **The transport wakes the UI thread.** An idle app draws no frames, so every new command asks
   for a redraw. In egui that is `request_repaint()`. In GPUI it wakes a task on the foreground
   executor. The app does not switch to continuous rendering.
4. **The UI thread runs the command** and sends the response back to the transport thread.
5. **The transport thread writes the response** and reads the next request.

A connection handles one request at a time. Two connections can have commands in progress at
the same time; the UI thread still runs each step of each command on its own.

If the UI thread does not answer within `Config::request_timeout` (10 seconds by default), the
transport answers with a `timeout` error. The command stays in the queue and can still run when
the UI thread is free.

## The life of a command

A command passes through four states:

```text
queued -> run -> settled -> answered
```

`snapshot` and `query` only read, so they skip settling. `invoke`, `set_value`, and `custom`
change the app, and the UI needs at least one more frame before it shows the change. uipilot
waits for that frame, takes the snapshot, and only then answers. That wait is called settling.

| Step | `uipilot_egui` | `uipilot_gpui` |
|---|---|---|
| Where commands run | In the frame loop. The `Agent` wrapper runs before the app's UI code in each frame. | One task per command on the foreground executor. |
| Read (`snapshot`, `query`) | Answered in the frame that picks it up. It describes the last completed frame. | uipilot first draws a frame on every window, then reads, so the result is current. |
| Act | In frame N. | In the task, through the app or the element. |
| Settle | Frame N+1, or more with `SettleUntil::Idle`. | uipilot lets queued work finish, then draws a frame on every window. |
| Answer | When the settle frame is done. | When the settle step is done. |

In egui, an action on a registered widget takes one extra frame. uipilot hands the action to the
widget, and the widget's helper consumes it the next time the app draws that widget. Your app
code then sees `clicked()` or `changed()` as it would for a person.

One consequence in egui: right after the app starts, no frame has completed, so a `snapshot` can
be empty. Send a `wait_for` with an `exists` predicate first.

## Who handles an action

An `invoke`, `set_value`, or `custom` command is offered to three layers in a fixed order. The
first layer that handles it wins.

| Order | `uipilot_egui` | `uipilot_gpui` |
|---|---|---|
| 1. The app | `AgentApp::dispatch` | `AgentApp::dispatch`, or `AgentView::agent_dispatch` on your root view |
| 2. The target | A registered widget: a widget drawn with a helper in `uipilot_egui::widgets`, found by its id | The element the selector names, through its accessibility actions, mouse events, or the text input handler |
| 3. The fallback | With the `accesskit-introspection` feature: any plain egui widget, through an injected AccessKit action request | With no target: the built-in verbs `key`, `type`, `action`, `windows`, and `target_window` |

Layer 1 runs first so that an app can define or override any action. Its `dispatch` returns one
of four results:

| `ActionResult` | Effect |
|---|---|
| `Handled(Option<Value>)` | The action is done. The value, if any, is the `result` in the response. |
| `Unhandled` | The app does not know this action. uipilot tries layers 2 and 3. This is the default for an app that writes no `dispatch`. |
| `Rejected(String)` | The app knows the action and refuses it. The response is the `action_rejected` error. |
| `BadArgs(String)` | The action name is right and the arguments are wrong. The response is the `bad_args` error. |

`custom` and an `invoke` with no target arrive at `dispatch` in the same form, so an app verb can
be called either way.

What layers 2 and 3 accept:

| | `uipilot_egui` | `uipilot_gpui` |
|---|---|---|
| Actions on a target | Registered widgets: `click` and `toggle`. AccessKit widgets: `click`, `toggle`, `focus`, `increment`, and `decrement`. | `click`, `press`, `focus`, `blur`, `double_click`, `right_click`, `hover`, `scroll`, and any AccessKit action the element listens for. |
| `set_value` | Registered widgets: by the widget's type. AccessKit widgets: a number for a slider, a boolean for a checkbox, and a string for a text field, which is typed in as a user would type it. | An element with a `SetValue` listener, then a toggle, then a text input. |
| Verbs with no target | None. An unhandled verb is `unknown_action`. | `key`, `type`, `action`, `windows`, `target_window`. |
| A disabled target | A registered widget does not take the action, and the response is `target_not_found` after the grace frames. | `action_rejected`. Only the `gpui-fast` engine can mark an element as disabled. |

The details are on the toolkit pages: [Make widgets addressable](../egui/widgets.md) and
[Make elements addressable](../gpui/elements.md).

In read-only mode (`Config::read_only`), none of these layers run. `invoke`, `set_value`, and
`custom` return the `read_only` error at once.

## Settling and the post-action snapshot

After an action, the response carries a snapshot so that you see the effect without a second
call. Three settings decide what you get.

| Setting | Where | Effect |
|---|---|---|
| `Config::settle` | The app | `SettleUntil::NextFrame` (the default) waits one frame. `SettleUntil::Idle { max_frames }` keeps drawing until the UI is idle or `max_frames` frames have passed. |
| `Config::post_action_snapshot` | The app | `true` by default. When `false`, no response to `invoke`, `set_value`, `custom`, or `wait_for` carries a snapshot. |
| `quiet` | The command | `true` leaves the snapshot out of this one response. `invoke`, `set_value`, and `wait_for` accept it. |

When the response has no snapshot, uipilot can answer before the UI has redrawn. The action has
run, and the UI may not show it yet. If your next command depends on the new state, make it a
`wait_for`.

Settling covers what the UI shows one frame later, or a few frames later with `Idle`. It does not
cover work that finishes at some later time, such as a network request or a background job. For
that, use `wait_for`.

## Waiting

`wait_for` holds one command open until a predicate over the snapshot holds.

1. The app evaluates the predicate at once. If it holds, the response is `satisfied` with
   `waited_ms` of 0 or close to it.
2. Otherwise the app evaluates it again on later frames. Because an idle app draws no frames,
   uipilot asks for one every `Config::poll_interval` (50 milliseconds by default) while a wait
   is pending. In GPUI the wait loop sleeps for the same interval between checks.
3. When the predicate holds, the response is `satisfied`, with the snapshot in which it held.
4. When `timeout_ms` passes first, the response is the `timeout` error.

Each check builds a full snapshot through the app's `snapshot` method, so a predicate sees
exactly what a `snapshot` command would return, including the app's `data` payload.

Three time limits are involved:

| Limit | Default | Applies to |
|---|---|---|
| `timeout_ms` in the command | None on the wire. 5000 in the `uipilot` client and the MCP server. | How long the predicate may take to hold. |
| `Config::poll_interval` | 50 ms | How often a pending wait is checked again. |
| `Config::request_timeout` | 10 s | How long a transport waits for the UI thread. For `wait_for`, the transport allows `timeout_ms` plus this value, so a long wait is not cut short. |

The predicates are listed in
[Selectors and predicates](../reference/selectors-and-predicates.md).

## Events

Some moments are hard to see in a snapshot: a toast that disappears, a navigation, a job that
finished. An app reports them as named events.

| Toolkit | Call |
|---|---|
| `uipilot_egui` | `uipilot_egui::events::emit(ctx, "saved", serde_json::json!({ "n": 1 }))` |
| `uipilot_gpui` | `uipilot_gpui::emit(cx, "saved", serde_json::json!({ "n": 1 }))` |

Each event goes into a buffer and shows in the snapshot as a node with the role `event`:

```json
{
  "id": "event:0",
  "role": "event",
  "label": "saved",
  "value": {"data": {"n": 1}, "name": "saved", "seq": 0},
  "enabled": true
}
```

- `seq` starts at 0 and goes up by one for each event, of any name. Use it to tell new events
  from ones you have seen.
- The buffer keeps the latest 256 events. Older ones are dropped.
- Emitting an event wakes any pending `wait_for`.
- The default snapshot includes the event nodes. An app that writes its own `snapshot` method
  must add them (`event_nodes()` on the snapshot context), or agents can't see events.

To wait for an event named `saved`:

```json
{"wait_for": {"predicate": {"exists": {"role": {"role": "event", "name": "saved"}}}, "timeout_ms": 5000}}
```

To read all events, query `{"role": {"role": "event"}}`. For a wait that ignores old events, see
the recipes in [Selectors and predicates](../reference/selectors-and-predicates.md).

## What isn't drawn doesn't exist

A snapshot describes the UI the app drew. A widget that the app did not draw in the last frame
has no node.

- Content inside a collapsed section is absent until the section is open.
- A dialog or window that is not open is absent.
- A list row that the app draws only when a filter matches is absent when it does not.

So the pattern for hidden content is: click the control that reveals it, `wait_for` the content
to exist, and then act on it. In an egui app built with the `accesskit-introspection` feature,
the header of a collapsing section is a `button` node you can click.

For scripted flows, an app verb is often sturdier than driving disclosure widgets. A verb such
as `open_settings`, handled in the app's `dispatch`, works whatever the UI looks like. App state
that should always be readable belongs in a `value` node or in the snapshot's `data` payload,
which do not depend on what is drawn. See the app-state pages for
[egui](../egui/app-state-and-verbs.md) and [GPUI](../gpui/app-state-and-verbs.md).
