# Using gpui_agent from GitHub

`gpui_agent` lets an agent drive and inspect a GPUI app through semantic commands and structured
snapshots. It speaks the same wire protocol as `egui_agent`, so the MCP server and CLI described
in [Using egui_agent from GitHub](USAGE.md) work against a GPUI app unchanged.

The crates aren't on crates.io. Cargo fetches them from
`https://github.com/methodify/egui_agent`; you don't need a local clone.

## 1. Add the crate

In your app's `Cargo.toml`:

```toml
[dependencies]
gpui_agent = { git = "https://github.com/methodify/egui_agent", tag = "v0.5.0", features = ["pipe"] }
```

To use the `gpui-fast` engine instead of GPUI, turn the default features off:

```toml
gpui_agent = { git = "https://github.com/methodify/egui_agent", tag = "v0.5.0", default-features = false, features = ["gpui-fast", "font-kit", "x11", "wayland", "pipe"] }
```

On Windows, turning the default features off is required for `gpui-fast`: with both engines in
the build, linking fails with `CVT1100: duplicate resource`.

Your app must build against the same GPUI that `gpui_agent` does: `gpui` 0.3, or `gpui-fast`
0.1.23 or later. GPUI types cross the API boundary, so a second copy of GPUI in the build fails
with errors such as "expected `gpui::App`, found `gpui::App`".

| Feature | What you get |
|---|---|
| `gpui-pre` *(default)* | Builds against `gpui` 0.3 |
| `gpui-fast` | Builds against `gpui-fast` |
| `font-kit` *(default)* | GPUI's text backend on macOS. No effect elsewhere |
| `x11`, `wayland` *(default)* | Mirror GPUI's Linux features of the same names. Keep them in step with your app |
| `uds` *(default)* | Unix-socket transport (Linux and macOS) |
| `pipe` | Windows named-pipe transport; a local socket elsewhere |
| `ws` | WebSocket transport on 127.0.0.1 |
| `stdio` | Newline-delimited JSON on stdin and stdout |
| `runtime_shaders` | Compiles GPUI's Metal shaders when the app starts, not at build time. For a Mac without Xcode's Metal toolchain; no effect elsewhere |
| `screenshot-render` | The `screenshot` command, drawn by GPUI's renderer. Turns on GPUI's `test-support` feature. Windows and macOS |
| `screenshot-capture` | The `screenshot` command, captured from the OS with the `xcap` crate. Windows and macOS. Needs an unlocked desktop session with the window on screen |

You can enable both screenshot features. The renderer is tried first, and the OS capture is the
fallback.

## 2. Wire it up

Two changes to `main`: build the application through `Control`, and attach inside `run`.

```rust
use gpui_agent::{Config, Control, Transport};

fn main() {
    let control = Control::spawn(Config {
        // Off unless asked for. When this is false, `control.application()`
        // returns the plain GPUI application and `attach` does nothing.
        enabled: std::env::var_os("MYAPP_AGENT").is_some(),
        transport: Transport::Pipe("myapp.agent".into()),
        auth: gpui_agent::Auth::from_env("MYAPP_AGENT_TOKEN"),
        ..Default::default()
    });

    // In place of `gpui_platform::application()`:
    control.application().run(move |cx| {
        control.attach(cx);
        cx.open_window(Default::default(), |_, cx| cx.new(MyView::new)).detach();
    });
}
```

If you build the application yourself, wrap your platform instead:

```rust
let platform = control.platform(gpui_platform::current_platform(false));
gpui::Application::with_platform(platform).run(/* ... */);
```

That is enough for an agent to see and act on every element that has an accessibility role.

## 3. Make elements addressable

The agent reads the accessibility tree GPUI builds. An element appears in it when it has an
element id and a role. To give an element a stable name, add `accessibility_id`:

```rust
div()
    .id("save")
    .role(Role::Button)
    .accessibility_id("save")        // what {"id": "save"} matches
    .aria_label("Save")              // what {"label": "Save"} matches
    .on_click(cx.listener(|this, _, _, cx| this.save(cx)))
```

The same properties serve screen readers and UI Automation, so this work is not agent-specific.

