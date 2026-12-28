//! The demo's view: a counter, a toggle, a slider, and a text field.
//!
//! Every element the agent should reach has an accessibility role, and the
//! ones it should address by name have an `accessibility_id`.

use std::ops::Range;

use serde_json::json;
use uipilot_gpui::gpui::{
    App, Bounds, Context, ElementInputHandler, Entity, EntityInputHandler, FocusHandle, Pixels,
    Role, SharedString, Toggled, UTF16Selection, Window, accesskit, canvas, div, prelude::*, px,
    rgb,
};
use uipilot_gpui::{Action, ActionResult, AgentView, Node, Snapshot, SnapshotCx};

pub struct Demo {
    pub count: i64,
    pub dark: bool,
    pub volume: f64,
    pub name: Entity<TextField>,
}

impl Demo {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| TextField::new("name", cx));
        // Redraw the greeting when the field changes.
        cx.observe(&name, |_, _, cx| cx.notify()).detach();
        Self {
            count: 0,
            dark: false,
            volume: 5.0,
            name,
        }
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.count = 0;
        self.volume = 5.0;
        uipilot_gpui::emit(cx, "reset", json!({ "count": self.count }));
        cx.notify();
    }
}

impl AgentView for Demo {
    fn agent_snapshot(&mut self, cx: &mut SnapshotCx<'_>) -> Snapshot {
        let name = self.name.read(cx.app()).text.clone();
        cx.default_snapshot()
            // State that is not a widget.
            .node(Node::value("clicks", self.count))
            .with_data(&json!({ "count": self.count, "dark": self.dark, "name": name }))
    }

    fn agent_dispatch(&mut self, action: &Action, cx: &mut Context<Self>) -> ActionResult {
        match action.name() {
            "reset" => {
                self.reset(cx);
                ActionResult::ok()
            }
            "add" => {
                let Some(amount) = action.args().and_then(|args| args.get("amount")?.as_i64())
                else {
                    return ActionResult::BadArgs("`amount` must be an integer".into());
                };
                self.count += amount;
                cx.notify();
                ActionResult::with(&self.count)
            }
            _ => ActionResult::Unhandled,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = self.name.read(cx).text.clone();
        let (bg, fg) = if self.dark {
            (rgb(0x1e1e2e), rgb(0xcdd6f4))
        } else {
            (rgb(0xeff1f5), rgb(0x4c4f69))
        };
        let button = || {
            div()
                .px_3()
                .py_1()
                .rounded_md()
                .bg(rgb(0x89b4fa))
                .text_color(rgb(0x1e1e2e))
                .cursor_pointer()
        };
        div()
            .id("demo")
            .role(Role::Application)
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(bg)
            .text_color(fg)
            .child(
                div()
                    .flex()
                    .gap_3()
                    .items_center()
                    .child(
                        button()
                            .id("increment")
                            .role(Role::Button)
                            .accessibility_id("increment")
                            .aria_label("Increment")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.count += 1;
                                cx.notify();
                            }))
                            .child("Increment"),
                    )
                    .child(
                        div()
                            .id("count")
                            .role(Role::Label)
                            .accessibility_id("count")
                            .aria_label(SharedString::from(format!("Count: {}", self.count)))
                            .child(format!("Count: {}", self.count)),
                    )
                    .child(
                        button()
                            .id("reset")
                            .role(Role::Button)
                            .accessibility_id("reset")
                            .aria_label("Reset")
                            .on_click(cx.listener(|this, _, _, cx| this.reset(cx)))
                            .child("Reset"),
                    ),
            )
            .child(
                div()
                    .id("dark")
                    .role(Role::Switch)
                    .accessibility_id("dark")
                    .aria_label("Dark mode")
                    .aria_toggled(if self.dark {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dark = !this.dark;
                        cx.notify();
                    }))
                    .child(if self.dark {
                        "[x] Dark mode"
                    } else {
                        "[ ] Dark mode"
                    }),
            )
            .child(
                div()
                    .id("volume")
                    .role(Role::Slider)
                    .accessibility_id("volume")
                    .aria_label("Volume")
                    .aria_numeric_value(self.volume)
                    .aria_min_numeric_value(0.0)
                    .aria_max_numeric_value(10.0)
                    // The element says how an agent (or a screen reader) sets it.
                    .on_a11y_action(accesskit::Action::SetValue, {
                        let this = cx.entity().downgrade();
                        move |data, _, cx| {
                            let Some(accesskit::ActionData::NumericValue(value)) = data else {
                                return;
                            };
                            let value = value.clamp(0.0, 10.0);
                            this.update(cx, |this, cx| {
                                this.volume = value;
                                cx.notify();
                            })
                            .ok();
                        }
                    })
                    .child(format!("Volume: {}", self.volume)),
            )
            .child(self.name.clone())
            .child(
                div()
                    .id("greeting")
                    .role(Role::Label)
                    .accessibility_id("greeting")
                    .aria_label(SharedString::from(format!("Hello, {name}")))
                    .child(format!("Hello, {name}")),
            )
    }
}

/// A minimal single-line text field. Text goes in at the end; the agent and
/// the platform's IME both reach it through GPUI's input handler.
pub struct TextField {
    id: &'static str,
    focus: FocusHandle,
    pub text: String,
}

impl TextField {
    pub fn new(id: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            id,
            focus: cx.focus_handle(),
            text: String::new(),
        }
    }

    fn utf8_range(&self, range: &Range<usize>) -> Range<usize> {
        let offset = |utf16: usize| {
            let mut seen = 0;
            for (index, ch) in self.text.char_indices() {
                if seen >= utf16 {
                    return index;
                }
                seen += ch.len_utf16();
            }
            self.text.len()
        };
        offset(range.start)..offset(range.end)
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _adjusted: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        Some(self.text[self.utf8_range(&range)].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self.text.encode_utf16().count();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = match range {
            Some(range) => self.utf8_range(&range),
            None => self.text.len()..self.text.len(),
        };
        self.text.replace_range(range, text);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range, new_text, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        _point: uipilot_gpui::gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Render for TextField {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let focus = self.focus.clone();
        div()
            .id(self.id)
            .role(Role::TextInput)
            .accessibility_id(self.id)
            .aria_label("Name")
            .aria_value(SharedString::from(self.text.clone()))
            .track_focus(&self.focus)
            .w(px(240.))
            .h(px(28.))
            .px_2()
            .border_1()
            .border_color(rgb(0x7f849c))
            .child(self.text.clone())
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx: &mut App| {
                        window.handle_input(&focus, ElementInputHandler::new(bounds, entity), cx);
                    },
                )
                .absolute()
                .size_full(),
            )
    }
}
