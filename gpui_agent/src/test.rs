//! Drive a GPUI app from a test, with no display and no transport.
//!
//! [`run`] starts a headless application, attaches the agent, and gives the
//! test body a [`Driver`] that sends commands straight into the queue:
//!
//! ```ignore
//! gpui_agent::test::run(
//!     Config::default(),
//!     |cx| {
//!         cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Counter::default()))
//!             .detach();
//!     },
//!     async |agent, _cx| {
//!         agent.click(Selector::Id("increment".into())).await.unwrap();
//!         let nodes = agent.query(Selector::Id("count".into())).await;
//!         assert_eq!(nodes[0].label.as_deref(), Some("Count: 1"));
//!     },
//! );
//! ```
//!
//! On Linux the app is headless and needs no display. GPUI's headless platform
//! can't open windows on Windows or macOS, so there the test runs on the real
//! platform: open windows with `show: false` to keep them off screen. On
//! macOS, GPUI also needs the main thread, so put such tests in a test target
//! with `harness = false`.

use std::panic::AssertUnwindSafe;

use agent_core::{
    AgentError, Command, CommandHub, Config, Node, Predicate, Response, ResponseBody, Selector,
    Snapshot,
};
use futures::FutureExt as _;
use serde_json::Value;

use crate::app::AgentApp;
use crate::control::Control;
use crate::g::{App, AsyncApp};

/// Sends commands to the app under test. Every method is one command.
#[derive(Clone)]
pub struct Driver {
    hub: CommandHub,
}

impl Driver {
    /// Sends any command and waits for its response.
    pub async fn request(&self, command: Command) -> Response {
        match self.hub.submit(command).recv_async().await {
            Ok(response) => response,
            Err(_) => Err(AgentError::Internal("the agent dropped the command".into())),
        }
    }

    /// The full snapshot.
    pub async fn snapshot(&self) -> Snapshot {
        match self.request(Command::Snapshot).await {
            Ok(ResponseBody::Snapshot(snapshot)) => snapshot,
            other => panic!("snapshot failed: {other:?}"),
        }
    }

    /// Every node a selector matches.
    pub async fn query(&self, target: Selector) -> Vec<Node> {
        match self.request(Command::Query { target }).await {
            Ok(ResponseBody::Nodes(nodes)) => nodes,
            other => panic!("query failed: {other:?}"),
        }
    }

    /// Invokes an action, on an element or (with no target) on the app.
    pub async fn invoke(
        &self,
        target: Option<Selector>,
        action: &str,
        args: Option<Value>,
    ) -> Result<Option<Value>, AgentError> {
        let command = Command::Invoke {
            target,
            action: action.to_owned(),
            args,
            quiet: false,
        };
        match self.request(command).await? {
            ResponseBody::Invoked { result, .. } => Ok(result),
            other => Err(AgentError::Internal(format!("unexpected reply: {other:?}"))),
        }
    }

    /// Clicks an element.
    pub async fn click(&self, target: Selector) -> Result<(), AgentError> {
        self.invoke(Some(target), "click", None).await.map(|_| ())
    }

    /// Sets an element's value.
    pub async fn set_value(
        &self,
        target: Selector,
        value: impl Into<Value>,
    ) -> Result<(), AgentError> {
        let command = Command::SetValue {
            target,
            value: value.into(),
            quiet: false,
        };
        self.request(command).await.map(|_| ())
    }

    /// Waits until a predicate holds.
    pub async fn wait_for(&self, predicate: Predicate, timeout_ms: u64) -> Result<(), AgentError> {
        let command = Command::WaitFor {
            predicate,
            timeout_ms,
            quiet: true,
        };
        self.request(command).await.map(|_| ())
    }
}

/// GPUI's headless platform can open windows on Linux only. Elsewhere the test
/// runs on the real platform, so open windows with `show: false`.
fn test_application(control: &Control) -> crate::g::Application {
    if cfg!(any(target_os = "linux", target_os = "freebsd")) {
        control.headless_application()
    } else {
        control.application()
    }
}

/// Replaces the [`AgentApp`] attached to the running test app.
///
/// Use this when the app needs something that exists only after a window
/// opens, such as its root view's entity.
pub fn attach_app(app: impl AgentApp, cx: &mut App) {
    crate::runtime::replace_app(Box::new(app), cx);
}

/// Runs a GPUI app with the agent attached and drives it from `body`. The app
/// is headless on Linux; see the module docs for other platforms.
///
/// `setup` runs first, inside `Application::run`: open your windows there and
/// return the [`AgentApp`] to attach (return `()` for none). `body` starts
/// after `setup` and can open more windows. The app quits when `body` returns, and a panic in
/// `body` fails the test.
pub fn run<A: AgentApp>(
    cfg: Config,
    setup: impl FnOnce(&mut App) -> A + 'static,
    body: impl AsyncFnOnce(Driver, &mut AsyncApp) + 'static,
) {
    let control = Control::spawn(cfg);
    assert!(control.enabled(), "the test config must be enabled");
    let driver = Driver { hub: control.hub() };
    let panic = std::rc::Rc::new(std::cell::RefCell::new(None));
    let finished = std::rc::Rc::new(std::cell::Cell::new(false));
    let (panic_slot, done) = (panic.clone(), finished.clone());

    let app_control = control.clone();
    test_application(&control).run(move |cx: &mut App| {
        let app = setup(cx);
        app_control.attach_app(app, cx);
        cx.spawn(async move |cx| {
            let outcome = AssertUnwindSafe(body(driver, cx)).catch_unwind().await;
            if let Err(payload) = outcome {
                *panic_slot.borrow_mut() = Some(payload);
            }
            done.set(true);
            cx.update(|cx| cx.quit());
        })
        .detach();
    });

    if let Some(payload) = panic.borrow_mut().take() {
        std::panic::resume_unwind(payload);
    }
    assert!(finished.get(), "the app quit before the test body finished");
}
