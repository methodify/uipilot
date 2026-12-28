//! Input the agent sends through GPUI's own event paths.

use serde_json::Value;
use uipilot_core::AgentError;

use crate::g::{
    App, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase, point, px,
};
use crate::platform::WindowState;

fn gone() -> AgentError {
    AgentError::Internal("the window is gone".into())
}

/// A pointer action at a point in the window, in logical pixels.
pub(crate) fn pointer(
    window: &WindowState,
    name: &str,
    (x, y): (f32, f32),
    args: Option<&Value>,
    cx: &mut App,
) -> Result<(), AgentError> {
    let position = point(px(x), px(y));
    let modifiers = Modifiers::default();
    let number = |key: &str| {
        args.and_then(|args| args.get(key))
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as f32
    };
    let mut events = vec![PlatformInput::MouseMove(MouseMoveEvent {
        position,
        pressed_button: None,
        modifiers,
    })];
    let mut click = |button: MouseButton, click_count: usize| {
        events.push(PlatformInput::MouseDown(MouseDownEvent {
            button,
            position,
            modifiers,
            click_count,
            first_mouse: false,
        }));
        events.push(PlatformInput::MouseUp(MouseUpEvent {
            button,
            position,
            modifiers,
            click_count,
        }));
    };
    match name {
        "hover" => {}
        "double_click" => {
            click(MouseButton::Left, 1);
            click(MouseButton::Left, 2);
        }
        "right_click" => click(MouseButton::Right, 1),
        "scroll" => events.push(PlatformInput::Scroll(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(number("dx")), px(number("dy")))),
            modifiers,
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        })),
        other => return Err(AgentError::UnknownAction(other.to_owned())),
    }
    window
        .handle
        .update(cx, |_, window, cx| {
            for event in events {
                window.dispatch_event(event, cx);
            }
        })
        .map_err(|_| gone())
}

/// Presses a space-separated sequence of keystrokes, such as `ctrl-s` or `g g`.
/// Returns whether GPUI handled the last one.
pub(crate) fn keys(window: &WindowState, keys: &str, cx: &mut App) -> Result<bool, AgentError> {
    let os = cx.platform_info().os;
    let keystrokes = keys
        .split_whitespace()
        .map(|key| {
            Keystroke::parse_with_os(key, os)
                .map_err(|error| AgentError::BadArgs(format!("invalid keystroke {key:?}: {error}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if keystrokes.is_empty() {
        return Err(AgentError::BadArgs("`keys` is empty".into()));
    }
    window
        .handle
        .update(cx, |_, window, cx| {
            let mut handled = false;
            for keystroke in keystrokes {
                handled = window.dispatch_keystroke(keystroke, cx);
            }
            handled
        })
        .map_err(|_| gone())
}

/// Types text into the focused element, one character at a time.
pub(crate) fn type_text(window: &WindowState, text: &str, cx: &mut App) -> Result<(), AgentError> {
    let keystrokes: Vec<Keystroke> = text
        .chars()
        .map(|ch| match ch {
            '\n' => Keystroke {
                modifiers: Modifiers::default(),
                key: "enter".into(),
                key_char: None,
            },
            '\t' => Keystroke {
                modifiers: Modifiers::default(),
                key: "tab".into(),
                key_char: None,
            },
            ch => Keystroke {
                modifiers: Modifiers::default(),
                key: ch.to_string(),
                key_char: Some(ch.to_string()),
            },
        })
        .collect();
    window
        .handle
        .update(cx, |_, window, cx| {
            for keystroke in keystrokes {
                window.dispatch_keystroke(keystroke, cx);
            }
        })
        .map_err(|_| gone())
}

/// Dispatches a GPUI action by its registered name, as a key binding would.
pub(crate) fn dispatch_action(
    window: &WindowState,
    name: &str,
    data: Option<Value>,
    cx: &mut App,
) -> Result<(), AgentError> {
    let action = cx
        .build_action(name, data)
        .map_err(|error| AgentError::BadArgs(format!("cannot build action {name:?}: {error}")))?;
    window
        .handle
        .update(cx, |_, window, cx| window.dispatch_action(action, cx))
        .map_err(|_| gone())
}

/// Replaces all the text of the focused text input.
///
/// Call this outside any window update: the input handler updates the window itself.
pub(crate) fn replace_text(window: &WindowState, text: &str) -> Result<(), String> {
    let mut handler = window
        .take_input_handler()
        .ok_or("no text input took focus")?;
    // Ask for far more than any input holds. Handlers clamp the range and
    // report what they returned; the length of that text is the range to replace.
    let mut adjusted = None;
    let existing = handler
        .text_for_range(0..i32::MAX as usize, &mut adjusted)
        .ok_or("the focused input did not report its text")?;
    let length = existing.encode_utf16().count();
    handler.replace_text_in_range(Some(0..length), text);
    Ok(())
}
