//! Runs queued commands on GPUI's foreground executor.
//!
//! Each command is one async task. It reads the accessibility trees the platform decorator
//! caches, acts through the app's [`AgentApp`] or through GPUI's own input paths, draws a
//! frame so the trees are current, and replies.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context as TaskContext, Poll};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use uipilot_core::events::EventBuffer;
use uipilot_core::{
    Action, ActionResult, AgentError, Command, CommandHub, Envelope, Node, Predicate, Response,
    ResponseBody, Selector, SettleUntil, Snapshot, roles,
};

use crate::app::{AgentApp, SnapshotCx};
use crate::g::accesskit::{self, ActionData, ActionRequest, NodeId, TreeId};
use crate::g::{App, AsyncApp, Global, WindowId};
use crate::platform::{WindowState, Windows};
use crate::{input, tree};

pub(crate) struct Runtime {
    pub hub: CommandHub,
    pub windows: Rc<Windows>,
    pub events: EventBuffer,
    app: RefCell<Box<dyn AgentApp>>,
    /// The window `target_window` selected, if any.
    target_window: Cell<Option<WindowId>>,
}

/// Makes the runtime reachable from app code, for [`crate::emit`].
pub(crate) struct AgentGlobal(pub Rc<Runtime>);

impl Global for AgentGlobal {}

/// Swaps the attached [`AgentApp`]. Does nothing when no agent is attached.
pub(crate) fn replace_app(app: Box<dyn AgentApp>, cx: &mut App) {
    if let Some(agent) = cx.try_global::<AgentGlobal>() {
        *agent.0.app.borrow_mut() = app;
    }
}

/// A selector's target: the window it is in and its snapshot node.
type Target = (Rc<WindowState>, Node);

impl Runtime {
    pub(crate) fn start(
        hub: CommandHub,
        windows: Rc<Windows>,
        app: Box<dyn AgentApp>,
        cx: &mut App,
    ) -> Rc<Self> {
        let runtime = Rc::new(Self {
            hub: hub.clone(),
            windows,
            events: EventBuffer::default(),
            app: RefCell::new(app),
            target_window: Cell::new(None),
        });
        cx.set_global(AgentGlobal(runtime.clone()));

        let (wake_tx, wake_rx) = flume::unbounded::<()>();
        hub.set_waker(move || {
            let _ = wake_tx.send(());
        });
        let pump = runtime.clone();
        cx.spawn(async move |cx| {
            while wake_rx.recv_async().await.is_ok() {
                while let Some(envelope) = pump.hub.try_recv() {
                    let runtime = pump.clone();
                    cx.spawn(async move |cx| runtime.handle(envelope, cx).await)
                        .detach();
                }
            }
        })
        .detach();
        runtime
    }

    // ---- reading ----

    /// One `window` node per open window, with its accessibility tree as children.
    pub(crate) fn window_nodes(&self, cx: &mut App) -> Vec<Node> {
        self.windows
            .all()
            .into_iter()
            .map(|(id, state)| self.window_node(id, &state, cx))
            .collect()
    }

    fn window_node(&self, id: WindowId, state: &WindowState, cx: &mut App) -> Node {
        let children = state
            .tree
            .borrow()
            .as_ref()
            .map(|update| tree::convert(update, state.scale_factor.get()))
            .unwrap_or_default();
        let mut node = Node::new(roles::WINDOW)
            .with_id(window_name(id))
            .with_children(children);
        let info = state.handle.update(cx, |_, window, _| {
            let size = window.viewport_size();
            (
                window.window_title(),
                window.is_window_active(),
                [0.0, 0.0, f32::from(size.width), f32::from(size.height)],
            )
        });
        if let Ok((title, active, rect)) = info {
            if !title.is_empty() {
                node.label = Some(title);
            }
            node.focused = active;
            node.rect = Some(rect);
        }
        node
    }

    pub(crate) fn snapshot(&self, cx: &mut App) -> Snapshot {
        self.app.borrow_mut().snapshot(&mut SnapshotCx {
            app: cx,
            runtime: self,
        })
    }

