//! A decorator over GPUI's platform that gives the agent its hooks.
//!
//! GPUI builds an AccessKit tree only after the platform reports that assistive technology
//! connected, and it hands that tree to [`PlatformWindow::a11y_tree_update`]. [`AgentPlatform`]
//! wraps the real platform and every window it opens, so the agent can turn the tree on, read
//! each update, and send action requests back through the callback GPUI registered.
//!
//! `platform/generated_*.rs` forward every other method unchanged; `tools/gen_delegate.py`
//! writes them from each engine's trait source.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use crate::g::accesskit;
use crate::g::*;
use anyhow::Result;
use futures::channel::oneshot;
#[cfg(feature = "test-support")]
use image::RgbaImage;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle as RawWindowHandle,
};
use smallvec::SmallVec;

#[cfg(not(feature = "gpui-fast"))]
#[path = "platform/generated_pre.rs"]
mod generated;
#[cfg(feature = "gpui-fast")]
#[path = "platform/generated_fast.rs"]
mod generated;

type FrameCallback = Box<dyn FnMut(RequestFrameOptions)>;
type ActionCallback = Arc<dyn Fn(accesskit::ActionRequest) + Send + Sync>;
type InputCallback = Box<dyn FnMut(PlatformInput) -> DispatchEventResult>;

/// What the agent keeps for one window. It lives on the UI thread.
pub struct WindowState {
    /// GPUI's handle for the window.
    pub handle: AnyWindowHandle,
    /// The last tree GPUI sent. GPUI sends the whole tree every frame.
    pub tree: RefCell<Option<accesskit::TreeUpdate>>,
    /// Counts tree updates, so a reader can tell that a frame happened.
    pub tree_generation: Cell<u64>,
    /// The window's scale factor when the last tree arrived. Node bounds are in device pixels.
    pub scale_factor: Cell<f32>,
    /// The title the app last gave the window: GPUI doesn't report it on Windows.
    title: RefCell<Option<String>>,
    /// When set, the next `take_input_handler` call hands the handler to the agent.
    steal_input: Cell<bool>,
    stolen_input: RefCell<Option<PlatformInputHandler>>,
    action: RefCell<Option<ActionCallback>>,
    request_frame: Rc<RefCell<Option<FrameCallback>>>,
    input: Rc<RefCell<Option<InputCallback>>>,
}

impl WindowState {
    fn new(handle: AnyWindowHandle) -> Self {
        Self {
            handle,
            tree: RefCell::new(None),
            title: RefCell::new(None),
            tree_generation: Cell::new(0),
            scale_factor: Cell::new(1.0),
            steal_input: Cell::new(false),
            stolen_input: RefCell::new(None),
            action: RefCell::new(None),
            request_frame: Rc::default(),
            input: Rc::default(),
        }
    }

    /// Takes the window's text input handler, if a text input has focus.
    ///
    /// GPUI gives the handler to the platform at the end of every frame and takes it back at
    /// the start of the next one. This draws a frame and keeps the handler GPUI takes back;
    /// the frame registers a fresh one for the platform. Call it outside any window update:
    /// the handler's methods update the window themselves.
    pub fn take_input_handler(&self) -> Option<PlatformInputHandler> {
        self.steal_input.set(true);
        self.force_frame();
        self.steal_input.set(false);
        self.stolen_input.borrow_mut().take()
    }

    /// Sends an accessibility action to GPUI, as a screen reader would.
    /// GPUI handles it on its foreground executor, not inside this call.
    pub fn request_action(&self, request: accesskit::ActionRequest) -> bool {
        match self.action.borrow().as_ref() {
            Some(action) => {
                action(request);
                true
            }
            None => false,
        }
    }

    /// Asks GPUI to draw a frame now. Headless windows have no frame clock, so this is
    /// what drives them.
    pub fn force_frame(&self) -> bool {
        // Take the callback out while it runs: drawing can re-enter this window.
        let Some(mut callback) = self.request_frame.borrow_mut().take() else {
            return false;
        };
        callback(RequestFrameOptions {
            // Presentation also exempts the frame from GPUI's idle-window throttling.
            require_presentation: true,
            force_render: true,
            ..Default::default()
        });
        let mut slot = self.request_frame.borrow_mut();
        if slot.is_none() {
            *slot = Some(callback);
        }
        true
    }

