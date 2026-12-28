//! `uipilot_egui` — a reusable agent control channel for egui/eframe apps.
//!
//! Lets an external agent (MCP, socket, or in-process tests) drive and
//! introspect an egui app through **semantic commands and structured
//! snapshots**, not screenshots or pixel coordinates.
//!
//! Integration is one trait + one wrap call:
//!
//! ```no_run
//! use uipilot_egui::{AgentApp, Action, ActionResult, Snapshot, SnapshotCtx};
//!
//! #[derive(Default)]
//! struct MyApp { count: u32 }
//!
//! impl AgentApp for MyApp {
//!     fn snapshot(&self, cx: &SnapshotCtx<'_>) -> Snapshot {
//!         Snapshot::new()
//!             .node(uipilot_egui::Node::value("count", self.count))
//!             .nodes(cx.registry_nodes())
//!     }
//!     fn dispatch(&mut self, action: &Action, _ctx: &egui::Context) -> ActionResult {
//!         match action.name() {
//!             "increment" => { self.count += 1; ActionResult::ok() }
//!             _ => ActionResult::Unhandled,
//!         }
//!     }
//! }
//!
//! impl eframe::App for MyApp {
//!     fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
//!         if uipilot_egui::widgets::button(ui, "increment", "+1").clicked() {
//!             self.count += 1;
//!         }
//!     }
//! }
//!
//! # #[cfg(not(unix))]
//! # fn main() {}
//! # #[cfg(unix)]
//! fn main() -> eframe::Result {
//!     let control = uipilot_egui::Control::spawn(uipilot_egui::Config {
//!         transport: uipilot_egui::Transport::UnixSocket("/tmp/myapp.agent.sock".into()),
//!         auth: uipilot_egui::Auth::from_env("MYAPP_AGENT_TOKEN"),
//!         enabled: std::env::var("MYAPP_AGENT").is_ok(),
//!         ..Default::default()
//!     });
//!     eframe::run_native("MyApp", Default::default(), Box::new(move |cc| {
//!         control.bind_context(cc.egui_ctx.clone());
//!         Ok(Box::new(uipilot_egui::wrap(MyApp::default(), control)))
//!     }))
//! }
//! ```
//!
//! See `docs/design-egui.md` in the repository for the full design.

mod agent;
mod app;
mod control;
pub mod events;
pub mod registry;
pub mod widgets;

// The toolkit-neutral core lives in `uipilot_core`; these aliases keep the
// crate's internal paths (and its public API) unchanged.
pub(crate) use uipilot_core::audit;
#[cfg(any(all(feature = "uds", unix), feature = "pipe"))]
pub use uipilot_core::client;
pub(crate) mod config {
    pub use uipilot_core::{Auth, Config, SettleUntil, Transport};
}
pub(crate) mod hub {
    pub use uipilot_core::{CommandHub, Envelope};
}
pub(crate) mod predicate {
    pub use uipilot_core::eval_predicate as eval;
}
pub(crate) mod protocol {
    pub use uipilot_core::{
        AgentError, Command, Predicate, Response, ResponseBody, Selector, WireRequest, WireResponse,
    };
}
pub(crate) mod snapshot {
    pub use uipilot_core::{roles, Node, Snapshot, ToSnapshot};
}

#[cfg(feature = "accesskit-introspection")]
pub mod introspection;

#[cfg(feature = "screenshot")]
mod screenshot;

#[cfg(feature = "test-harness")]
mod test_harness;

pub use agent::Agent;
pub use app::{Action, ActionResult, AgentApp, SnapshotCtx};
pub use config::{Auth, Config, SettleUntil, Transport};
pub use control::{wrap, Control};
pub use hub::CommandHub;
pub use predicate::eval as eval_predicate;
pub use protocol::{
    AgentError, Command, Predicate, Response, ResponseBody, Selector, WireRequest, WireResponse,
};
pub use snapshot::{roles, Node, Snapshot, ToSnapshot};

#[cfg(feature = "accesskit-introspection")]
pub use introspection::SnapshotExt;

#[cfg(feature = "test-harness")]
pub use test_harness::TestHarness;

// Re-export for macro use and version alignment.
pub use serde_json;
pub use serde_json::Value;
