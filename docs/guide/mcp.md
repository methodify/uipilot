---
title: Connect an MCP client
description: Register the uipilot-mcp server with an MCP host, follow a working session pattern, and look up the arguments and results of all seven tools.
---

# Connect an MCP client

With `uipilot-mcp` registered in an MCP host, an AI agent can drive your app through seven tools.
The first half of this page covers the setup and a session pattern that works. The second half is
the reference for the tools: arguments, results, and errors.

If you are an agent that already has these tools, start at
[A working pattern for agents](#a-working-pattern-for-agents).

## What `uipilot-mcp` is

`uipilot-mcp` is an MCP server that speaks JSON-RPC on its standard input and output. The MCP
host starts it as a child process. For each tool call, the server sends one command to your
running app over the app's Unix socket or pipe and returns the app's answer.

The server is separate from the app. It works the same against a `uipilot_egui` app and a
`uipilot_gpui` app. Install it with `cargo install uipilot`, which also installs the `uipilot`
command-line client; see [Drive an app from the command line](cli.md).

Before you register the server, the app must serve a control channel. See the
[egui quickstart](../egui/quickstart.md) or the [GPUI quickstart](../gpui/quickstart.md).

## Register the server

Most MCP hosts take a JSON configuration with an `mcpServers` object. Give the server the app's
socket path:

```json
{
  "mcpServers": {
    "myapp": {
      "command": "uipilot-mcp",
      "args": ["--socket", "/tmp/myapp.agent.sock"]
    }
  }
}
```

On Windows, or for any app that serves `Transport::Pipe`, give the pipe name:

```json
{
  "mcpServers": {
    "myapp": {
      "command": "uipilot-mcp",
      "args": ["--pipe", "myapp.agent"]
    }
  }
}
```

If the app requires an auth token, add `--token`:

```json
{
  "mcpServers": {
    "myapp": {
      "command": "uipilot-mcp",
      "args": ["--socket", "/tmp/myapp.agent.sock", "--token", "the-token"]
    }
  }
}
```

A value in `args` is visible to other users of the machine in the process list. To keep the token
out of that list, put it in the host's `env` object for the server instead, as `UIPILOT_TOKEN`.
The server also reads the endpoint from `UIPILOT_SOCKET` or `UIPILOT_PIPE`.

In Claude Code, one command registers the server:

```console
$ claude mcp add myapp -- uipilot-mcp --socket /tmp/myapp.agent.sock
```

The path or name must equal the one in the app's `Config::transport`. If the host can't find
`uipilot-mcp`, give the full path of the binary, which is `~/.cargo/bin/uipilot-mcp` after a
default install.

## Connection behaviour

- The server connects to the app at the first tool call, not at start. So the host can start the
  server before the app runs.
- If the connection breaks, for example because the app restarted, the server reconnects once
  and sends the command again. If that fails too, the tool call returns an error, and the next
  call tries again.
- The server holds one connection and sends one command at a time.

## A working pattern for agents

1. **Call `snapshot` first.** It returns every node with its `id`, `role`, `label`, `value`, and
   `actions`. Use it to learn what exists and what each node accepts. Don't guess ids.
2. **Act on stable ids.** Prefer the `{"id": "..."}` selector. Use `{"label": "..."}` or a role
   selector for nodes with no id.
3. **Read the snapshot in the result.** `invoke`, `set_value`, and `wait_for` return the
   snapshot taken after the UI settled. You don't need another `snapshot` call to see the effect.
4. **Wait with `wait_for`.** When an action starts work that finishes later, call `wait_for`
   with a predicate. Don't poll with `snapshot`.
5. **Pass `"quiet": true` when the snapshot is large** and you don't need it after each step.
6. **Use `screenshot` last.** It is a fallback for what the structured snapshot can't express.

A session against an app with a search field:

```text
snapshot    {}
              -> nodes include {"id": "query", "role": "text_input"} and {"id": "search", "role": "button"}
set_value   {"target": {"id": "query"}, "value": "rust", "quiet": true}
invoke      {"target": {"id": "search"}, "action": "click", "quiet": true}
wait_for    {"predicate": {"exists": {"label": "results: 10"}}, "timeout_ms": 3000}
              -> the result holds the snapshot with the results
```

Three things to keep in mind:

- What is not drawn does not exist. Content inside a collapsed section or an unopened window is
  not in the snapshot. Click the control that reveals it, `wait_for` the content, and then act.
- Right after the app starts, the snapshot can be empty, because no frame has completed. Call
  `wait_for` with an `exists` predicate first.
- An error result names its kind. `target_not_found` and `ambiguous_selector` mean that the
  selector needs fixing: take a `snapshot` and choose again.

## Reference: the seven tools

| Tool | Required arguments | Optional arguments | Result |
|---|---|---|---|
| `snapshot` | none | none | The full snapshot |
| `query` | `target` | none | The matching nodes |
| `invoke` | `action` | `target`, `args`, `quiet` | The action's result and a snapshot |
| `set_value` | `target`, `value` | `quiet` | A snapshot |
| `wait_for` | `predicate` | `timeout_ms`, `quiet` | The wait time and a snapshot |
| `screenshot` | none | none | A PNG image |
| `custom` | `name` | `args` | The verb's result and a snapshot |

Each tool maps to the command of the same name in the wire protocol.
[Commands, responses, and errors](../reference/commands.md) has the full meaning of each, and
[Selectors and predicates](../reference/selectors-and-predicates.md) describes the `target` and
`predicate` arguments.

A selector is one of:

```json
{"id": "save"}
```

```json
{"label": "Save"}
```

```json
{"role": {"role": "button", "name": "Save"}}
```

```json
{"node": "14529614299240834936"}
```

Since 0.6.0, four more forms match part of a label, search below a node, or take one of several
matches:

```json
{"label_contains": "cannot cast"}
```

```json
{"label_starts": "database: "}
```

```json
{"within": {"scope": {"id": "results"}, "target": {"label": "Save"}}}
```

```json
{"nth": {"target": {"label": "Save"}, "index": 0}}
```

### `snapshot`

Returns the full structured view of the app. No arguments.

```json
{}
```

Result text:

```json
{
  "snapshot": {
    "nodes": [
      {"id": "add", "role": "button", "label": "Add", "enabled": true, "actions": ["click"]}
    ],
    "data": {"total_added": 0}
  }
}
```

[Snapshot format](../reference/snapshot.md) describes every field.

### `query`

Returns every node that matches a selector. No match gives an empty list, not an error.

| Argument | Type | Required | Meaning |
|---|---|---|---|
| `target` | selector object | Yes | The nodes to return. |

```json
{"target": {"id": "task_count"}}
```

Result text:

```json
{
  "nodes": [
    {"id": "task_count", "role": "value", "value": 2, "enabled": true}
  ]
}
```

### `invoke`

Runs a named action on one node, or, with no `target`, a verb of the app.

| Argument | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `action` | string | Yes | | The action name, for example `click`. A node's `actions` field lists what it supports. |
| `target` | selector object | No | none | The node to act on. It must match exactly one node. |
| `args` | any JSON value | No | none | Arguments for the action. |
| `quiet` | boolean | No | `false` | Leave the snapshot out of the result. |

```json
{"action": "click", "target": {"id": "add"}}
```

```json
{"action": "add_task", "args": "walk the dog", "quiet": true}
```

Result text for the second call:

```json
{
  "invoked": {
    "result": 2
  }
}
```

`result` is present when the action returned a value. `snapshot` is present unless `quiet` is
`true` or the app turned post-action snapshots off.

### `set_value`

Sets the value of one node.

| Argument | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `target` | selector object | Yes | | The node to change. It must match exactly one node. |
| `value` | any JSON value | Yes | | A string for a text field, a number for a slider, a boolean for a checkbox or toggle. |
| `quiet` | boolean | No | `false` | Leave the snapshot out of the result. |

```json
{"target": {"id": "new_task"}, "value": "write docs"}
```

```json
{"target": {"id": "show_done"}, "value": true, "quiet": true}
```

Result text for the second call:

```json
{
  "value_set": {}
}
```

### `wait_for`

Blocks until a predicate holds, or returns a `timeout` error.

| Argument | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `predicate` | predicate object | Yes | | The condition. |
| `timeout_ms` | integer | No | `5000` | How long to wait, in milliseconds. |
| `quiet` | boolean | No | `false` | Leave the snapshot out of the result. |

The predicates are `{"exists": SELECTOR}`, `{"not_exists": SELECTOR}`,
`{"value_eq": {"target": SELECTOR, "value": ...}}`, `{"enabled": SELECTOR}`,
`{"disabled": SELECTOR}`, `{"focused": SELECTOR}`,
`{"data_eq": {"pointer": "/path", "value": ...}}`, `{"all": [...]}`, `{"any": [...]}`, and
`{"not": PREDICATE}`.

```json
{"predicate": {"value_eq": {"target": {"id": "task_count"}, "value": 2}}, "timeout_ms": 3000, "quiet": true}
```

Result text:

```json
{
  "satisfied": {
    "waited_ms": 0
  }
}
```

Send `timeout_ms` as a JSON number. A value of any other type is ignored, and the wait uses 5000.

### `screenshot`

Returns a PNG of the current frame. No arguments. The result is MCP image content, not text. It
works only when the app was built with a screenshot feature and runs on a platform that supports
it; otherwise the result is a `not_supported` error. Prefer `snapshot` and `query`.

```json
{}
```

### `custom`

Calls an app-specific verb. It reaches the same handler as `invoke` with no `target`.

| Argument | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | string | Yes | | The verb name. |
| `args` | any JSON value | No | `null` | Arguments for the verb. |

```json
{"name": "add", "args": {"amount": 5}}
```

`custom` has no `quiet` argument. To call a verb without the echoed snapshot, use `invoke` with
`"quiet": true`.

## Reference: argument rules

- **Node ids are strings.** In a snapshot, `node_id` is a string such as
  `"14529614299240834936"`, and the selector is `{"node": "14529614299240834936"}`. The ids are
  64-bit and exceed the range in which JSON numbers are safe.
- **`args` and `value` are typed JSON.** Send an object as an object, a number as a number, and
  a boolean as a boolean. Don't encode them as strings.
- **Stringified arguments are parsed again, with one exception.** Some hosts send structured
  arguments as JSON-encoded strings. For `target`, `predicate`, and `args`, the server parses a
  string that starts with `{` or `[` as JSON. A plain string such as `"walk the dog"` stays a
  string. For `quiet`, the string `"true"` counts as `true`.
- **`set_value.value` is never parsed again.** A string is a valid value for a text field, so
  the server sends it as it is. `"42"` sets the text `42`; `42` sets the number.
- **`timeout_ms` defaults to 5000.**

## Reference: results and errors

A successful tool call returns one content item and `"isError": false`.

| Tool | Content |
|---|---|
| `screenshot` | `{"type": "image", "data": "<base64>", "mimeType": "image/png"}` |
| Every other tool | `{"type": "text", "text": "<indented JSON>"}`, where the JSON is the response body shown for each tool on this page |

A failed tool call returns `"isError": true` and one text item. For an error from the app, the
text is the readable message followed by the JSON form:

```text
no node matches selector: id=nope ({"kind":"target_not_found","detail":"id=nope"})
```

The `kind` values and what to do about each are in the error table of
[Commands, responses, and errors](../reference/commands.md).

Other failures use the same `isError` form with a plain message:

| Text | Cause |
|---|---|
| ``missing `target` ``, ``missing `action` ``, ``missing `value` ``, ``missing `predicate` ``, ``missing `name` `` | A required argument is absent. |
| `invalid selector: ...` or `invalid predicate: ...` | The argument does not have a valid shape. |
| `unknown tool: <name>` | No tool has that name. |
| `cannot reach app at ...: ... Is the app running with its agent control channel enabled?` | The server could not connect to the app. |

## Reference: server options and protocol

```text
uipilot-mcp (--socket <PATH> | --pipe <NAME>) [--token <TOKEN>]
```

| Option | Meaning |
|---|---|
| `--socket <PATH>` | The Unix socket of the app. Linux and macOS. |
| `--pipe <NAME>` | The pipe name of the app. Any platform. |
| `--token <TOKEN>` | The auth token, when the app requires one. |
| `--help`, `-h` | Print the usage text and exit. |

Each of the first three options has an environment variable that supplies its value when the
option is absent: `UIPILOT_SOCKET`, `UIPILOT_PIPE`, and `UIPILOT_TOKEN`. They are the same
variables that the `uipilot` command reads.

Give exactly one of `--socket` and `--pipe`. With neither, with both, or with an unknown
argument, the server prints a message to standard error and exits with status `2`.

Protocol facts for host authors:

- The transport is MCP stdio: one JSON-RPC 2.0 message per line.
- Supported MCP protocol versions are `2025-06-18`, `2025-03-26`, and `2024-11-05`. The server
  answers `initialize` with the version the client asked for when it is one of these, and with
  `2025-06-18` otherwise.
- The server handles `initialize`, `ping`, `tools/list`, and `tools/call`. It declares the
  `tools` capability only. Notifications get no reply.
- An unknown method returns JSON-RPC error `-32601`. A `tools/call` with no tool name returns
  `-32602`.
- Logs go to standard error at the `info` level. Set the `RUST_LOG` environment variable to
  change the level, for example `RUST_LOG=debug`.

## Troubleshooting

| Symptom | Cause | Fix |
|---|---|---|
| `cannot reach app at ...` | The app is not running, its channel is not turned on, or the socket path or pipe name differs. | Start the app with its opt-in variable set. Compare the endpoint with the app's `Config::transport`. |
| The snapshot is empty right after the app starts | A snapshot describes the last completed frame, and none has completed yet. | Call `wait_for` with an `exists` predicate, then `snapshot`. |
| `internal error: response id 0 does not match request id 1` | The app requires a token and the server has none. | Give the server the token, with `--token` or through its environment. |
| `cannot reach app at ...: auth rejected: ...` | The token is wrong, or the app has no token configured. | Correct or remove the token. |
| `control channel is in read-only mode` | The app set `Config::read_only`. | `invoke`, `set_value`, and `custom` are not available. The other four tools work. |
| The host does not list the tools | The server exited at start. | Run the same command in a terminal and read the message on standard error. |