    /// Finds the one element a selector names.
    ///
    /// With several windows open, a match in the targeted window (or, with no
    /// target, the active window) wins over matches elsewhere.
    fn resolve(&self, selector: &Selector, cx: &mut App) -> Result<Target, AgentError> {
        let target = self.target_window.get();
        let mut states = Vec::new();
        let mut windows = Vec::new();
        for (id, state) in self.windows.all() {
            if target.is_some_and(|target| target != id) {
                continue;
            }
            windows.push(self.window_node(id, &state, cx));
            states.push(state);
        }
        // One search over every window, so `nth` counts as a snapshot does.
        // A window node can be a `within` scope. It is not an element, so it
        // is never the result.
        let mut matches: Vec<(Rc<WindowState>, bool, Node)> = Vec::new();
        for node in uipilot_core::find_nodes(&windows, selector) {
            let owner = windows
                .iter()
                .position(|window| !std::ptr::eq(window, node) && contains(window, node));
            if let Some(owner) = owner {
                matches.push((states[owner].clone(), windows[owner].focused, node.clone()));
            }
        }
        if matches.len() > 1 {
            let in_active = matches.iter().filter(|(_, active, _)| *active).count();
            if in_active == 1 {
                matches.retain(|(_, active, _)| *active);
            }
        }
        match matches.len() {
            0 => Err(AgentError::TargetNotFound(selector.to_string())),
            1 => {
                let (state, _, node) = matches.remove(0);
                Ok((state, node))
            }
            _ => Err(AgentError::AmbiguousSelector(selector.to_string())),
        }
    }

    /// The window that untargeted input goes to.
    fn input_window(&self, cx: &mut App) -> Result<Rc<WindowState>, AgentError> {
        let all = self.windows.all();
        let wanted = self
            .target_window
            .get()
            .or_else(|| cx.active_window().map(|handle| handle.window_id()));
        all.iter()
            .find(|(id, _)| Some(*id) == wanted)
            .or_else(|| all.first())
            .map(|(_, state)| state.clone())
            .ok_or_else(|| AgentError::TargetNotFound("no window is open".into()))
    }

    // ---- frames ----

    /// Lets queued work run, then draws every window so the cached trees are current.
    async fn sync(&self) {
        // GPUI handles accessibility actions and entity updates on this executor;
        // yielding lets them finish before the frame.
        for _ in 0..3 {
            yield_now().await;
        }
        for (_, state) in self.windows.all() {
            state.force_frame();
        }
        yield_now().await;
    }

    /// Waits for the UI to reflect an action, per [`SettleUntil`].
    async fn settle(&self, cx: &mut AsyncApp) {
        match self.hub.config().settle {
            SettleUntil::NextFrame => self.sync().await,
            SettleUntil::Idle { max_frames } => {
                let mut last = None;
                for _ in 0..max_frames.max(1) {
                    self.sync().await;
                    let now = cx.update(|cx| serde_json::to_string(&self.window_nodes(cx)).ok());
                    if now.is_some() && now == last {
                        break;
                    }
                    last = now;
                }
            }
        }
    }

    // ---- commands ----

    async fn handle(self: Rc<Self>, envelope: Envelope, cx: &mut AsyncApp) {
        uipilot_core::audit::log_command(self.hub.config(), &envelope.cmd);
        let Envelope { cmd, reply } = envelope;
        let response = self.run(cmd, cx).await;
        let _ = reply.send(response);
    }

