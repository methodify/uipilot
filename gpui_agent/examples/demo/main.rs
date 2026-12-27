//! A GPUI app with the agent attached.
//!
//! ```text
//! GPUI_DEMO_AGENT=1 cargo run --example demo   (from gpui_agent/)
//! cargo run -p egui_agent_mcp --bin egui-agent-cli -- --socket /tmp/gpui_agent_demo.sock snapshot
//! ```

mod view;

use gpui_agent::gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_agent::{Config, Control, Transport};

fn main() {
    let control = Control::spawn(Config {
        // Off unless asked for: without the variable this is a plain GPUI app.
        enabled: std::env::var_os("GPUI_DEMO_AGENT").is_some(),
        transport: transport(),
        ..Default::default()
    });
    let headless = std::env::var_os("GPUI_DEMO_HEADLESS").is_some();
    let application = if headless {
        control.headless_application()
    } else {
        control.application()
    };
    application.run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(480.), px(320.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        let control = control.clone();
        cx.spawn(async move |cx| {
            let window = cx
                .open_window(options, |_, cx| cx.new(view::Demo::new))
                .await
                .expect("the demo window opens");
            cx.update(|cx| {
                let demo = window.entity(cx).expect("the demo view exists");
                control.attach_app(demo, cx);
                cx.activate(true);
            });
        })
        .detach();
    });
}

#[cfg(unix)]
fn transport() -> Transport {
    Transport::UnixSocket("/tmp/gpui_agent_demo.sock".into())
}

#[cfg(not(unix))]
fn transport() -> Transport {
    Transport::Pipe("gpui_agent_demo".into())
}
