//! The per-app integration surface: [`AgentApp`].

use uipilot_core::{Action, ActionResult, Node, Snapshot};

use crate::g::{App, Context, Entity};
use crate::runtime::Runtime;

/// What [`AgentApp::snapshot`] gets: the app context plus the agent's own
/// sources of nodes, so a hand-written snapshot can add to them.
pub struct SnapshotCx<'a> {
    pub(crate) app: &'a mut App,
    pub(crate) runtime: &'a Runtime,
}

impl SnapshotCx<'_> {
    /// The GPUI app context, for reading entities and globals.
    pub fn app(&mut self) -> &mut App {
        self.app
    }

    /// One `window` node per open window, holding the accessibility tree GPUI
    /// built for its last frame.
    pub fn window_nodes(&mut self) -> Vec<Node> {
        self.runtime.window_nodes(self.app)
    }

    /// Recent events emitted with [`crate::emit`].
    pub fn event_nodes(&self) -> Vec<Node> {
        self.runtime.events.nodes()
    }

    /// The windows followed by the events: what the default
    /// [`AgentApp::snapshot`] returns.
    pub fn default_snapshot(&mut self) -> Snapshot {
        let windows = self.window_nodes();
        Snapshot::new().nodes(windows).nodes(self.event_nodes())
    }
}

/// The trait an app implements to add its own state and verbs.
///
/// Both methods have defaults. With no implementation at all
/// ([`crate::Control::attach`]), the agent still sees every element that has
/// an accessibility role and can click, focus, and set values on them.
pub trait AgentApp: 'static {
    /// Describes the current state. The default returns the accessibility
    /// trees and recent events.
    fn snapshot(&mut self, cx: &mut SnapshotCx<'_>) -> Snapshot {
        cx.default_snapshot()
    }

    /// Handles a named action. Return [`ActionResult::Unhandled`] (the
    /// default) to let the agent act on the target element itself.
    fn dispatch(&mut self, action: &Action, cx: &mut App) -> ActionResult {
        let _ = (action, cx);
        ActionResult::Unhandled
    }
}

/// The app with no state or verbs of its own.
impl AgentApp for () {}

/// [`AgentApp`] for a view or model that lives in an [`Entity`].
///
/// Implement this on your root view, then pass its entity to
/// [`crate::Control::attach_app`].
pub trait AgentView: Sized + 'static {
    /// See [`AgentApp::snapshot`].
    fn agent_snapshot(&mut self, cx: &mut SnapshotCx<'_>) -> Snapshot {
        cx.default_snapshot()
    }

    /// See [`AgentApp::dispatch`].
    fn agent_dispatch(&mut self, action: &Action, cx: &mut Context<Self>) -> ActionResult {
        let _ = (action, cx);
        ActionResult::Unhandled
    }
}

impl<V: AgentView> AgentApp for Entity<V> {
    fn snapshot(&mut self, cx: &mut SnapshotCx<'_>) -> Snapshot {
        let runtime = cx.runtime;
        self.update(cx.app, |view, cx| {
            view.agent_snapshot(&mut SnapshotCx { app: cx, runtime })
        })
    }

    fn dispatch(&mut self, action: &Action, cx: &mut App) -> ActionResult {
        self.update(cx, |view, cx| view.agent_dispatch(action, cx))
    }
}
