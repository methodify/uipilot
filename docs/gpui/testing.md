---
title: Test a GPUI app
description: Write integration tests that open a GPUI window and drive it with uipilot_gpui commands through a Driver, using test::run and the test_main! runner on Linux, Windows, and macOS.
---

# Test a GPUI app

This page shows how to write an integration test that opens a window of your GPUI app and drives
it with the same commands an agent sends. The test needs no socket and, on Linux, no display.

Three pieces do the work:

- `uipilot_gpui::test::run` starts the application, attaches the agent, and hands your test a
  `Driver`.
- `Driver` sends commands straight into the command queue and returns the responses.
- `uipilot_gpui::test_main!` is the test runner. It runs each test on the main thread of its own
  process, which macOS requires. Use it on every platform.

## Set up the test target

GPUI tests need their own runner, so turn Rust's default harness off for the test target. In
`Cargo.toml`:

```toml
[dependencies]
uipilot_gpui = "0.6"

[[test]]
name = "agent"
harness = false
```

The `test` module is part of the crate with no extra feature. The tests need no transport feature
either, because they don't use a socket.

An integration test can only use what your crate exports. Put the views under test in a library
target, and declare them `pub`.

## Write a first test

Write each test in `tests/agent.rs` as a plain function, without `#[test]`, and list it in
`test_main!`:

```rust
use myapp::Counter;
use uipilot_gpui::gpui::{App, AppContext as _, WindowOptions};
use uipilot_gpui::test::run;
use uipilot_gpui::{Config, Selector};

/// Hidden windows: on Windows and macOS the tests run on the real platform.
fn hidden() -> WindowOptions {
    WindowOptions {
        show: false,
        focus: false,
        ..Default::default()
    }
}

fn increment_updates_the_count() {
    run(
        Config::default(),
        // Setup: return your AgentApp, or () for none.
        |_cx: &mut App| (),
        // Body: open windows, send commands, assert.
        async |agent, cx| {
            cx.open_window(hidden(), |_, cx| cx.new(|_| Counter::default()))
                .await
                .expect("the window opens");

            agent.click(Selector::Id("increment".into())).await.unwrap();

            let count = agent.query(Selector::Id("count".into())).await;
            assert_eq!(count[0].label.as_deref(), Some("Count: 1"));
        },
    );
}

uipilot_gpui::test_main! {
    increment_updates_the_count,
}
```

`Counter` is the view from the [GPUI quickstart](quickstart.md), exported from the `myapp` library
with `#[derive(Default)]`. Its button has `.accessibility_id("increment")`, and its label has
`.accessibility_id("count")`.

Run the tests:

```console
$ cargo test --test agent
```

Make `run` the last call in each test function. On macOS, `run` doesn't return, so code after it
never runs there.

## What `run` does

```rust
pub fn run<A: AgentApp>(
    cfg: Config,
    setup: impl FnOnce(&mut App) -> A + 'static,
    body: impl AsyncFnOnce(Driver, &mut AsyncApp) + 'static,
)
```

1. It creates a `Control` from `cfg`. The config must have `enabled: true`, which
   `Config::default()` has. `Config::default()` also has no transport, so nothing listens on a
   socket.
2. It starts the application: headless on Linux, the real platform on Windows and macOS.
3. It calls `setup` inside `Application::run`. Open windows there if you like, and return the
   `AgentApp` to attach. Return `()` for an app with no state or verbs of its own.
4. It attaches the agent and starts `body`. Windows that `setup` opened exist by then, and `body`
   can open more.
5. When `body` returns, the application quits. A panic in `body` fails the test, so `assert!` and
   `unwrap` work as usual. An app that quits before `body` returns also fails the test.

To test with another configuration, pass it as `cfg`. This test checks read-only mode:

```rust
use uipilot_gpui::AgentError;

fn read_only_rejects_clicks() {
    let cfg = Config {
        read_only: true,
        ..Default::default()
    };
    run(cfg, |_cx: &mut App| (), async |agent, cx| {
        cx.open_window(hidden(), |_, cx| cx.new(|_| Counter::default()))
            .await
            .expect("the window opens");
        let result = agent.click(Selector::Id("increment".into())).await;
        assert!(matches!(result, Err(AgentError::ReadOnly)));
    });
}
```

## The `Driver`

Every `Driver` method is one command. Each waits for the response, and for an action, the response
arrives after the UI has redrawn. A query after a click sees the click's effect with no sleep.

