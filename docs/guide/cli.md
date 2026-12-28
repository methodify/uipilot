---
title: Drive an app from the command line
description: Install the uipilot tools, drive the demo apps from a shell, and look up every verb, option, and exit code of the uipilot command.
---

# Drive an app from the command line

The `uipilot` command works the same against a `uipilot_egui` app and a `uipilot_gpui` app,
because both speak one wire protocol. The first half of this page is a walk-through. The second
half is the reference.

## Install

```console
$ cargo install uipilot
```

This installs two binaries into `~/.cargo/bin`:

| Binary | What it is |
|---|---|
| `uipilot` | The command-line client this page describes. |
| `uipilot-mcp` | The MCP server. See [Connect an MCP client](mcp.md). |

The tools depend on `uipilot_core` only, so the install does not compile egui or GPUI.

Keep the tools and the app's crate (`uipilot_egui` or `uipilot_gpui`) on the same version. The
wire protocol can change between 0.x releases. To install a specific version, run
`cargo install uipilot --version 0.6.0`.

## Start a demo app

To try the commands on this page, run one of the two demo apps from a clone of the repository:

```console
$ git clone https://github.com/methodify/uipilot
$ cd uipilot
```

The egui demo is a task list:

```console
$ DEMO_AGENT=1 cargo run -p demo_app
```

The GPUI demo has a counter, a switch, a slider, and a text field. The GPUI crate is a separate
cargo workspace, so run it from its directory:

```console
$ cd uipilot_gpui
$ GPUI_DEMO_AGENT=1 cargo run --example demo
```

Each demo serves the control channel only when its environment variable is set.

| Demo | Variable that turns the channel on | Linux and macOS endpoint | Windows endpoint |
|---|---|---|---|
| egui | `DEMO_AGENT` | Socket `/tmp/uipilot_egui_demo.sock` | Pipe `uipilot_egui_demo` |
| GPUI | `GPUI_DEMO_AGENT` | Socket `/tmp/uipilot_gpui_demo.sock` | Pipe `uipilot_gpui_demo` |

Other demo variables:

- `GPUI_DEMO_HEADLESS=1` runs the GPUI demo with no visible window. This works on Linux only.
- `DEMO_AGENT_PIPE=<name>` makes the egui demo serve a pipe with that name on any platform.
- `DEMO_AGENT_TOKEN=<token>` makes the egui demo require that auth token.

On Windows, set a variable before the command in the way your shell requires, for example
`$env:DEMO_AGENT = "1"` in PowerShell.

## A first session

This session drives the egui demo on Linux or macOS. Every command names the endpoint with
`--socket`. To keep the lines short, put the socket path in a shell variable:

```console
$ SOCK=/tmp/uipilot_egui_demo.sock
```

**1. Read the snapshot.** It lists every node the app exposes, with ids, roles, values, and the
actions each node supports.

```console
$ uipilot --socket $SOCK snapshot
{
  "snapshot": {
    "nodes": [
      {
        "id": "new_task",
        "role": "text_input",
        "value": "",
        "enabled": true,
        "actions": [
          "set_value"
        ],
        "rect": [
          0.0,
          24.0,
          280.0,
          44.0
        ]
      },
      {
        "id": "add",
        "role": "button",
        "label": "Add",
        "enabled": true,
        "actions": [
          "click"
        ],
        ...
```

**2. Type into the text field.** The first argument is a selector, and the second is the value.
Both are JSON, so a string value has its own double quotes inside the shell's single quotes.

```console
$ uipilot --socket $SOCK set-value '{"id":"new_task"}' '"write docs"' --quiet
{
  "value_set": {}
}
```

**3. Click the button.** Without `--quiet`, the response includes the snapshot taken after the
UI settled, so you see the result of the click at once.

