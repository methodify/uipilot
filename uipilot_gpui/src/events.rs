//! Domain events: moments the agent should notice, such as a toast, a
//! navigation, or a finished job.
//!
//! Events appear in the default snapshot as `role: "event"` nodes, newest
//! last, each carrying `{seq, name, data}`. An agent waits for one with
//! `wait_for { exists: { label: "<name>" } }`.

use serde_json::Value;

use crate::g::App;
use crate::runtime::AgentGlobal;

/// Records an event the agent can observe. Does nothing when no agent is attached.
pub fn emit(cx: &App, name: impl Into<String>, data: impl Into<Value>) {
    if let Some(agent) = cx.try_global::<AgentGlobal>() {
        agent.0.events.push(name, data);
        // Wake any `wait_for` that is polling.
        agent.0.hub.request_repaint();
    }
}