    /// Delivers an input event to GPUI, as the platform would.
    pub fn send_input(&self, event: PlatformInput) -> Option<DispatchEventResult> {
        let mut callback = self.input.borrow_mut().take()?;
        let result = callback(event);
        let mut slot = self.input.borrow_mut();
        if slot.is_none() {
            *slot = Some(callback);
        }
        Some(result)
    }
}

/// The agent's view of every open window.
#[derive(Default)]
pub struct Windows {
    states: RefCell<HashMap<WindowId, Rc<WindowState>>>,
    order: RefCell<Vec<WindowId>>,
}

impl Windows {
    pub fn get(&self, id: WindowId) -> Option<Rc<WindowState>> {
        self.states.borrow().get(&id).cloned()
    }

    /// Every open window, in the order they opened.
    pub fn all(&self) -> Vec<(WindowId, Rc<WindowState>)> {
        let states = self.states.borrow();
        self.order
            .borrow()
            .iter()
            .filter_map(|id| states.get(id).map(|state| (*id, state.clone())))
            .collect()
    }

    /// The window opened first that is still open.
    pub fn first(&self) -> Option<(WindowId, Rc<WindowState>)> {
        self.all().into_iter().next()
    }
}

/// Wraps a [`Platform`] so the agent can observe and drive its windows.
pub struct AgentPlatform {
    inner: Rc<dyn Platform>,
    windows: Rc<Windows>,
}

impl AgentPlatform {
    /// Wraps `inner`. The agent reads window state from `windows`.
    pub fn new(inner: Rc<dyn Platform>, windows: Rc<Windows>) -> Rc<Self> {
        Rc::new(Self { inner, windows })
    }
}

pub struct AgentWindow {
    inner: Box<dyn PlatformWindow>,
    id: WindowId,
    state: Rc<WindowState>,
    windows: Rc<Windows>,
}

impl Drop for AgentWindow {
    fn drop(&mut self) {
        self.windows.states.borrow_mut().remove(&self.id);
        self.windows.order.borrow_mut().retain(|id| *id != self.id);
    }
}

impl HasWindowHandle for AgentWindow {
    fn window_handle(&self) -> Result<RawWindowHandle<'_>, HandleError> {
        self.inner.window_handle()
    }
}

impl HasDisplayHandle for AgentWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.inner.display_handle()
    }
}

impl AgentPlatform {
    fn agent_open_window(
        &self,
        handle: AnyWindowHandle,
        options: WindowParams,
    ) -> anyhow::Result<Box<dyn PlatformWindow>> {
        #[cfg(target_os = "windows")]
        let hidden_bounds = (!options.show).then(|| {
            #[cfg(feature = "gpui-fast")]
            let bounds = options.window_bounds.get_bounds();
            #[cfg(not(feature = "gpui-fast"))]
            let bounds = options.bounds;
            bounds
        });
        let title = options
            .titlebar
            .as_ref()
            .and_then(|titlebar| titlebar.title.as_ref())
            .map(|title| title.to_string());
        let inner = self.inner.open_window(handle, options)?;
        #[cfg(target_os = "windows")]
        if let Some(bounds) = hidden_bounds {
            size_hidden_window(inner.as_ref(), bounds);
        }
        let id = handle.window_id();
        let state = Rc::new(WindowState::new(handle));
        *state.title.borrow_mut() = title;
        self.windows.states.borrow_mut().insert(id, state.clone());
        self.windows.order.borrow_mut().push(id);
        Ok(Box::new(AgentWindow {
            inner,
            id,
            state,
            windows: self.windows.clone(),
        }))
    }
}