    async fn run(&self, cmd: Command, cx: &mut AsyncApp) -> Response {
        let read_only = self.hub.config().read_only;
        match cmd {
            Command::Snapshot => {
                self.sync().await;
                Ok(ResponseBody::Snapshot(cx.update(|cx| self.snapshot(cx))))
            }
            Command::Query { target } => {
                self.sync().await;
                let snapshot = cx.update(|cx| self.snapshot(cx));
                Ok(ResponseBody::Nodes(
                    snapshot.select(&target).cloned().collect(),
                ))
            }
            Command::Invoke { .. } | Command::Custom { .. } | Command::SetValue { .. }
                if read_only =>
            {
                Err(AgentError::ReadOnly)
            }
            Command::Invoke {
                target,
                action,
                args,
                quiet,
            } => {
                let action = Action::Invoke {
                    target,
                    name: action,
                    args,
                };
                self.act(action, quiet, cx).await
            }
            Command::Custom { name, args } => {
                let action = Action::Invoke {
                    target: None,
                    name,
                    args: Some(args),
                };
                self.act(action, false, cx).await
            }
            Command::SetValue {
                target,
                value,
                quiet,
            } => {
                self.act(Action::SetValue { target, value }, quiet, cx)
                    .await
            }
            Command::WaitFor {
                predicate,
                timeout_ms,
                quiet,
            } => self.wait_for(predicate, timeout_ms, quiet, cx).await,
            Command::Screenshot => {
                self.sync().await;
                let window = cx.update(|cx| self.input_window(cx))?;
                crate::screenshot::capture(&window, cx).await
            }
        }
    }

    async fn wait_for(
        &self,
        predicate: Predicate,
        timeout_ms: u64,
        quiet: bool,
        cx: &mut AsyncApp,
    ) -> Response {
        let started = Instant::now();
        let deadline = started + Duration::from_millis(timeout_ms);
        let poll = self.hub.config().poll_interval;
        loop {
            self.sync().await;
            let snapshot = cx.update(|cx| self.snapshot(cx));
            if uipilot_core::eval_predicate(&predicate, &snapshot) {
                let attach = self.hub.config().post_action_snapshot && !quiet;
                return Ok(ResponseBody::Satisfied {
                    waited_ms: started.elapsed().as_millis() as u64,
                    snapshot: attach.then_some(snapshot),
                });
            }
            if Instant::now() >= deadline {
                return Err(AgentError::Timeout(format!(
                    "predicate not satisfied after {} ms",
                    started.elapsed().as_millis()
                )));
            }
            cx.background_executor().timer(poll).await;
        }
    }

    /// Runs an actuation through the tiers: the app's `dispatch` first, then
    /// the agent's own handling of the target element or built-in verb.
    async fn act(&self, action: Action, quiet: bool, cx: &mut AsyncApp) -> Response {
        let dispatched = cx.update(|cx| self.app.borrow_mut().dispatch(&action, cx));
        let result = match dispatched {
            ActionResult::Handled(result) => result,
            ActionResult::Rejected(message) => return Err(AgentError::ActionRejected(message)),
            ActionResult::BadArgs(message) => return Err(AgentError::BadArgs(message)),
            ActionResult::Unhandled => self.builtin(&action, cx).await?,
        };
        let snapshot = if self.hub.config().post_action_snapshot && !quiet {
            self.settle(cx).await;
            Some(cx.update(|cx| self.snapshot(cx)))
        } else {
            None
        };
        Ok(match action {
            Action::Invoke { .. } => ResponseBody::Invoked { result, snapshot },
            Action::SetValue { .. } => ResponseBody::ValueSet { snapshot },
        })
    }

    async fn builtin(
        &self,
        action: &Action,
        cx: &mut AsyncApp,
    ) -> Result<Option<Value>, AgentError> {
        match action {
            Action::Invoke {
                target: Some(selector),
                name,
                args,
            } => {
                self.sync().await;
                let (window, node) = cx.update(|cx| self.resolve(selector, cx))?;
                self.invoke_on(&window, &node, name, args.as_ref(), cx)
                    .await
            }
            Action::Invoke {
                target: None,
                name,
                args,
            } => self.verb(name, args.as_ref(), cx).await,
            Action::SetValue { target, value } => {
                self.sync().await;
                let (window, node) = cx.update(|cx| self.resolve(target, cx))?;
                self.set_value(&window, &node, value, cx).await?;
                Ok(None)
            }
        }
    }

