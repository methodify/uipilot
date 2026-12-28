---
title: Test an egui app with TestHarness
description: Write headless integration tests that send uipilot commands to an egui app through TestHarness, with no socket and no display, and assert on app state and snapshots.
---

# Test an egui app with TestHarness

This page shows how to test an egui app with the same commands an agent sends. After reading it,
you have a headless test that sends commands through `TestHarness` and asserts on the app's state
and on snapshots. The test needs no socket, no window, and no display server, so it runs in CI.

## What the harness is

`uipilot_egui::TestHarness` runs your app's UI under
[`egui_kittest`](https://docs.rs/egui_kittest), wrapped in the same `Agent` that
`uipilot_egui::wrap` returns. A command that you pass to `send` goes into the same queue that a
socket transport feeds, runs in the same frame loop, and returns the same response. The harness
only leaves out the transport.

That makes a harness test a check of two things at once: your app's behaviour, and what an agent
sees and can do.

## Add the feature

Turn on `test-harness` for tests only:

```toml
[dependencies]
uipilot_egui = "0.6"

[dev-dependencies]
uipilot_egui = { version = "0.6", features = ["test-harness"] }
serde_json = "1"
```

If your app turns on other `uipilot_egui` features, such as `glow` or `accesskit-introspection`,
cargo combines them with `test-harness` in test builds. The `test-harness` feature brings in
`egui_kittest` 0.37 and egui's default fonts.

## A first test

`TestHarness::new` takes the app value and a closure that draws one frame of UI. The closure is
the body of your `eframe::App::ui`, without the `eframe::Frame`. To share the drawing code
between the app and its tests, put it in a function that takes `&mut App` and `&mut egui::Ui`.

```rust
use uipilot_egui::{AgentApp, Command, ResponseBody, Selector, TestHarness};
use serde_json::json;

#[derive(Default)]
struct FormApp {
    name: String,
    submitted: Option<String>,
}

impl AgentApp for FormApp {}

/// Called by eframe::App::ui in the app, and by the harness in tests.
fn form_ui(app: &mut FormApp, ui: &mut egui::Ui) {
    uipilot_egui::widgets::text_edit_singleline(ui, "name", &mut app.name);
    if uipilot_egui::widgets::button(ui, "submit", "Submit").clicked() {
        app.submitted = Some(app.name.clone());
    }
}

#[test]
fn submit_sends_the_typed_name() {
    let mut h = TestHarness::new(FormApp::default(), form_ui);

    h.send(Command::SetValue {
        target: Selector::Id("name".into()),
        value: json!("Ada"),
        quiet: false,
    })
    .expect("set_value succeeds");

    let body = h
        .send(Command::Invoke {
            target: Some(Selector::Id("submit".into())),
            action: "click".into(),
            args: None,
            quiet: false,
        })
        .expect("click succeeds");

    // Assert on the app.
    assert_eq!(h.app().submitted.as_deref(), Some("Ada"));

    // Assert on what the agent was told.
    let ResponseBody::Invoked { snapshot, .. } = body else {
        panic!("expected an invoked response, got {body:?}");
    };
    let snapshot = snapshot.expect("an action's response carries a snapshot by default");
    let name = snapshot.select_unique(&Selector::Id("name".into())).unwrap();
    assert_eq!(name.value, Some(json!("Ada")));
}
```

Run it with `cargo test`.

The methods used here:

| Method | What it does |
|---|---|
| `TestHarness::new(app, ui)` | Builds a harness with `Config::default()` and no transport. |
| `h.send(command)` | Queues the command, runs frames until it is answered, and returns the `Response`. |
| `h.app()` | Borrows the wrapped app, so you can assert on its fields. |

## Build commands

`Command` is the enum that every transport carries. In a test, you build it in Rust:

| Command | Rust |
|---|---|
| `snapshot` | `Command::Snapshot` |
| `query` | `Command::Query { target }` |
| `invoke` | `Command::Invoke { target, action, args, quiet }` |
| `set_value` | `Command::SetValue { target, value, quiet }` |
| `wait_for` | `Command::WaitFor { predicate, timeout_ms, quiet }` |
| `screenshot` | `Command::Screenshot` |
| `custom` | `Command::Custom { name, args }` |

The field types are `target: Selector` (`Option<Selector>` for `Invoke`), `action: String`,
`args: Option<serde_json::Value>` (`serde_json::Value` for `Custom`), `value: serde_json::Value`,
`predicate: Predicate`, `timeout_ms: u64`, and `quiet: bool`.

`Selector` has four variants: `Selector::Id(String)`, `Selector::Label(String)`,
`Selector::Role { role: String, name: Option<String> }`, and `Selector::Node(u64)`.

For what each command means, see [Commands, responses, and errors](../reference/commands.md).

## Read the response

`send` returns `Response`, which is `Result<ResponseBody, AgentError>`.

| Command | `ResponseBody` variant on success |
|---|---|
| `Command::Snapshot` | `ResponseBody::Snapshot(Snapshot)` |
| `Command::Query` | `ResponseBody::Nodes(Vec<Node>)`. An empty list is a success. |
| `Command::Invoke`, `Command::Custom` | `ResponseBody::Invoked { result: Option<Value>, snapshot: Option<Snapshot> }` |
| `Command::SetValue` | `ResponseBody::ValueSet { snapshot: Option<Snapshot> }` |
| `Command::WaitFor` | `ResponseBody::Satisfied { waited_ms: u64, snapshot: Option<Snapshot> }` |
| `Command::Screenshot` | `ResponseBody::Image { format, width, height, data }` |

A `snapshot` field is `None` when the command set `quiet: true`, or when
`Config::post_action_snapshot` is `false`.

To take a response apart, use `let ... else`:

```rust
let ResponseBody::Snapshot(snap) = h.send(Command::Snapshot).unwrap() else {
    panic!("expected a snapshot");
};
let submit = snap.select_unique(&Selector::Id("submit".into())).unwrap();
assert_eq!(submit.role, "button");
assert_eq!(submit.label.as_deref(), Some("Submit"));
assert!(submit.actions.contains(&"click".to_string()));
```

`Snapshot` has three lookup methods:

| Method | Returns |
|---|---|
| `snap.select_unique(&selector)` | `Result<&Node, AgentError>`: the one matching node, or `TargetNotFound` or `AmbiguousSelector`. |
| `snap.select(&selector)` | An iterator over every matching node, depth first. |
| `snap.iter()` | An iterator over every node, depth first. |

`snap.data` is the free-form payload as `Option<serde_json::Value>`.

### Assert on errors

`AgentError` implements `PartialEq`, so you can compare whole errors, or match on the variant:

```rust
use uipilot_egui::AgentError;

let err = h
    .send(Command::Invoke {
        target: Some(Selector::Id("ghost".into())),
        action: "click".into(),
        args: None,
        quiet: false,
    })
    .expect_err("there is no such widget");
assert!(matches!(err, AgentError::TargetNotFound(_)), "{err:?}");
```

The variants are `TargetNotFound(String)`, `AmbiguousSelector(String)`, `ActionRejected(String)`,
`UnknownAction(String)`, `BadArgs(String)`, `Timeout(String)`, `Unauthorized`, `ReadOnly`,
`NotSupported(String)`, `BadRequest(String)`, and `Internal(String)`.

This test checks that a verb in your `dispatch` rejects a call, and that the message reaches the
client. It assumes a `Counter` app whose `dispatch` returns
`ActionResult::Rejected("limit reached".into())` for `increment` at the limit, as in
[Add app state and custom verbs](app-state-and-verbs.md):

```rust
let mut h = TestHarness::new(Counter { count: 0, limit: 0 }, |_, _| {});
let err = h
    .send(Command::Invoke {
        target: None,
        action: "increment".into(),
        args: None,
        quiet: false,
    })
    .expect_err("limit reached");
assert_eq!(err, AgentError::ActionRejected("limit reached".into()));
```

The closure `|_, _| {}` draws nothing. That is enough when a test covers only `snapshot` and
`dispatch`.

## Configure the harness

To test with a different `Config`, use `TestHarness::with_config(config, app, ui)`. The harness
always sets `transport` to `Transport::None`, whatever the config says.

Read-only mode:

```rust
use uipilot_egui::{AgentError, Command, Config, TestHarness};

let config = Config {
    read_only: true,
    ..Default::default()
};
let mut h = TestHarness::with_config(config, Counter { count: 0, limit: 10 }, |_, _| {});

assert!(h.send(Command::Snapshot).is_ok());
let err = h
    .send(Command::Invoke {
        target: None,
        action: "increment".into(),
        args: None,
        quiet: false,
    })
    .expect_err("read-only mode blocks actions");
assert_eq!(err, AgentError::ReadOnly);
```

A settle policy that waits until the UI stops asking for repaints, for at most eight frames:

```rust
use uipilot_egui::{Config, SettleUntil};

let config = Config {
    settle: SettleUntil::Idle { max_frames: 8 },
    ..Default::default()
};
```

With `enabled: false`, every command returns `AgentError::NotSupported`. For every field, see
[Configuration and transports](../reference/configuration.md).

## Step frames and reach the app

| Method | What it does |
|---|---|
| `h.step()` | Runs one frame and sends nothing. |
| `h.app()` | Borrows the wrapped app. |
| `h.app_mut()` | Borrows the wrapped app mutably, so a test can change state as a background task would. |
| `h.hub()` | Returns the `CommandHub`. `hub.submit(command)` queues a command and returns a receiver without running frames. |
| `h.kittest()` | Returns the underlying `egui_kittest::Harness`, for simulated input and for kittest's own queries. |
| `h.max_frames_per_command` | A public field: the number of frames `send` runs before it gives up. The default is `32`. |

If `send` runs `max_frames_per_command` frames without an answer, it returns
`AgentError::Timeout` with the detail "command not settled after 32 frames". Raise the field for
an app that needs more frames:

```rust
h.max_frames_per_command = 200;
```

The harness turns off kittest's check that every widget has an accessible name. An agent has to
work with apps as they are, and it reaches an unlabelled widget by node id.

## Wait in tests

There are two cases.

**The condition is already true, or becomes true as frames run.** Use `send`. The command
resolves in the first frame in which the predicate holds:

```rust
use uipilot_egui::Predicate;

let body = h
    .send(Command::WaitFor {
        predicate: Predicate::ValueEq {
            target: Selector::Id("name".into()),
            value: json!("Ada"),
        },
        timeout_ms: 1000,
        quiet: false,
    })
    .expect("the value is already Ada");
assert!(matches!(body, ResponseBody::Satisfied { .. }));
```

**The test itself must do something while the command waits.** `send` blocks the test until the
command is answered, so queue the command with `hub().submit`, act, step, and then read the
receiver. This example assumes the `Counter` app with a `snapshot` that includes
`Node::value("count", self.count)`:

```rust
let rx = h.hub().submit(Command::WaitFor {
    predicate: Predicate::ValueEq {
        target: Selector::Id("count".into()),
        value: json!(1),
    },
    timeout_ms: 10_000,
    quiet: false,
});

h.step();
assert!(rx.try_recv().is_err(), "the predicate doesn't hold yet");

h.app_mut().count = 1; // the change the command waits for
h.step();
h.step();

let body = rx.try_recv().expect("answered").expect("satisfied");
assert!(matches!(body, ResponseBody::Satisfied { .. }));
```

The same pattern lets one command wait while `send` runs another. This is how to test that an
event is observable:

```rust
let rx = h.hub().submit(Command::WaitFor {
    predicate: Predicate::Exists(Selector::Label("saved".into())),
    timeout_ms: 10_000,
    quiet: false,
});
h.send(Command::Invoke {
    target: Some(Selector::Id("save".into())),
    action: "click".into(),
    args: None,
    quiet: false,
})
.unwrap();
h.step();
let body = rx.try_recv().expect("the event resolved the wait").expect("satisfied");
assert!(matches!(body, ResponseBody::Satisfied { .. }));
```

### Timeouts

`timeout_ms` is measured in real time, and harness frames run much faster than real time. Two
limits therefore apply to a `WaitFor` that you pass to `send`:

- When `timeout_ms` passes first, the command returns `AgentError::Timeout` with the detail
  "predicate not satisfied after N ms".
- When `max_frames_per_command` frames run first, `send` returns `AgentError::Timeout` with the
  detail "command not settled after 32 frames".

To test that a wait times out, use a short timeout:

```rust
let err = h
    .send(Command::WaitFor {
        predicate: Predicate::Exists(Selector::Id("never".into())),
        timeout_ms: 1,
        quiet: false,
    })
    .expect_err("nothing has that id");
assert!(matches!(err, AgentError::Timeout(_)), "{err:?}");
```

## Test plain egui widgets

With the `accesskit-introspection` feature, the snapshot is empty until one pass has completed.
Start each such test with a wait, and then act by label:

```rust
#[derive(Default)]
struct PlainApp {
    count: i32,
}

impl AgentApp for PlainApp {}

#[test]
fn plus_button_counts() {
    let mut h = TestHarness::new(PlainApp::default(), |app, ui| {
        if ui.button("Plus").clicked() {
            app.count += 1;
        }
    });
    h.send(Command::WaitFor {
        predicate: Predicate::Exists(Selector::Label("Plus".into())),
        timeout_ms: 5000,
        quiet: true,
    })
    .expect("the accessibility tree is ready");

    h.send(Command::Invoke {
        target: Some(Selector::Label("Plus".into())),
        action: "click".into(),
        args: None,
        quiet: true,
    })
    .expect("click succeeds");
    assert_eq!(h.app().count, 1);
}
```

This test needs `features = ["test-harness", "accesskit-introspection"]` in
`[dev-dependencies]`. Tests that use only the `uipilot_egui::widgets` helpers don't need the
first wait.

## Screenshots under the harness

The harness has no renderer, so `Command::Screenshot` returns `AgentError::NotSupported` after a
few frames. Without the `screenshot` feature, it returns `NotSupported` at once.

```rust
let err = h.send(Command::Screenshot).expect_err("no renderer in a headless test");
assert!(matches!(err, AgentError::NotSupported(_)), "{err:?}");
```

`TestHarness` doesn't set up a renderer, so test what the agent sees through snapshots, and test
pixels in a separate rendering test.

## Test over a real transport

A harness test covers the command layer. To also cover the socket or pipe, start the app's
`Control` with a transport inside a test, run frames on one thread, and connect a client from
another. The repository's own tests do this in
[`uipilot_egui/tests/transports.rs`](https://github.com/methodify/uipilot/blob/master/uipilot_egui/tests/transports.rs)
and
[`uipilot/tests/mcp.rs`](https://github.com/methodify/uipilot/blob/master/uipilot/tests/mcp.rs).
Most apps don't need this: the transports are tested in uipilot itself.

## Related pages

- [Make widgets addressable](widgets.md): which node and actions each widget produces.
- [Add app state and custom verbs](app-state-and-verbs.md): the `snapshot` and `dispatch` code
  that these tests exercise.
- [Selectors and predicates](../reference/selectors-and-predicates.md): every selector and
  predicate.
- [How a command runs](../guide/how-commands-run.md): why an action takes more than one frame.
