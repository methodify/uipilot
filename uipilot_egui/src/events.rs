//! Optional domain-event stream (design doc §17 M5): lets the app surface
//! moments the agent should observe — toasts, navigation, completed jobs —
//! without polling app state.
//!
//! Events land in a bounded ring buffer and appear in the default snapshot as
//! `role: "event"` nodes (newest last), each carrying `{seq, name, data}`.
//! Agents observe them with `Query { role: "event" }` or
//! `WaitFor { predicate: { exists: { label: "<name>" } } }`, and can use
//! `seq` to ignore events they've already seen.

use serde_json::Value;
use uipilot_core::events::EventBuffer;

use crate::snapshot::Node;

fn shared(ctx: &egui::Context) -> EventBuffer {
    let key = egui::Id::unique("uipilot_egui::events");
    ctx.data_mut(|d| d.get_temp_mut_or_default::<EventBuffer>(key).clone())
}

/// Emit a domain event the agent can observe. Callable from anywhere with a
/// context (UI code, `dispatch`, background tasks holding a cloned context —
/// it requests a repaint so observers wake).
pub fn emit(ctx: &egui::Context, name: impl Into<String>, data: impl Into<Value>) {
    shared(ctx).push(name, data);
    ctx.request_repaint();
}

/// Recent events as snapshot nodes (used by the default `AgentApp::snapshot`).
pub fn event_nodes(ctx: &egui::Context) -> Vec<Node> {
    shared(ctx).nodes()
}