    /// An action on one element.
    async fn invoke_on(
        &self,
        window: &WindowState,
        node: &Node,
        name: &str,
        args: Option<&Value>,
        cx: &mut AsyncApp,
    ) -> Result<Option<Value>, AgentError> {
        if !node.enabled {
            return Err(AgentError::ActionRejected(format!(
                "the target is disabled: {}",
                describe(node)
            )));
        }
        match name {
            // A click with modifier keys, or one that asks for the mouse, goes
            // through hit testing as a person's click does.
            "click" | "press" if input::wants_mouse(args) => {
                let center = center(node)?;
                cx.update(|cx| input::pointer(window, "mouse_click", center, args, cx))?;
            }
            "click" | "press" => request(window, node, accesskit::Action::Click, None, cx).await?,
            "mouse_click" | "double_click" | "right_click" | "hover" | "scroll" => {
                let center = center(node)?;
                cx.update(|cx| input::pointer(window, name, center, args, cx))?;
            }
            "drag" => {
                let to = self.drag_destination(window, args, cx)?;
                let phases = input::drag_phases(center(node)?, to, input::modifiers(args)?);
                for events in phases {
                    cx.update(|cx| input::send(window, events, cx))?;
                    self.sync().await;
                }
            }
            "drop_files" => {
                let paths = args
                    .and_then(|args| args.get("paths"))
                    .and_then(Value::as_array)
                    .map(|paths| {
                        paths
                            .iter()
                            .filter_map(Value::as_str)
                            .map(std::path::PathBuf::from)
                            .collect::<Vec<_>>()
                    })
                    .filter(|paths| !paths.is_empty())
                    .ok_or_else(|| {
                        AgentError::BadArgs("`paths` must be a list of file paths".into())
                    })?;
                for events in input::file_drop_phases(center(node)?, paths) {
                    cx.update(|cx| input::send(window, events, cx))?;
                    self.sync().await;
                }
            }
            other => {
                let Some(action) = tree::action_named(other) else {
                    return Err(AgentError::UnknownAction(other.to_owned()));
                };
                // GPUI handles focus and blur itself; every other action needs a listener.
                let built_in = matches!(action, accesskit::Action::Focus | accesskit::Action::Blur);
                if !built_in && !node.actions.iter().any(|a| a == other) {
                    return Err(AgentError::NotSupported(format!(
                        "{} does not support `{other}`; it supports {:?}",
                        describe(node),
                        node.actions
                    )));
                }
                request(window, node, action, args.and_then(action_data), cx).await?;
            }
        }
        Ok(None)
    }

    /// Where a `drag` ends: the center of the element `to` names, or a point
    /// `{"x": .., "y": ..}` in the window, in logical pixels.
    fn drag_destination(
        &self,
        window: &WindowState,
        args: Option<&Value>,
        cx: &mut AsyncApp,
    ) -> Result<(f32, f32), AgentError> {
        let to = args.and_then(|args| args.get("to")).ok_or_else(|| {
            AgentError::BadArgs("`drag` needs `to`: a selector or a point".into())
        })?;
        let coordinate = |key: &str| to.get(key).and_then(Value::as_f64).map(|v| v as f32);
        if let (Some(x), Some(y)) = (coordinate("x"), coordinate("y")) {
            return Ok((x, y));
        }
        let selector: Selector = serde_json::from_value(to.clone())
            .map_err(|error| AgentError::BadArgs(format!("`to` is not a selector: {error}")))?;
        let (state, node) = cx.update(|cx| self.resolve(&selector, cx))?;
        if state.handle.window_id() != window.handle.window_id() {
            return Err(AgentError::NotSupported(
                "a drag can't end in another window".into(),
            ));
        }
        center(&node)
    }

