//! `gpui_agent`: an agent control channel for GPUI apps.
//!
//! It lets an external agent (over MCP, a local socket, or in-process tests)
//! drive and inspect a GPUI app through semantic commands and structured
//! snapshots. It speaks the same wire protocol as `egui_agent`, so the same
//! `egui-agent-mcp` server and `egui-agent-cli` tool work against it.
//!
//! ```ignore
//! fn main() {
//!     let control = gpui_agent::Control::spawn(gpui_agent::Config {
//!         enabled: std::env::var_os("MYAPP_AGENT").is_some(),
//!         transport: gpui_agent::Transport::Pipe("myapp.agent".into()),
//!         ..Default::default()
//!     });
//!     // In place of `gpui_platform::application()`:
//!     control.application().run(move |cx| {
//!         control.attach(cx);
//!         cx.open_window(Default::default(), |_, cx| cx.new(MyView::new)).detach();
//!     });
//! }
//! ```
//!
//! The agent sees every element that has an accessibility role. Give the
//! elements you want to address a stable id with `.accessibility_id("save")`;
//! that id is what `Selector::Id` matches.
//!
//! See `docs/gpui_agent_design.md` in the repository for the design.

#[cfg(not(any(feature = "gpui-pre", feature = "gpui-fast")))]
compile_error!("gpui_agent needs a GPUI engine: enable the `gpui-pre` or `gpui-fast` feature");

// With both engines on, `gpui-fast` is used; these keep the other one from reading as unused.
#[cfg(all(feature = "gpui-pre", feature = "gpui-fast"))]
use ::gpui_platform as _;

/// The GPUI this crate was built against: `gpui`, or `gpui-fast` when that
/// feature is on. Use it to name GPUI types without depending on either crate.
pub mod gpui {
    #[cfg(not(feature = "gpui-fast"))]
    pub use ::gpui::*;
    #[cfg(feature = "gpui-fast")]
    pub use ::gpui_fast::*;
}
pub(crate) use self::gpui as g;
pub(crate) mod gp {
    #[cfg(feature = "gpui-fast")]
    pub use ::gpui_fast_platform::*;
    #[cfg(not(feature = "gpui-fast"))]
    pub use ::gpui_platform::*;
}

mod app;
mod control;
mod events;
mod input;
pub mod platform;
mod runtime;
mod screenshot;
pub mod test;
mod tree;

#[cfg(any(all(feature = "uds", unix), feature = "pipe"))]
pub use agent_core::client;
pub use agent_core::{
    Action, ActionResult, AgentError, Auth, Command, CommandHub, Config, Node, Predicate, Response,
    ResponseBody, Selector, SettleUntil, Snapshot, ToSnapshot, Transport, Value, WireRequest,
    WireResponse, eval_predicate, roles, serde_json,
};
pub use app::{AgentApp, AgentView, SnapshotCx};
pub use control::Control;
pub use events::emit;
