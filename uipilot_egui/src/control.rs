//! `Control`: owns the queue and (optionally) serves a transport.

use crate::agent::Agent;
use crate::app::AgentApp;
use crate::config::Config;
use crate::hub::CommandHub;

/// Handle created at startup (before the UI exists) that owns the command
/// queue and any transport threads. Clone freely; hand one clone to
/// [`wrap`] and keep others for in-process control.
#[derive(Clone)]
pub struct Control {
    hub: CommandHub,
}

impl Control {
    /// Create the queue and start the configured transport (if any and if
    /// `cfg.enabled`). Call before `eframe::run_native`; transports queue
    /// commands even before the UI starts (they're answered once frames run).
    pub fn spawn(cfg: Config) -> Self {
        let hub = CommandHub::new(cfg);
        hub.start_transport();
        Self { hub }
    }

    /// Bind the egui context used to wake the UI thread on enqueue.
    /// Usually called from the eframe creation closure; `Agent<A>` also
    /// self-binds on its first frame as a fallback.
    pub fn bind_context(&self, ctx: egui::Context) {
        self.hub.set_waker(move || ctx.request_repaint());
    }

    /// The enqueue-and-await handle (for in-process control and custom transports).
    pub fn hub(&self) -> CommandHub {
        self.hub.clone()
    }
}

/// Wrap an app for agent control: `Agent<A>` implements `eframe::App` (when
/// `A` does) and drives the command lifecycle around the app's own `update`.
pub fn wrap<A: AgentApp>(app: A, control: Control) -> Agent<A> {
    Agent::new(app, control.hub())
}