    /// `SetValue` on one element.
    async fn set_value(
        &self,
        window: &WindowState,
        node: &Node,
        value: &Value,
        cx: &mut AsyncApp,
    ) -> Result<(), AgentError> {
        if !node.enabled {
            return Err(AgentError::ActionRejected(format!(
                "the target is disabled: {}",
                describe(node)
            )));
        }
        // 1. The element says how to set its value.
        if node.actions.iter().any(|a| a == "set_value") {
            let data = action_data(value).ok_or_else(|| {
                AgentError::BadArgs("set_value takes a string, number, or boolean".into())
            })?;
            return request(window, node, accesskit::Action::SetValue, Some(data), cx).await;
        }
        // 2. A toggle: click it when its state differs.
        if let (Value::Bool(wanted), Some(Value::Bool(current))) = (value, &node.value) {
            if wanted != current {
                request(window, node, accesskit::Action::Click, None, cx).await?;
            }
            return Ok(());
        }
        // 3. A text input: focus it, then replace its text through the input handler.
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            _ => {
                return Err(AgentError::NotSupported(format!(
                    "{} has no `set_value` action and is not a toggle or text input",
                    describe(node)
                )));
            }
        };
        request(window, node, accesskit::Action::Focus, None, cx).await?;
        self.sync().await;
        if !cx.update(|cx| self.is_focused(window, node, cx)) {
            // Not focusable through accessibility; click it as a user would.
            request(window, node, accesskit::Action::Click, None, cx).await?;
            self.sync().await;
        }
        input::replace_text(window, &text).map_err(|reason| {
            AgentError::NotSupported(format!(
                "could not set text on {}: {reason}. Handle `set_value` in `dispatch`, or \
                 register `on_a11y_action(Action::SetValue, ..)` on the element",
                describe(node)
            ))
        })
    }

    fn is_focused(&self, window: &WindowState, node: &Node, _cx: &mut App) -> bool {
        let Some(node_id) = node.node_id else {
            return false;
        };
        window
            .tree
            .borrow()
            .as_ref()
            .is_some_and(|update| update.focus == NodeId(node_id))
    }

    /// A built-in action with no target element.
    async fn verb(
        &self,
        name: &str,
        args: Option<&Value>,
        cx: &mut AsyncApp,
    ) -> Result<Option<Value>, AgentError> {
        match name {
            "key" => {
                let keys = string_arg(args, "keys")?;
                let window = cx.update(|cx| self.input_window(cx))?;
                let handled = cx.update(|cx| input::keys(&window, &keys, cx))?;
                Ok(Some(json!({ "handled": handled })))
            }
            "type" => {
                let text = string_arg(args, "text")?;
                let window = cx.update(|cx| self.input_window(cx))?;
                cx.update(|cx| input::type_text(&window, &text, cx))?;
                Ok(None)
            }
            "action" => {
                let action = string_arg(args, "name")?;
                let data = args.and_then(|args| args.get("data")).cloned();
                let window = cx.update(|cx| self.input_window(cx))?;
                cx.update(|cx| input::dispatch_action(&window, &action, data, cx))?;
                Ok(None)
            }
            "windows" => {
                let nodes = cx.update(|cx| self.window_nodes(cx));
                let target = self.target_window.get().map(window_name);
                let list: Vec<Value> = nodes
                    .iter()
                    .map(|node| {
                        json!({
                            "id": node.id,
                            "title": node.label,
                            "active": node.focused,
                            "targeted": node.id == target,
                        })
                    })
                    .collect();
                Ok(Some(Value::Array(list)))
            }
            "target_window" => {
                if let Some(title) = args
                    .and_then(|args| args.get("title"))
                    .and_then(Value::as_str)
                {
                    let nodes = cx.update(|cx| self.window_nodes(cx));
                    let mut titled = self
                        .windows
                        .all()
                        .into_iter()
                        .zip(&nodes)
                        .filter(|(_, node)| node.label.as_deref() == Some(title))
                        .map(|((id, _), _)| id);
                    let found = titled
                        .next()
                        .ok_or_else(|| AgentError::TargetNotFound(format!("title={title}")))?;
                    if titled.next().is_some() {
                        return Err(AgentError::AmbiguousSelector(format!("title={title}")));
                    }
                    self.target_window.set(Some(found));
                    return Ok(None);
                }
                let wanted = args
                    .and_then(|args| args.get("id").or(Some(args)))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                match wanted {
                    None => self.target_window.set(None),
                    Some(wanted) => {
                        let found = self
                            .windows
                            .all()
                            .into_iter()
                            .find(|(id, _)| window_name(*id) == wanted)
                            .ok_or_else(|| AgentError::TargetNotFound(format!("id={wanted}")))?;
                        self.target_window.set(Some(found.0));
                    }
                }
                Ok(None)
            }
            other => Err(AgentError::UnknownAction(other.to_owned())),
        }
    }
}

