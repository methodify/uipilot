//! A view that reacts to what the pointer tests send: modifier keys on a
//! click, a drag onto a drop target, files dropped from outside, and a button
//! that another element covers.

use uipilot_gpui::gpui::{
    Context, ExternalPaths, Role, SharedString, Window, div, prelude::*, px, rgb,
};

/// What the chip carries while it is dragged.
struct Chip;

/// What follows the pointer during the drag.
struct Ghost;

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("chip")
    }
}

#[derive(Default)]
pub struct Pointer {
    picked: String,
    binned: bool,
    files: Vec<String>,
    covered_clicks: u32,
}

impl Pointer {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self::default()
    }
}

fn status(id: &'static str, text: String) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Label)
        .accessibility_id(id)
        .aria_label(SharedString::from(text.clone()))
        .child(text)
}

impl Render for Pointer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let block = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .role(Role::Button)
                .accessibility_id(id)
                .aria_label(label)
                .w(px(120.))
                .h(px(40.))
                .bg(rgb(0x89b4fa))
                .child(label)
        };
        div()
            .id("pointer")
            .role(Role::Application)
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .child(block("pick", "Pick").on_click(cx.listener(
                |this, event: &uipilot_gpui::gpui::ClickEvent, _, cx| {
                    let modifiers = event.modifiers();
                    let mut held = Vec::new();
                    if modifiers.control {
                        held.push("ctrl");
                    }
                    if modifiers.shift {
                        held.push("shift");
                    }
                    this.picked = if held.is_empty() {
                        "plain".into()
                    } else {
                        held.join("+")
                    };
                    cx.notify();
                },
            )))
            .child(status("picked", format!("Picked: {}", self.picked)))
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(block("chip", "Chip").on_drag(Chip, |_, _, _, cx| cx.new(|_| Ghost)))
                    .child(
                        block("bin", "Bin").on_drop(cx.listener(|this, _: &Chip, _, cx| {
                            this.binned = true;
                            cx.notify();
                        })),
                    ),
            )
            .child(status("binned", format!("Binned: {}", self.binned)))
            .child(block("files", "Files").on_drop(cx.listener(
                |this, paths: &ExternalPaths, _, cx| {
                    this.files = paths
                        .paths()
                        .iter()
                        .map(|path| path.display().to_string())
                        .collect();
                    cx.notify();
                },
            )))
            .child(status(
                "dropped",
                format!("Dropped: {}", self.files.join(", ")),
            ))
            .child(
                // The cover sits over the button and takes the mouse.
                div()
                    .relative()
                    .w(px(120.))
                    .h(px(40.))
                    .child(
                        block("covered", "Covered").on_click(cx.listener(|this, _, _, cx| {
                            this.covered_clicks += 1;
                            cx.notify();
                        })),
                    )
                    .child(div().absolute().top_0().left_0().size_full().occlude()),
            )
            .child(status(
                "covered_clicks",
                format!("Covered clicks: {}", self.covered_clicks),
            ))
    }
}