| To expose | Use |
|---|---|
| A value the agent can read | `aria_value`, `aria_numeric_value`, or `aria_toggled` |
| A value the agent can set | `.on_a11y_action(accesskit::Action::SetValue, ...)` |
| A toggle | `aria_toggled` plus `on_click`; `set_value true` clicks only when the state differs |
| A text input | `Role::TextInput` on an element that registers a GPUI input handler |
| Expanded or selected state | `aria_expanded`, `aria_selected` (reported in the node's `attrs`) |

## 4. Add your own state and verbs

To add app state to the snapshot, or verbs that aren't a widget, implement `AgentView` on your
root view and attach its entity:

```rust
use gpui_agent::{Action, ActionResult, AgentView, Node, Snapshot, SnapshotCx};

impl AgentView for Workbench {
    fn agent_snapshot(&mut self, cx: &mut SnapshotCx<'_>) -> Snapshot {
        cx.default_snapshot()                                   // windows + events
            .node(Node::value("open_tabs", self.tabs.len()))    // state that isn't a widget
            .with_data(&self.diagnostics())                     // free-form JSON
    }

    fn agent_dispatch(&mut self, action: &Action, cx: &mut Context<Self>) -> ActionResult {
        match action.name() {
            "run_query" => { self.run_query(cx); ActionResult::ok() }
            _ => ActionResult::Unhandled,                       // let the agent act on the element
        }
    }
}

// Inside `run`, once the window is open:
control.attach_app(window.entity(cx)?, cx);
```

`dispatch` runs first for every `invoke`, `set_value`, and `custom` command. Return `Unhandled` to
fall through to the element or to a built-in verb.

To surface a moment the agent should notice (a toast, a finished job), emit an event:

```rust
gpui_agent::emit(cx, "query_finished", serde_json::json!({ "rows": 1200 }));
```

An agent waits for it with the predicate `{"exists": {"label": "query_finished"}}`.

## 5. Drive it

Install the tools once (see [Using egui_agent from GitHub](USAGE.md#3-install-the-mcp-server-and-cli-no-clone-needed)),
then:

```sh
MYAPP_AGENT=1 cargo run
egui-agent-cli --pipe myapp.agent snapshot
egui-agent-cli --pipe myapp.agent invoke click --target '{"id":"save"}'
egui-agent-cli --pipe myapp.agent set-value '{"id":"name"}' '"Ada"'
egui-agent-cli --pipe myapp.agent invoke key --args '{"keys":"ctrl-s"}'
egui-agent-cli --pipe myapp.agent wait-for '{"exists":{"label":"query_finished"}}' --timeout 30000
```

On Linux and macOS with the `uds` transport, pass `--socket /path/to.sock` in place of `--pipe`.

### Actions on an element

| Action | Effect |
|---|---|
| `click` | Runs the element's click handling |
| `focus`, `blur` | Moves keyboard focus |
| `double_click`, `right_click`, `hover` | Mouse events at the element's center |
| `scroll` with `{"dx": 0, "dy": -120}` | A scroll at the element's center, in pixels |
| `increment`, `decrement`, `expand`, `collapse`, `scroll_into_view`, `show_context_menu`, ... | Sent when the element registered a listener for it. The node's `actions` lists what it supports |

### Built-in verbs with no target

| Verb | Arguments | Effect |
|---|---|---|
| `key` | `{"keys": "ctrl-s"}` | Presses keystrokes; separate a sequence with spaces |
| `type` | `{"text": "select 1"}` | Types into the focused element |
| `action` | `{"name": "editor::Save"}` | Dispatches a registered GPUI action |
| `windows` | none | Lists windows |
| `target_window` | `{"id": "window:3"}` | Scopes later commands to one window. Send no id to clear it |

### Several windows

The snapshot has one `window` node per open window. A selector searches all of them. When it
matches in more than one, a single match in the active window wins; otherwise the command fails
with `ambiguous_selector`, and you scope it with `target_window`.

## 6. Test your app with it

`gpui_agent::test::run` starts the application and hands your test a `Driver`. It needs no
socket. On Linux the application is headless and needs no display.

GPUI tests need their own runner. On macOS, GPUI must start on the main thread, and quitting the
app ends the process, so Rust's default harness can't run them. Turn that harness off for the test
target in `Cargo.toml`:

```toml
[[test]]
name = "agent"
harness = false
```

Then write the tests in `tests/agent.rs` as plain functions, without `#[test]`, and list them in
`test_main!`:

```rust
use gpui_agent::test::run;
use gpui_agent::{Config, Selector};

fn increment_updates_the_count() {
    run(
        Config::default(),
        |_cx| (),                                   // setup; return your AgentApp, or ()
        async |agent, cx| {
            cx.open_window(Default::default(), |_, cx| cx.new(Counter::new))
                .await
                .unwrap();
            agent.click(Selector::Id("increment".into())).await.unwrap();
            let count = agent.query(Selector::Id("count".into())).await;
            assert_eq!(count[0].label.as_deref(), Some("Count: 1"));
        },
    );
}

gpui_agent::test_main! {
    increment_updates_the_count,
}
```

`test_main!` runs each test in its own process, one at a time, on every platform. Name filters work
as usual: `cargo test --test agent increment`. The runner also accepts `--exact`, `--skip`,
`--list`, and `--nocapture`, and ignores other flags. If you leave a function out of the list, the
compiler warns that it is unused.

Make `run` the last call in each test. On macOS it doesn't return, so code after it never runs.

GPUI's headless mode can't open windows on Windows or macOS, so there the test runs on the real
platform. Open windows with `WindowOptions { show: false, focus: false, ..Default::default() }` to
keep them off screen. `body` starts as soon as `setup` returns.

## Troubleshooting

- **The snapshot has windows but no elements.** No element has both an id and a role. Add
  `.id(...)` and `.role(...)`.
- **The snapshot has no windows.** The application wasn't built through `control.application()`
  or `control.platform(...)`.
- **`set_value` on a text input returns `not_supported`.** The input's handler doesn't report its
  text for an oversized range. Register `on_a11y_action(Action::SetValue, ...)` on the element, or
  handle `set_value` in `dispatch`.
- **The build fails on macOS with `cannot execute tool 'metal' due to missing Metal Toolchain`.**
  Xcode ships the Metal compiler as a separate download. Enable the `runtime_shaders` feature, or
  install the compiler with `xcodebuild -downloadComponent MetalToolchain`.
- **A macOS app draws no text.** Default features are off, and `font-kit` went with them. Add
  `font-kit` to the feature list.
- **A test panics on macOS with `Mac platform not created on main thread`.** The test runs under
  Rust's default harness. Set `harness = false` and use `test_main!`, as section 6 shows.
- **Linking fails on Linux with `unable to find library -lxkbcommon-x11`.** Install
  `libxkbcommon-x11-dev`, or build without the `x11` feature.
- **Linking fails on Windows with `CVT1100: duplicate resource. type:MANIFEST`.** Both engines
  are in the build. Use `default-features = false` with `gpui-fast`. For this repo's own tests:
  `cargo test --no-default-features --features gpui-fast` in `gpui_agent/`.
- **`screenshot` returns `not_supported`.** Enable `screenshot-render` or `screenshot-capture`.
  Linux has neither.