```console
$ uipilot --socket $SOCK invoke click --target '{"id":"add"}'
{
  "invoked": {
    "snapshot": {
      "nodes": [
        ...
        {
          "id": "task_0",
          "role": "checkbox",
          "label": "write docs",
          "value": false,
          ...
```

**4. Call a verb of the app.** The demo defines `add_task`, which takes the task text as its
argument and returns the number of tasks.

```console
$ uipilot --socket $SOCK invoke add_task --args '"ship it"' --quiet
{
  "invoked": {
    "result": 2
  }
}
```

**5. Read one node.**

```console
$ uipilot --socket $SOCK query '{"id":"task_count"}'
{
  "nodes": [
    {
      "id": "task_count",
      "role": "value",
      "value": 2,
      "enabled": true
    }
  ]
}
```

**6. Wait for a condition.** `wait-for` blocks until the predicate holds or the timeout passes.

```console
$ uipilot --socket $SOCK wait-for '{"data_eq":{"pointer":"/total_added","value":2}}' --timeout 3000 --quiet
{
  "satisfied": {
    "waited_ms": 0
  }
}
```

The same commands work against the GPUI demo with its socket and its ids:

```console
$ SOCK=/tmp/uipilot_gpui_demo.sock
$ uipilot --socket $SOCK invoke click --target '{"id":"increment"}' --quiet
$ uipilot --socket $SOCK query '{"id":"count"}'
$ uipilot --socket $SOCK set-value '{"id":"volume"}' 7 --quiet
$ uipilot --socket $SOCK set-value '{"id":"name"}' '"Ada"' --quiet
$ uipilot --socket $SOCK invoke add --args '{"amount":5}' --quiet
$ uipilot --socket $SOCK invoke key --args '{"keys":"tab"}' --quiet
```

Selectors and predicates are described in
[Selectors and predicates](../reference/selectors-and-predicates.md). The meaning of each command
is in [Commands, responses, and errors](../reference/commands.md).

## Choose the endpoint

Every invocation needs exactly one endpoint: a Unix socket path or a pipe name.

| Endpoint | Option | Platforms | Matches in the app |
|---|---|---|---|
| Unix socket | `--socket <PATH>` | Linux, macOS | `Transport::UnixSocket(path)` |
| Pipe | `--pipe <NAME>` | Windows, Linux, macOS | `Transport::Pipe(name)` |

