//! The actuation types every toolkit integration hands to its app trait.

use serde_json::Value;

use crate::protocol::Selector;

/// An actuation delivered to [`AgentApp::dispatch`].
#[derive(Debug, Clone)]
pub enum Action {
    /// `Command::Invoke` / `Command::Custom`.
    Invoke {
        target: Option<Selector>,
        name: String,
        args: Option<Value>,
    },
    /// `Command::SetValue`.
    SetValue { target: Selector, value: Value },
}

impl Action {
    /// The action verb: the invoke name, or `"set_value"`.
    pub fn name(&self) -> &str {
        match self {
            Action::Invoke { name, .. } => name.as_str(),
            Action::SetValue { .. } => "set_value",
        }
    }

    pub fn target(&self) -> Option<&Selector> {
        match self {
            Action::Invoke { target, .. } => target.as_ref(),
            Action::SetValue { target, .. } => Some(target),
        }
    }

    pub fn args(&self) -> Option<&Value> {
        match self {
            Action::Invoke { args, .. } => args.as_ref(),
            Action::SetValue { value, .. } => Some(value),
        }
    }
}

/// Outcome of [`AgentApp::dispatch`].
#[derive(Debug, Clone)]
pub enum ActionResult {
    /// The app handled the action; optional return payload.
    Handled(Option<Value>),
    /// The app doesn't recognize this action/target — the wrapper falls back to
    /// the toolkit's own actuation (registered widgets, then the accessibility
    /// tree), then errors with `UnknownAction`/`TargetNotFound`.
    Unhandled,
    /// The app recognized but refused the action.
    Rejected(String),
    /// The action name matched but its arguments didn't.
    BadArgs(String),
}

impl ActionResult {
    /// Convenience: `Handled(None)`.
    pub fn ok() -> Self {
        ActionResult::Handled(None)
    }

    /// Convenience: `Handled(Some(value))` from anything serializable.
    pub fn with<T: serde::Serialize>(value: &T) -> Self {
        ActionResult::Handled(serde_json::to_value(value).ok())
    }
}
