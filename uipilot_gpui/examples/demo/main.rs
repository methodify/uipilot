//! A GPUI app with the agent attached.
//!
//! ```text
//! GPUI_DEMO_AGENT=1 cargo run --example demo   (from uipilot_gpui/)
//! cargo run -p uipilot --bin uipilot -- --socket /tmp/uipilot_gpui_demo.sock snapshot
//! ```

mod view;

use uipilot_gpui::gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use uipilot_gpui::{Config, Control, Transport};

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
    Transport::UnixSocket("/tmp/uipilot_gpui_demo.sock".into())
}

#[cfg(not(unix))]
fn transport() -> Transport {
    Transport::Pipe("uipilot_gpui_demo".into())
}