| Method | Sends | Returns |
|---|---|---|
| `request(command: Command)` | Any command | `Response`, which is `Result<ResponseBody, AgentError>` |
| `snapshot()` | `snapshot` | `Snapshot`. Panics on an error |
| `query(target: Selector)` | `query` | `Vec<Node>`, every node the selector matches. Panics on an error |
| `invoke(target: Option<Selector>, action: &str, args: Option<Value>)` | `invoke` | `Result<Option<Value>, AgentError>`: the action's result |
| `click(target: Selector)` | `invoke` with the action `click` | `Result<(), AgentError>` |
| `set_value(target: Selector, value: impl Into<Value>)` | `set_value` | `Result<(), AgentError>` |
| `wait_for(predicate: Predicate, timeout_ms: u64)` | `wait_for` | `Result<(), AgentError>`; `Err(AgentError::Timeout(_))` when the time runs out |

All methods are `async`. `Driver` is `Clone`.

`Value` is `uipilot_gpui::Value`, a re-export of `serde_json::Value`. The crate also re-exports
`serde_json`, so `uipilot_gpui::serde_json::json!` builds arguments.

Some examples, as lines inside a test body:

```rust
use uipilot_gpui::serde_json::json;
use uipilot_gpui::{Command, Predicate, ResponseBody, Selector};

// A verb of your app, with arguments and a result.
let result = agent.invoke(None, "add", Some(json!({ "amount": 5 }))).await.unwrap();
assert_eq!(result, Some(json!(5)));

// A toggle, a slider, and a text input.
agent.set_value(Selector::Id("dark".into()), true).await.unwrap();
agent.set_value(Selector::Id("volume".into()), 8.5).await.unwrap();
agent.set_value(Selector::Id("name".into()), "Ada").await.unwrap();

// Focus an input, then type into it.
agent.invoke(Some(Selector::Id("name".into())), "focus", None).await.unwrap();
agent.invoke(None, "type", Some(json!({ "text": "abc" }))).await.unwrap();

// Wait for an event, with a 2000 ms limit.
agent
    .wait_for(Predicate::Exists(Selector::Label("reset".into())), 2000)
    .await
    .unwrap();

// Read the whole snapshot and pick one node.
let snapshot = agent.snapshot().await;
let button = snapshot.select_unique(&Selector::Id("increment".into())).unwrap();
assert_eq!(button.role, "button");

// Send a raw command when you need the full response.
let reply = agent
    .request(Command::Invoke {
        target: Some(Selector::Id("increment".into())),
        action: "click".into(),
        args: None,
        quiet: false,
    })
    .await
    .unwrap();
let ResponseBody::Invoked { snapshot, .. } = reply else {
    panic!("unexpected reply");
};
assert!(snapshot.is_some());
```