The command can also read the endpoint from the environment; see
[Environment variables](#reference-environment-variables). An option overrides its own
environment variable. If a socket and a pipe are both given, in any mix of options and variables,
the command stops with `pass either --socket or --pipe, not both`.

On Windows, use `--pipe`. Unix sockets are not available there. The pipe name is a plain name
with no `\\.\pipe\` prefix, and it must equal the name in the app's `Transport::Pipe`:

```console
> uipilot --pipe uipilot_egui_demo snapshot
```

The tools connect over a Unix socket or a pipe only. They can't reach an app that serves the
`ws` or `stdio` transport; see [Configuration and transports](../reference/configuration.md).

## Authenticate

If the app requires an auth token, pass it with `--token`:

```console
$ uipilot --socket /tmp/myapp.agent.sock --token s3cret snapshot
```

An option value is visible to other users of the machine in the process list. To keep the token
out of that list, set it in the environment; see
[Environment variables](#reference-environment-variables).

Send a token only when the app requires one. A token sent to an app with no token configured
makes the connection fail with `connection error: auth rejected: ...`.

## Use it in scripts

| Stream or status | Content |
|---|---|
| Standard output | On success, the response body as indented JSON. Nothing on failure. |
| Standard error | On failure, one line: `agent error: <message>`, `connection error: <message>`, or a usage message. |
| Exit status `0` | The command succeeded. |
| Exit status `1` | The app returned an error, or the connection failed. |
| Exit status `2` | Usage error: a missing or unknown verb, a missing argument, invalid JSON in an argument, or no endpoint. The command was not sent. |

The output is the response body, without the `{"id": ..., "ok": ...}` envelope. Pipe it to a JSON
tool to extract a field:

```console
$ uipilot --socket $SOCK query '{"id":"task_count"}' | jq '.nodes[0].value'
2
```

A script that stops at the first failure:

```sh
#!/bin/sh
set -e
SOCK=/tmp/uipilot_egui_demo.sock

uipilot --socket "$SOCK" wait-for '{"exists":{"id":"add"}}' --timeout 10000 --quiet
uipilot --socket "$SOCK" set-value '{"id":"new_task"}' '"write docs"' --quiet
uipilot --socket "$SOCK" invoke click --target '{"id":"add"}' --quiet
uipilot --socket "$SOCK" wait-for '{"exists":{"id":"task_0"}}' --quiet
```

The message after `agent error:` is the readable form of the error, for example
`no node matches selector: id=nope`. The table of error kinds in
[Commands, responses, and errors](../reference/commands.md) lists the message for each kind.

## The REPL

`uipilot repl` opens one connection and reads commands from standard input, one per line. Each
line is a raw command in the JSON form of the wire protocol, without the envelope:

```console
$ uipilot --socket $SOCK repl
agent> "snapshot"
agent> {"query": {"target": {"id": "task_count"}}}
agent> {"invoke": {"action": "click", "target": {"id": "add"}, "quiet": true}}
agent> {"wait_for": {"predicate": {"exists": {"id": "task_0"}}, "timeout_ms": 3000}}
agent> quit
```

- Each response is printed to standard output as indented JSON.
- The prompt `agent> ` and all errors go to standard error. An error does not end the session.
- A line that is not a valid command prints `invalid command: <reason>`.
- `exit`, `quit`, or end of input ends the session. Empty lines are skipped.
- `wait_for` needs `timeout_ms` here, and `custom` needs `args`, because the line is the wire
  form. The `--timeout`, `--target`, `--args`, and `--quiet` options do not apply in the REPL.

The REPL has no shell quoting between you and the JSON, which helps on Windows shells. It also
accepts piped input, so a program can drive it.

## Reference: synopsis

```text
uipilot (--socket <PATH> | --pipe <NAME>) [--token <TOKEN>] <verb> [arguments] [options]
```

Options can appear before or after the verb. Any argument that is not a known option is read as
a positional argument: the first one is the verb, and the rest are the verb's arguments.

## Reference: verbs

| Verb | Positional arguments | Options that apply | Sends |
|---|---|---|---|
| `snapshot` | none | | The `snapshot` command |
| `query` | `<selector-json>` | | The `query` command |
| `invoke` | `<action>` | `--target`, `--args`, `--quiet` | The `invoke` command |
| `set-value` | `<selector-json> <value-json>` | `--quiet` | The `set_value` command |
| `wait-for` | `<predicate-json>` | `--timeout`, `--quiet` | The `wait_for` command |
| `screenshot` | none | | The `screenshot` command |
| `custom` | `<name>` | `--args` | The `custom` command |
| `repl` | none | | One command per input line |

One example of each, with the endpoint in `$SOCK`:

```console
$ uipilot --socket $SOCK snapshot
$ uipilot --socket $SOCK query '{"role":{"role":"checkbox"}}'
$ uipilot --socket $SOCK invoke click --target '{"id":"add"}'
$ uipilot --socket $SOCK invoke add_task --args '"walk the dog"' --quiet
$ uipilot --socket $SOCK set-value '{"id":"show_done"}' true
$ uipilot --socket $SOCK wait-for '{"not_exists":{"label":"Loading"}}' --timeout 10000
$ uipilot --socket $SOCK screenshot
$ uipilot --socket $SOCK custom clear_done
$ uipilot --socket $SOCK repl
```

Details:

- `<selector-json>`, `<value-json>`, `<predicate-json>`, and the values of `--target` and
  `--args` are JSON. Invalid JSON is a usage error.
- `<action>` and `<name>` are plain words, not JSON.
- `invoke` without `--target` calls a verb of the app. With `--target`, it acts on one node.
- `custom` without `--args` sends `null` as the arguments.
- `screenshot` prints the `image` body, with the PNG as base64 in its `data` field. To save the
  file: `uipilot --socket $SOCK screenshot | jq -r '.image.data' | base64 -d > frame.png`.
- An option that a verb does not use is ignored.

## Reference: options

| Option | Value | Default | Meaning |
|---|---|---|---|
| `--socket <PATH>` | A file path | From the environment, if set | The Unix socket of the app. Linux and macOS. |
| `--pipe <NAME>` | A name | From the environment, if set | The pipe name of the app. Any platform. |
| `--token <TOKEN>` | A string | From the environment, if set | The auth token, when the app requires one. |
| `--timeout <MS>` | A whole number of milliseconds | `5000` | For `wait-for`: how long the app waits for the predicate. It is not a connection timeout. |
| `--target <JSON>` | A selector | none | For `invoke`: the node to act on. |
| `--args <JSON>` | Any JSON value | none | For `invoke` and `custom`: the arguments. |
| `--quiet` | none | off | For `invoke`, `set-value`, and `wait-for`: leave the snapshot out of the response. |
| `--help`, `-h` | none | | Print the usage text to standard error and exit with status `0`. |

## Reference: environment variables

`uipilot` reads three environment variables. Each one supplies the value of an option when that
option is absent. `uipilot-mcp` reads the same three variables.

| Variable | Supplies |
|---|---|
| `UIPILOT_SOCKET` | `--socket` |
| `UIPILOT_PIPE` | `--pipe` |
| `UIPILOT_TOKEN` | `--token` |

Before 0.5.0 these variables were named `EGUI_AGENT_SOCKET`, `EGUI_AGENT_PIPE`, and
`EGUI_AGENT_TOKEN`. The old names are no longer read.

## Troubleshooting

| Message | Cause | Fix |
|---|---|---|
| `missing endpoint: pass --socket <PATH> ... or --pipe <NAME> ...` | No endpoint in the options or the environment. | Pass `--socket` or `--pipe`. |
| `pass either --socket or --pipe, not both` | Both are set. Often one comes from the environment. | Unset the variable you don't mean. |
| `--socket (Unix domain sockets) is not available on Windows; use --pipe <NAME> ...` | You passed a socket path on Windows. | Serve `Transport::Pipe("name")` in the app and pass `--pipe name`. |
| `connection error: No such file or directory ...` or `connection error: Connection refused ...` | The app is not running, the channel is not turned on, or the path or name differs. | Start the app with its opt-in variable set. Compare the endpoint with the app's `Transport`. |
| `connection error: auth rejected: ...` | The token is wrong, or you sent a token to an app that has none configured. | Use the app's token. If the app has none, remove `--token` and unset the token variable. |
| `agent error: internal error: response id 0 does not match request id 1` | The app requires a token and you sent none. | Pass `--token`. |
| `agent error: control channel is in read-only mode` | The app set `Config::read_only`. | Only `snapshot`, `query`, `wait-for`, and `screenshot` work. |
| `agent error: timed out: UI thread did not answer within 10s` | The app's UI thread is busy or stopped. | Check the app. The limit is `Config::request_timeout`. |
| `agent error: not supported: ...` from `screenshot` | The app was built without a screenshot feature, or its platform can't capture. | See [Commands, responses, and errors](../reference/commands.md). |
| `invalid selector "...": ...` or `invalid JSON "...": ...` | The shell changed your quotes, or the JSON is wrong. | Wrap JSON in single quotes on Unix shells. A string value needs its own double quotes: `'"text"'`. Or use `uipilot repl`. |
| An empty `nodes` list right after the app starts | A snapshot describes the last completed frame, and none has completed yet. | Run `wait-for` with an `exists` predicate first. |
