# uipilot

Drive your egui or GPUI app by its structure, not its pixels.

uipilot gives a native Rust GUI app a control channel. An MCP client, a script, or an in-process
test reads the app as a tree of named nodes and acts on them by name. It needs no screenshots and
no pixel coordinates.

**Documentation: [ui-pilot.dev](https://ui-pilot.dev)**, or read the same pages as markdown in
[`docs/`](docs/index.md).

| Crate | What it is |
|---|---|
| [`uipilot_egui`](https://crates.io/crates/uipilot_egui) | Integration for egui and eframe apps |
| [`uipilot_gpui`](https://crates.io/crates/uipilot_gpui) | Integration for GPUI apps (`gpui` 0.3 or `gpui-fast`) |
| [`uipilot`](https://crates.io/crates/uipilot) | The tools: the `uipilot` command-line client and the `uipilot-mcp` MCP server |
| [`uipilot_core`](https://crates.io/crates/uipilot_core) | The shared core: wire protocol, command queue, transports, client |
| [`uipilot_macros`](https://crates.io/crates/uipilot_macros) | `#[derive(Snapshot)]` for `uipilot_egui` |

Both integrations speak one wire protocol, so the same tools drive either kind of app.

## A first look

Add the crate for your toolkit, then wrap your app. For egui:

```toml
[dependencies]
uipilot_egui = "0.6"
```

```rust
use uipilot_egui::AgentApp;

#[derive(Default)]
struct MyApp { count: u32 }

impl AgentApp for MyApp {}

impl eframe::App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // A normal button that an agent can also see and click, by the id "increment".
        if uipilot_egui::widgets::button(ui, "increment", "+1").clicked() {
            self.count += 1;
        }
    }
}

fn main() -> eframe::Result {
    let control = uipilot_egui::Control::spawn(uipilot_egui::Config {
        transport: uipilot_egui::Transport::UnixSocket("/tmp/myapp.agent.sock".into()),
        enabled: std::env::var("MYAPP_AGENT").is_ok(), // off unless you opt in
        ..Default::default()
    });
    eframe::run_native("MyApp", Default::default(), Box::new(move |cc| {
        control.bind_context(cc.egui_ctx.clone());
        Ok(Box::new(uipilot_egui::wrap(MyApp::default(), control)))
    }))
}
```

Then drive it:

```console
$ cargo install uipilot
$ uipilot --socket /tmp/myapp.agent.sock snapshot
$ uipilot --socket /tmp/myapp.agent.sock invoke click --target '{"id":"increment"}'
```

Or point an MCP client at `uipilot-mcp --socket /tmp/myapp.agent.sock`.

Where to go next:

- [egui quickstart](docs/egui/quickstart.md)
- [GPUI quickstart](docs/gpui/quickstart.md)
- [Drive an app from the command line](docs/guide/cli.md)
- [Connect an MCP client](docs/guide/mcp.md)
- [Security model](docs/guide/security.md): the channel is off unless you enable it, local only,
  with an optional token, a read-only mode, and an audit log.

## Formerly egui_agent

Before 0.5.0 this project was named `egui_agent`, with the sister crate `gpui_agent`. Types,
features, and the wire protocol kept their names; the crates, the tools, and the tools'
environment variables changed. The [docs index](docs/index.md) has the full table, and
[CHANGELOG.md](CHANGELOG.md) has the details.

## This repository

The root is a cargo workspace for `uipilot_core`, `uipilot_egui`, `uipilot_macros`, `uipilot`, and
`examples/demo_app`. `uipilot_gpui` is a workspace of its own in `uipilot_gpui/`, because GPUI 0.3
and egui 0.37 can't share a lockfile; run its cargo commands from that directory.

Maintainer design notes are in [docs/design-egui.md](docs/design-egui.md) and
[docs/design-gpui.md](docs/design-gpui.md). The site generator is in [`site/`](site/README.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.
