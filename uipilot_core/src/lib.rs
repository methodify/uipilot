//! `uipilot_core`: the toolkit-neutral half of `uipilot_egui` and `uipilot_gpui`.
//!
//! It holds everything that doesn't depend on a UI toolkit: the wire protocol, snapshots and
//! predicates, the command queue that bridges transport threads to the UI thread, the
//! transports, and the blocking client. The toolkit crates re-export these types, so an app
//! normally depends on `uipilot_egui` or `uipilot_gpui` and not on this crate.
//!
//! A toolkit integration does three things with a [`CommandHub`]:
//!
//! 1. Give it a waker with [`CommandHub::set_waker`], so a queued command wakes the UI thread.
//! 2. Drain it on the UI thread with [`CommandHub::try_recv`].
//! 3. Answer each [`Envelope`] by sending a [`Response`] on its reply channel.

mod action;
pub mod audit;
mod config;
pub mod events;
mod hub;
mod predicate;
mod protocol;
mod snapshot;

#[cfg(any(
    all(feature = "uds", unix),
    feature = "ws",
    feature = "stdio",
    feature = "pipe"
))]
mod transport;

#[cfg(any(all(feature = "uds", unix), feature = "pipe"))]
pub mod client;

pub use action::{Action, ActionResult};
pub use config::{Auth, Config, SettleUntil, Transport};
pub use hub::{CommandHub, Envelope};
pub use predicate::eval as eval_predicate;
pub use protocol::{
    AgentError, Command, Predicate, Response, ResponseBody, Selector, WireRequest, WireResponse,
};
pub use snapshot::{find as find_nodes, roles, Node, Snapshot, ToSnapshot};

pub use serde_json;
pub use serde_json::Value;