These examples use the ids and verbs of the demo view in
[`uipilot_gpui/examples/demo/view.rs`](https://github.com/methodify/uipilot/blob/master/uipilot_gpui/examples/demo/view.rs).
The crate's own tests in
[`uipilot_gpui/tests/agent.rs`](https://github.com/methodify/uipilot/blob/master/uipilot_gpui/tests/agent.rs)
drive that view and show each call in a working test.

[Make elements addressable](elements.md) lists the actions and built-in verbs that `invoke`
accepts.

## Attach an `AgentApp` that needs the window

`setup` returns the `AgentApp`, but a root view's entity exists only after its window opens. When
your `AgentApp` is that entity, return `()` from `setup`, open the window in `body`, and replace
the attached app with `test::attach_app`:

```rust
use myapp::Demo;
use uipilot_gpui::gpui::{App, AppContext as _, AsyncApp};
use uipilot_gpui::test::{Driver, run};
use uipilot_gpui::Config;

/// Runs `body` against a window whose root view is the attached `AgentApp`.
fn demo(cfg: Config, body: impl AsyncFnOnce(Driver, &mut AsyncApp) + 'static) {
    run(
        cfg,
        |_cx: &mut App| (),
        async move |agent, cx| {
            let window = cx
                .open_window(hidden(), |_, cx| cx.new(Demo::new))
                .await
                .expect("the window opens");
            cx.update(|cx| {
                let demo = window.entity(cx).expect("the view exists");
                uipilot_gpui::test::attach_app(demo, cx);
            });
            body(agent, cx).await;
        },
    );
}

fn add_returns_the_new_count() {
    demo(Config::default(), async |agent, _| {
        let result = agent
            .invoke(None, "add", Some(uipilot_gpui::serde_json::json!({ "amount": 5 })))
            .await
            .unwrap();
        assert_eq!(result, Some(uipilot_gpui::serde_json::json!(5)));
    });
}
```

`Demo` implements `AgentView`, as
[Add app state and custom verbs](app-state-and-verbs.md) describes. A helper such as `demo` keeps
each test to its own commands and assertions.

## Platforms

| Platform | How the test runs | What you do |
|---|---|---|
| Linux | On GPUI's headless platform. No display is needed. The agent draws the frames itself | Nothing more |
| Windows | On the real platform. GPUI's headless platform can't open windows here | Open windows with `show: false` and `focus: false` |
| macOS | On the real platform, on the main thread. Quitting the app ends the process | Open windows with `show: false` and `focus: false`, and make `run` the last call in the test |

Hidden window options do no harm on Linux, so one `hidden()` helper serves every platform.

The crate's own test suite passes on Linux, Windows, and macOS (arm64).

## The test runner

Rust's default test harness runs tests on worker threads, several in one process. That fails on
macOS for two reasons: GPUI must start on the main thread, and quitting a GPUI app ends the
process. `test_main!` replaces the harness for one test target:

```rust
uipilot_gpui::test_main! {
    increment_updates_the_count,
    read_only_rejects_clicks,
    #[cfg(unix)]
    a_socket_client_drives_the_app,
}
```

The macro writes `fn main` for the target. List every test function in it. Each entry accepts
attributes such as `#[cfg(unix)]`. If you leave a function out, the compiler warns that the
function is never used, so a forgotten test doesn't go unnoticed.

The runner starts the test executable once per test and runs that test on the main thread of the
new process. Tests run one at a time. It prints results in the format of the default harness, and
it prints the output of a failed test after the run. The exit status is 0 when every test passes
and 101 when one fails.

The runner tells each child process which test to run through the `UIPILOT_GPUI_TEST` environment
variable. Don't set that variable yourself.

Command-line options:

| Option | Effect |
|---|---|
| A name, such as `increment` | Runs the tests whose names contain it. Several names select the tests that match any of them |
| `--exact` | A name must equal the test name |
| `--skip <name>` or `--skip=<name>` | Leaves out the tests that match |
| `--list` | Prints the test names and runs nothing |
| `--nocapture` | Shows each test's output while it runs |
| `--ignored` | Selects nothing, because the runner has no ignored tests |

The runner ignores every other flag. Examples:

```console
$ cargo test --test agent increment
$ cargo test --test agent -- --exact increment_updates_the_count
$ cargo test --test agent -- --nocapture
```

Differences from the default harness: tests are plain functions with no `#[test]` attribute, and
the runner has no equivalent of `#[ignore]` or `#[should_panic]`. Unit tests elsewhere in your
crate keep the default harness. Only the target with `harness = false` uses the runner.

If you want a `main` of your own, call `uipilot_gpui::test::main` from it. It takes the tests as
`&[(&str, fn())]` and returns `std::process::ExitCode`.

## Run the tests against `gpui-fast`

Your tests run against the engine that your `uipilot_gpui` dependency selects. A test that names
GPUI types through `uipilot_gpui::gpui`, as the examples on this page do, builds against either
engine with no change. [Engines, platforms, and screenshots](engines-and-platforms.md) shows how
to select `gpui-fast`.

To run the crate's own tests in a clone of the
[repository](https://github.com/methodify/uipilot), work in the `uipilot_gpui/` directory. That
crate is a cargo workspace of its own, so commands at the repository root with `--workspace` don't
cover it:

```console
$ cd uipilot_gpui
$ cargo test                      # against gpui
$ cargo test --features gpui-fast # against gpui-fast, on Linux
```

On Windows and macOS, a build can use only one engine, so run the `gpui-fast` tests with
`cargo test --no-default-features --features gpui-fast,font-kit,uds`. On a Mac without Xcode's Metal
toolchain, add the `runtime_shaders` feature to each command.

## Why GPUI's `TestAppContext` isn't used

GPUI's `TestAppContext` builds its own test platform, and that platform is private to GPUI. The
agent reads the accessibility tree through a wrapper around the platform, and it can't wrap a
platform it can't name, so `test::run` starts a real application.

## Next steps

- [Make elements addressable](elements.md): the actions and verbs a test can send.
- [Selectors and predicates](../reference/selectors-and-predicates.md): what `query` and
  `wait_for` accept.
- [Commands, responses, and errors](../reference/commands.md): every `Command`, `ResponseBody`,
  and `AgentError` variant.