/// Gives a window that opens hidden its real size.
///
/// GPUI on Windows creates every window at `CW_USEDEFAULT` and applies the
/// requested bounds only when it first shows the window. Until then the
/// content size is a placeholder, the content mask is empty, and no pointer
/// event can hit an element. Sizing the window here changes nothing for the
/// user: GPUI still applies its own placement when the app shows the window.
/// A window that already has a size is left alone.
#[cfg(target_os = "windows")]
fn size_hidden_window(window: &dyn PlatformWindow, bounds: Bounds<Pixels>) {
    use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};
    if window.content_size().width > Pixels::ZERO {
        return;
    }
    let scale = window.scale_factor();
    let device = |pixels: Pixels| (f32::from(pixels) * scale).round() as i32;
    // SAFETY: the handle belongs to the window GPUI opened on this thread.
    let result = unsafe {
        SetWindowPos(
            window.get_raw_handle(),
            None,
            device(bounds.origin.x),
            device(bounds.origin.y),
            device(bounds.size.width),
            device(bounds.size.height),
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
    };
    if let Err(error) = result {
        log::warn!("agent: could not size the hidden window: {error}");
    }
}

impl AgentWindow {
    fn agent_a11y_init(&self, callbacks: A11yCallbacks) {
        let A11yCallbacks {
            activation,
            action,
            deactivation,
        } = callbacks;
        let action: ActionCallback = {
            // The callback is `Send` but not `Sync`; the mutex adds `Sync`.
            let action = std::sync::Mutex::new(action);
            Arc::new(move |request| {
                if let Ok(action) = action.lock() {
                    action(request)
                }
            })
        };
        *self.state.action.borrow_mut() = Some(action.clone());
        // Turn the tree on for the agent. GPUI sets its active flag and schedules a redraw.
        let _ = activation();
        self.inner.a11y_init(A11yCallbacks {
            activation,
            action: Box::new(move |request| action(request)),
            // A screen reader that disconnects must not turn the tree off under the agent.
            deactivation: Box::new(move || {
                let _ = &deactivation;
            }),
        });
    }

    fn agent_a11y_tree_update(&self, tree_update: accesskit::TreeUpdate) {
        self.state.scale_factor.set(self.inner.scale_factor());
        *self.state.tree.borrow_mut() = Some(tree_update.clone());
        self.state
            .tree_generation
            .set(self.state.tree_generation.get() + 1);
        self.inner.a11y_tree_update(tree_update)
    }

    fn agent_on_request_frame(&self, callback: Box<dyn FnMut(RequestFrameOptions)>) {
        *self.state.request_frame.borrow_mut() = Some(callback);
        let slot = self.state.request_frame.clone();
        self.inner.on_request_frame(Box::new(move |options| {
            let Some(mut callback) = slot.borrow_mut().take() else {
                return;
            };
            callback(options);
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                *slot = Some(callback);
            }
        }));
    }

    fn agent_on_input(&self, callback: Box<dyn FnMut(PlatformInput) -> DispatchEventResult>) {
        *self.state.input.borrow_mut() = Some(callback);
        let slot = self.state.input.clone();
        self.inner.on_input(Box::new(move |event| {
            let Some(mut callback) = slot.borrow_mut().take() else {
                return DispatchEventResult::default();
            };
            let result = callback(event);
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                *slot = Some(callback);
            }
            result
        }));
    }

    fn agent_set_input_handler(&mut self, input_handler: PlatformInputHandler) {
        self.inner.set_input_handler(input_handler)
    }

    fn agent_take_input_handler(&mut self) -> Option<PlatformInputHandler> {
        let handler = self.inner.take_input_handler();
        if handler.is_some() && self.state.steal_input.replace(false) {
            *self.state.stolen_input.borrow_mut() = handler;
            return None;
        }
        handler
    }

    fn agent_draw(&self, scene: &Scene) {
        self.inner.draw(scene)
    }

    fn agent_set_title(&mut self, title: &str) {
        *self.state.title.borrow_mut() = Some(title.to_owned());
        self.inner.set_title(title)
    }

    /// GPUI's Windows platform doesn't implement `get_title`, so it is always
    /// empty there. The title the app set is used in its place.
    fn agent_get_title(&self) -> String {
        let title = self.inner.get_title();
        if title.is_empty() {
            self.state.title.borrow().clone().unwrap_or_default()
        } else {
            title
        }
    }
}
