//! The command queue bridging transport threads and the UI thread.
//!
//! Transports enqueue `(Command, reply sender)` and wake the UI through the hub's waker;
//! the toolkit integration drains the queue on the UI thread.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::config::{Config, Transport};
use crate::protocol::{AgentError, Command, Response};

/// One queued command plus its reply channel (a bounded-1 flume channel acts
/// as the oneshot; flume serves both sync and async consumers).
pub struct Envelope {
    pub cmd: Command,
    pub reply: flume::Sender<Response>,
}

type Waker = Arc<dyn Fn() + Send + Sync>;

/// Shared state between `Control`, transports, and the UI-side `Agent<A>`.
pub(crate) struct HubShared {
    pub cfg: Config,
    pub tx: flume::Sender<Envelope>,
    pub rx: flume::Receiver<Envelope>,
    /// Wakes the UI thread (for example by requesting a repaint). The toolkit
    /// integration sets it once the app starts.
    pub waker: Mutex<Option<Waker>>,
}

/// Enqueue-and-await handle used by transports, the MCP adapter, and tests.
///
/// Cloneable and `Send`; every enqueue wakes the UI thread.
#[derive(Clone)]
pub struct CommandHub {
    pub(crate) shared: Arc<HubShared>,
}

impl CommandHub {
    /// Enqueue a command and get a receiver for its eventual response.
    /// Wakes the UI thread via `request_repaint()`.
    pub fn submit(&self, cmd: Command) -> flume::Receiver<Response> {
        let (tx, rx) = flume::bounded(1);
        if !self.shared.cfg.enabled {
            let _ = tx.send(Err(AgentError::NotSupported(
                "agent control disabled".into(),
            )));
            return rx;
        }
        let _ = self.shared.tx.send(Envelope { cmd, reply: tx });
        self.request_repaint();
        rx
    }

    /// Enqueue and block for the response (transport threads).
    ///
    /// Most commands are bounded by `Config::request_timeout` (a liveness
    /// guard against a dead UI thread). `WaitFor` is special-cased twice:
    /// its transport deadline is `timeout_ms + request_timeout` so long waits
    /// aren't killed by the liveness guard, and while waiting this thread
    /// re-pumps `request_repaint()` every poll interval — an idle (or hidden)
    /// app produces no frames on its own, and without frames the predicate
    /// would never re-evaluate.
    pub fn request(&self, cmd: Command) -> Response {
        let liveness = self.shared.cfg.request_timeout;
        if let Command::WaitFor { timeout_ms, .. } = &cmd {
            let deadline =
                std::time::Instant::now() + Duration::from_millis(*timeout_ms) + liveness;
            let poll = self.shared.cfg.poll_interval;
            let rx = self.submit(cmd);
            loop {
                match rx.recv_timeout(poll) {
                    Ok(resp) => return resp,
                    Err(flume::RecvTimeoutError::Disconnected) => {
                        return Err(AgentError::Internal("UI thread dropped the command".into()));
                    }
                    Err(flume::RecvTimeoutError::Timeout) => {
                        if std::time::Instant::now() >= deadline {
                            return Err(AgentError::Timeout(format!(
                                "UI thread did not answer within the wait_for \
                                 deadline plus {liveness:?}"
                            )));
                        }
                        // Keep the UI thread polling the predicate.
                        self.request_repaint();
                    }
                }
            }
        }
        self.request_with_timeout(cmd, liveness)
    }

    pub fn request_with_timeout(&self, cmd: Command, timeout: Duration) -> Response {
        let rx = self.submit(cmd);
        match rx.recv_timeout(timeout) {
            Ok(resp) => resp,
            Err(_) => Err(AgentError::Timeout(format!(
                "UI thread did not answer within {timeout:?}"
            ))),
        }
    }

    /// Sets the waker only if none is set yet.
    pub fn set_waker_if_unset(&self, waker: impl Fn() + Send + Sync + 'static) {
        let mut guard = self.shared.waker.lock().unwrap();
        if guard.is_none() {
            *guard = Some(Arc::new(waker));
        }
    }

    /// Sets the function that wakes the UI thread, then calls it once in case
    /// commands were queued before the app started.
    pub fn set_waker(&self, waker: impl Fn() + Send + Sync + 'static) {
        *self.shared.waker.lock().unwrap() = Some(Arc::new(waker));
        self.request_repaint();
    }

    /// Wakes the UI thread so it drains the queue or re-checks a pending command.
    pub fn request_repaint(&self) {
        // Clone out of the lock: the waker may take its own locks.
        let waker = self.shared.waker.lock().unwrap().clone();
        if let Some(waker) = waker {
            waker();
        }
    }

    /// The next queued command, if any. Call this on the UI thread.
    pub fn try_recv(&self) -> Option<Envelope> {
        self.shared.rx.try_recv().ok()
    }

    /// Creates the queue. No transport runs until [`Self::start_transport`].
    pub fn new(cfg: Config) -> Self {
        let (tx, rx) = flume::unbounded();
        Self {
            shared: Arc::new(HubShared {
                cfg,
                tx,
                rx,
                waker: Mutex::new(None),
            }),
        }
    }

    /// Starts the configured transport, if any. Does nothing when the config is disabled.
    pub fn start_transport(&self) {
        if !self.shared.cfg.enabled {
            log::info!("agent: control channel disabled by config");
            return;
        }
        match &self.shared.cfg.transport {
            Transport::None => {}
            #[cfg(all(feature = "uds", unix))]
            Transport::UnixSocket(path) => {
                crate::transport::uds::serve(self.clone(), path.clone());
            }
            #[cfg(feature = "ws")]
            Transport::WebSocket { port } => {
                crate::transport::ws::serve(self.clone(), *port);
            }
            #[cfg(feature = "stdio")]
            Transport::Stdio => {
                crate::transport::stdio::serve(self.clone());
            }
            #[cfg(feature = "pipe")]
            Transport::Pipe(name) => {
                crate::transport::pipe::serve(self.clone(), name.clone());
            }
        }
    }

    pub fn config(&self) -> &Config {
        &self.shared.cfg
    }
}