/// Whether `node` is `root` or one of its descendants, by identity.
fn contains(root: &Node, node: &Node) -> bool {
    std::ptr::eq(root, node) || root.children.iter().any(|child| contains(child, node))
}

/// The snapshot id of a window node.
pub(crate) fn window_name(id: WindowId) -> String {
    format!("window:{}", id.as_u64())
}

fn describe(node: &Node) -> String {
    match (&node.id, &node.label) {
        (Some(id), _) => format!("{} `{id}`", node.role),
        (None, Some(label)) => format!("{} {label:?}", node.role),
        (None, None) => node.role.clone(),
    }
}

fn center(node: &Node) -> Result<(f32, f32), AgentError> {
    let [x0, y0, x1, y1] = node.rect.ok_or_else(|| {
        AgentError::NotSupported(format!("{} has no bounds to point at", describe(node)))
    })?;
    Ok(((x0 + x1) / 2.0, (y0 + y1) / 2.0))
}

/// A node id no element has: element ids are hashes, and this one is reserved
/// for the agent's own acknowledgement listener.
const SENTINEL: NodeId = NodeId(u64::MAX);

/// Sends an accessibility action to GPUI, as a screen reader would, and waits
/// until GPUI has handled it.
///
/// GPUI queues action requests and handles them later on its foreground
/// executor. To know when, the agent registers a listener on a node id of its
/// own and queues a second request for it: GPUI handles requests in order, so
/// when that listener runs, the first request is done.
async fn request(
    window: &WindowState,
    node: &Node,
    action: accesskit::Action,
    data: Option<ActionData>,
    cx: &mut AsyncApp,
) -> Result<(), AgentError> {
    let node_id = node
        .node_id
        .ok_or_else(|| AgentError::Internal("the target has no accessibility node".into()))?;
    let send = |target_node, action, data| {
        window.request_action(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node,
            data,
        })
    };
    if !send(NodeId(node_id), action, data) {
        return Err(AgentError::Internal(
            "the window has no accessibility callback; was the platform wrapped?".into(),
        ));
    }

    let handled = Rc::new(Cell::new(false));
    // A frame clears GPUI's listeners, so register and ask again if one intervenes.
    for _ in 0..50 {
        let flag = handled.clone();
        window
            .handle
            .update(cx, |_, window, _| {
                window.on_a11y_action(SENTINEL, accesskit::Action::Focus, move |_, _, _| {
                    flag.set(true)
                });
            })
            .map_err(|_| AgentError::Internal("the window is gone".into()))?;
        send(SENTINEL, accesskit::Action::Focus, None);
        for _ in 0..20 {
            yield_now().await;
            if handled.get() {
                return Ok(());
            }
        }
        cx.background_executor()
            .timer(Duration::from_millis(5))
            .await;
        if handled.get() {
            return Ok(());
        }
    }
    Err(AgentError::Timeout(
        "GPUI did not handle the accessibility action".into(),
    ))
}

fn action_data(value: &Value) -> Option<ActionData> {
    match value {
        Value::String(text) => Some(ActionData::Value(text.as_str().into())),
        Value::Number(number) => number.as_f64().map(ActionData::NumericValue),
        Value::Bool(flag) => Some(ActionData::Value(flag.to_string().into())),
        _ => None,
    }
}

/// A string argument: either the whole `args` value or its `key` field.
fn string_arg(args: Option<&Value>, key: &str) -> Result<String, AgentError> {
    args.and_then(|args| args.as_str().or_else(|| args.get(key)?.as_str()))
        .map(str::to_owned)
        .ok_or_else(|| AgentError::BadArgs(format!("`{key}` is required")))
}

/// Returns `Pending` once, so other tasks on the executor run first.
fn yield_now() -> impl Future<Output = ()> {
    struct YieldNow(bool);
    impl Future for YieldNow {
        type Output = ();
        fn poll(mut self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<()> {
            if self.0 {
                return Poll::Ready(());
            }
            self.0 = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
    YieldNow(false)
}
