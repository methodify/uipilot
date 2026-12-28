//! Drive a GPUI app from a test, with no display and no transport.
//!
//! [`run`] starts a headless application, attaches the agent, and gives the
//! test body a [`Driver`] that sends commands straight into the queue:
//!
//! ```ignore
//! uipilot_gpui::test::run(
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
//! platform: open windows with `show: false` to keep them off screen.
//!
//! macOS adds two constraints: GPUI must start on the main thread, and quitting
//! the app ends the process. Rust's default test harness breaks on both, so put
//! these tests in a target with `harness = false` and list them with
//! [`test_main!`](crate::test_main), which runs each one in its own process.

use std::panic::AssertUnwindSafe;
use std::process::{ExitCode, Stdio};
use std::time::Instant;

use futures::FutureExt as _;
use serde_json::Value;
use uipilot_core::{
    AgentError, Command, CommandHub, Config, Node, Predicate, Response, ResponseBody, Selector,
    Snapshot,
};

use crate::app::AgentApp;
use crate::control::Control;
use crate::g::{App, AsyncApp};

/// On macOS, GPUI quits through `[NSApp terminate:]`, which exits the process.
/// `Application::run` never returns there.
const QUIT_ENDS_PROCESS: bool = cfg!(target_os = "macos");

/// The exit status of a failed test, the same as Rust's test harness uses.
const FAILED: i32 = 101;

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
///
/// On macOS this function doesn't return: quitting a GPUI app ends the process,
/// with status 0 if `body` finished and 101 if it didn't. Make `run` the last
/// call in a test, and run each test in its own process with
/// [`test_main!`](crate::test_main).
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
        if QUIT_ENDS_PROCESS {
            // The checks after `run` never execute, so an early quit must fail here.
            let done = done.clone();
            cx.on_app_quit(move |_| {
                if !done.get() {
                    eprintln!("the app quit before the test body finished");
                    std::process::exit(FAILED);
                }
                async {}
            })
            .detach();
        }
        let app = setup(cx);
        app_control.attach_app(app, cx);
        cx.spawn(async move |cx| {
            let outcome = AssertUnwindSafe(body(driver, cx)).catch_unwind().await;
            if let Err(payload) = outcome {
                if QUIT_ENDS_PROCESS {
                    // The panic hook has already printed the message.
                    std::process::exit(FAILED);
                }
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

/// Names the test a child process runs. [`main`] sets it.
const CHILD_ENV: &str = "UIPILOT_GPUI_TEST";

/// Defines `main` for a test target with `harness = false`.
///
/// List the test functions. Attributes such as `#[cfg(unix)]` work on each one.
/// The compiler warns about a function you leave out, because nothing uses it.
///
/// ```ignore
/// uipilot_gpui::test_main! {
///     increment_updates_the_count,
///     #[cfg(unix)]
///     a_socket_client_drives_the_app,
/// }
/// ```
#[macro_export]
macro_rules! test_main {
    ($($(#[$attr:meta])* $test:ident),* $(,)?) => {
        fn main() -> ::std::process::ExitCode {
            $crate::test::main(&[$($(#[$attr])* (stringify!($test), $test as fn())),*])
        }
    };
}

/// Runs each test on the main thread of its own process, one at a time, and
/// reports the results the way Rust's test harness does.
///
/// Call it from `main` in a test target with `harness = false`, or let
/// [`test_main!`](crate::test_main) write that `main`. It accepts name filters,
/// `--exact`, `--skip`, `--list`, and `--nocapture`, and ignores other flags.
pub fn main(tests: &[(&str, fn())]) -> ExitCode {
    if let Ok(name) = std::env::var(CHILD_ENV) {
        let Some((_, test)) = tests.iter().find(|(test, _)| *test == name) else {
            eprintln!("no test named {name}");
            return ExitCode::FAILURE;
        };
        test();
        return ExitCode::SUCCESS;
    }

    let options = Options::parse(std::env::args().skip(1));
    let selected: Vec<&str> = tests
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| options.selects(name))
        .collect();
    if options.list {
        for name in selected {
            println!("{name}: test");
        }
        return ExitCode::SUCCESS;
    }

    let exe = std::env::current_exe().expect("the test executable has a path");
    let started = Instant::now();
    let mut failures = Vec::new();
    println!("\nrunning {} tests", selected.len());
    for name in &selected {
        let mut child = std::process::Command::new(&exe);
        child.env(CHILD_ENV, name);
        if options.nocapture {
            child.stdout(Stdio::inherit()).stderr(Stdio::inherit());
        }
        let output = child.output().expect("the test process starts");
        if output.status.success() {
            println!("test {name} ... ok");
        } else {
            println!("test {name} ... FAILED");
            failures.push((name, output));
        }
    }

    if !failures.is_empty() {
        println!("\nfailures:");
        for (name, output) in &failures {
            println!("\n---- {name} ({}) ----", output.status);
            print!("{}", String::from_utf8_lossy(&output.stdout));
            print!("{}", String::from_utf8_lossy(&output.stderr));
        }
        println!("\nfailures:");
        for (name, _) in &failures {
            println!("    {name}");
        }
    }
    println!(
        "\ntest result: {}. {} passed; {} failed; 0 ignored; 0 measured; {} filtered out; \
         finished in {:.2}s\n",
        if failures.is_empty() { "ok" } else { "FAILED" },
        selected.len() - failures.len(),
        failures.len(),
        tests.len() - selected.len(),
        started.elapsed().as_secs_f64()
    );
    if failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(FAILED as u8)
    }
}

/// The part of the test harness's command line that [`main`] honors.
#[derive(Default)]
struct Options {
    filters: Vec<String>,
    skip: Vec<String>,
    exact: bool,
    list: bool,
    nocapture: bool,
    /// `--ignored` asks for ignored tests only, and there are none.
    ignored_only: bool,
}

impl Options {
    fn parse(args: impl IntoIterator<Item = String>) -> Self {
        let mut options = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--exact" => options.exact = true,
                "--list" => options.list = true,
                "--nocapture" | "--no-capture" => options.nocapture = true,
                "--ignored" => options.ignored_only = true,
                "--skip" => options.skip.extend(args.next()),
                // Flags whose value is a separate argument, which is not a filter.
                "--test-threads" | "--format" | "--color" | "--logfile" | "--shuffle-seed"
                | "-Z" => {
                    args.next();
                }
                flag if flag.starts_with("--skip=") => {
                    options.skip.push(flag["--skip=".len()..].to_owned());
                }
                flag if flag.starts_with('-') => {}
                _ => options.filters.push(arg),
            }
        }
        options
    }

    fn selects(&self, name: &str) -> bool {
        let matches = |pattern: &String| {
            if self.exact {
                name == pattern
            } else {
                name.contains(pattern.as_str())
            }
        };
        !self.ignored_only
            && (self.filters.is_empty() || self.filters.iter().any(matches))
            && !self.skip.iter().any(matches)
    }
}

#[cfg(test)]
mod tests {
    use super::Options;

    fn selected(args: &[&str]) -> Vec<&'static str> {
        let options = Options::parse(args.iter().map(|arg| arg.to_string()));
        ["click", "double_click", "type"]
            .into_iter()
            .filter(|name| options.selects(name))
            .collect()
    }

    #[test]
    fn the_command_line_selects_tests() {
        assert_eq!(selected(&[]).len(), 3);
        assert_eq!(selected(&["click"]), ["click", "double_click"]);
        assert_eq!(selected(&["click", "type"]).len(), 3);
        assert_eq!(selected(&["click", "--exact"]), ["click"]);
        assert_eq!(selected(&["--skip", "click"]), ["type"]);
        assert_eq!(selected(&["--skip=click"]), ["type"]);
        assert!(selected(&["--ignored"]).is_empty());
    }

    #[test]
    fn unknown_flags_and_their_values_are_not_filters() {
        assert_eq!(selected(&["--test-threads", "1", "--show-output"]).len(), 3);
        assert_eq!(selected(&["--test-threads=1", "-q", "type"]), ["type"]);
    }
}
