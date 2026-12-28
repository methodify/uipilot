//! [`Control`]: owns the command queue, serves the transport, and hooks the app.

use std::rc::Rc;

use uipilot_core::{CommandHub, Config};

use crate::app::AgentApp;
use crate::g::{App, Application, Platform};
use crate::platform::{AgentPlatform, Windows};
use crate::runtime::Runtime;

/// Create one at startup, before the GPUI application, then:
///
/// 1. Build the application with [`Control::application`], so the agent can
///    see its windows.
/// 2. Call [`Control::attach`] or [`Control::attach_app`] inside `run`.
///
/// When [`Config::enabled`] is false, every method is a pass-through: the
/// application is the plain GPUI one and nothing is attached.
#[derive(Clone)]
pub struct Control {
    hub: CommandHub,
    windows: Rc<Windows>,
}

impl Control {
    /// Creates the queue and starts the configured transport, if the config
    /// is enabled. Commands that arrive before the app attaches wait in the queue.
    pub fn spawn(cfg: Config) -> Self {
        let hub = CommandHub::new(cfg);
        hub.start_transport();
        Self {
            hub,
            windows: Rc::default(),
        }
    }

    /// Whether the control channel is on.
    pub fn enabled(&self) -> bool {
        self.hub.config().enabled
    }

    /// The enqueue-and-await handle, for in-process control and custom transports.
    pub fn hub(&self) -> CommandHub {
        self.hub.clone()
    }

    /// Wraps a platform so the agent can observe and drive its windows.
    /// Returns `platform` unchanged when the control channel is off.
    ///
    /// Use this when you build the application yourself with
    /// [`Application::with_platform`]; otherwise call [`Control::application`].
    pub fn platform(&self, platform: Rc<dyn Platform>) -> Rc<dyn Platform> {
        if self.enabled() {
            AgentPlatform::new(platform, self.windows.clone())
        } else {
            platform
        }
    }

    /// The GPUI application for the current OS, wrapped for the agent.
    /// Replaces `gpui_platform::application()`.
    pub fn application(&self) -> Application {
        Application::with_platform(self.platform(crate::gp::current_platform(false)))
    }

    /// Like [`Control::application`], with no visible windows. The agent
    /// drives frames itself, so this works without a display.
    pub fn headless_application(&self) -> Application {
        Application::with_platform(self.platform(crate::gp::current_platform(true)))
    }

    /// Starts answering commands. Call this inside `Application::run`.
    ///
    /// With no [`AgentApp`], the agent works from the accessibility tree
    /// alone: it sees every element that has a role and can act on it.
    pub fn attach(&self, cx: &mut App) {
        self.attach_app((), cx);
    }

    /// Like [`Control::attach`], with an [`AgentApp`] that adds the app's own
    /// state and verbs. An `Entity<V>` works here when `V` implements
    /// [`crate::AgentView`].
    pub fn attach_app(&self, app: impl AgentApp, cx: &mut App) {
        if !self.enabled() {
            return;
        }
        Runtime::start(self.hub.clone(), self.windows.clone(), Box::new(app), cx);
    }
}
