# uipilot_gpui design

`uipilot_gpui` gives a GPUI app the same agent control channel that `uipilot_egui` gives an egui app.
An external agent drives and inspects the app through semantic commands and structured snapshots,
over MCP, a local socket, or in-process tests.

This document is the design source of truth for the GPUI side. `docs/design-egui.md` covers
the shared ideas (the command lifecycle, the security posture, the wire protocol) and stays the
source of truth for those. If the implementation contradicts either document, raise the conflict.

## 1. Goals

- **One protocol, one set of tools.** `uipilot_gpui` speaks the `uipilot_egui` wire protocol
  unchanged. `uipilot-mcp` and `uipilot` drive either kind of app.
- **Work with no per-widget code.** An app that already sets accessibility roles is drivable after
  two lines of setup.
- **Stay out of release builds.** With `Config::enabled` false, the app runs on the plain GPUI
  platform and nothing is attached.
- **Run headlessly.** The same code path serves a real window, a hidden window, and a test with
  no display.

Non-goals: pixel-level automation, recording, and driving another process's windows. The
`gpui-kit` `driver` feature covers pointer scripting and recordings; `uipilot_gpui` covers semantic
control.

## 2. Workspace layout

| Crate | Role |
|---|---|
| `uipilot_core` | Toolkit-neutral core: protocol, snapshots, predicates, command queue, transports, client, event buffer |
| `uipilot_egui` | egui/eframe integration (unchanged API; re-exports the core) |
| `uipilot_gpui` | GPUI integration (this document) |
| `uipilot` | MCP server and CLI. Depends on `uipilot_core` only |
| `uipilot_macros` | `#[derive(Snapshot)]` for `uipilot_egui` |

`uipilot_gpui` is a workspace of its own, with its own lockfile, inside the repository. GPUI 0.3
pins `unicode-properties = "=0.1.3"` and egui 0.37 needs 0.1.4, so one lockfile can't hold both
toolkits. The crate depends on `uipilot_core` by path. An app uses one toolkit, so this constraint
doesn't reach users.

`uipilot_core::CommandHub` is the seam. A toolkit integration gives it a waker, drains it on the UI
thread with `try_recv`, and answers each `Envelope` on its reply channel.

## 3. What GPUI provides, and what it withholds

GPUI 0.3 builds an AccessKit tree for every window on every frame. Each element that has both an
element id and a role becomes a node, with bounds, label, value, state, and supported actions.
GPUI also routes AccessKit action requests back to elements: to a listener registered with
`on_a11y_action`, or, for `Click`, `Focus`, and `Blur`, to built-in handling.

Two things stand between that tree and an in-process agent:

1. **The tree is off until assistive technology connects.** The platform adapter calls an
   activation callback when a screen reader attaches. GPUI has no public call that does the same.
2. **The tree is not readable from app code.** `Window::debug_a11y_tree_json` is the only public
   read path. It leaves out bounds, and the action entry point (`Window::handle_a11y_action`) is
   crate-private.

Both problems disappear one layer down. `Platform` and `PlatformWindow` are public traits,
`Application::with_platform` accepts any implementation, and GPUI hands the callbacks and the
finished tree to the platform window through `a11y_init` and `a11y_tree_update`.

## 4. The platform decorator

`uipilot_gpui::platform::AgentPlatform` wraps the real platform. Its `open_window` wraps each window
in an `AgentWindow`. Both forward every trait method to the wrapped object, and `AgentWindow`
intercepts six:

| Method | What the decorator does |
|---|---|
| `a11y_init` | Calls the activation callback at once, keeps the action callback for the agent, and passes the real adapter a deactivation callback that does nothing, so a disconnecting screen reader can't turn the tree off |
| `a11y_tree_update` | Caches the tree and the window's scale factor, then forwards |
| `on_request_frame` | Keeps GPUI's frame callback in a shared slot so the agent can draw a frame on demand |
| `on_input` | Keeps GPUI's input callback the same way |
| `take_input_handler` | Hands the text input handler to the agent when the agent asked for it (section 7) |
| `set_input_handler`, `draw` | Forward; reserved as hook points |

Real screen readers keep working: every callback and tree update still reaches the real adapter.

The forwarding code is generated. `Platform` and `PlatformWindow` have about 200 methods between
them, several behind `cfg` attributes. `uipilot_gpui/tools/gen_delegate.py` reads the trait source
and writes `src/platform/generated_pre.rs` (GPUI) and `generated_fast.rs` (`gpui-fast`). Intercepted
methods forward to hand-written `agent_<name>` methods in `src/platform.rs`.

**Rerun the generator on every GPUI upgrade.** A new required method fails the build; a new method
with a default body compiles but silently stops being forwarded, which changes app behavior only
when the agent is enabled. That second case is why the generator, not hand edits, owns those files.

Constraints the generator works within:

- `as_test` returns a crate-private type and can't be forwarded. It is skipped; `TestAppContext`
  builds its own platform anyway (section 9).
- GPUI features that add trait methods (`wayland`, `test-support`) are mirrored as `uipilot_gpui`
  features of the same names.

One intercept exists only on Windows. There GPUI creates every window at `CW_USEDEFAULT` and
applies the requested bounds when it first shows the window. A window opened with `show: false`
keeps a placeholder content size, its content mask is empty, and no pointer event can hit an
element. `open_window` therefore sizes such a window with `SetWindowPos`. GPUI still applies its
own placement when the app shows the window.

## 5. The runtime

`Control::attach` starts one pump task on GPUI's foreground executor. The hub's waker sends on a
`flume` channel; the pump wakes, drains the hub, and spawns one task per command. Commands run
concurrently, so a long `wait_for` never blocks a `snapshot`.

Every command that reads the UI first calls `sync`:

1. Yield to the executor three times. GPUI handles accessibility actions and entity updates on
   the same executor, so this lets queued work finish.
2. Call each window's frame callback with `force_render` and `require_presentation` set. GPUI
   redraws every view and sends a fresh tree.

Forcing the frame, instead of waiting for the platform's next one, makes the result deterministic
and makes hidden, minimized, and headless windows behave like visible ones. GPUI's frame callback
is safe to call out of band: it skips re-entrant requests itself.

The egui state machine (`Queued → Executed → Settled → Responded`) maps onto this directly:

| egui | GPUI |
|---|---|
| Execute in `pre_frame` | Run in the command's task |
| Settle one frame | `sync` after the action |
| `SettleUntil::Idle { max_frames }` | `sync` until two consecutive trees are identical, up to `max_frames` |
| `wait_for` polls per frame | `sync`, evaluate, sleep `poll_interval`, repeat |

## 6. Snapshots and selectors

`tree::convert` turns each window's AccessKit tree into nested `Node`s:

| `Node` field | Source |
|---|---|
| `id` | AccessKit `author_id`, set with `.accessibility_id("...")` |
| `role` | AccessKit role, with the same names `uipilot_egui` uses (`button`, `checkbox`, `text_input`, `slider`, `label`, `window`; otherwise the lowercased variant name) |
| `label` | AccessKit label. For text elements, their text. For buttons, list items, and similar roles with no label, their text content |
| `value` | Toggled state as a boolean, else the numeric value, else the string value |
| `focused` | The tree's focus node |
| `actions` | Supported AccessKit actions in snake case |
| `rect` | Bounds in logical pixels, relative to the window |
| `node_id` | AccessKit node id (a string on the wire) |
| `attrs` | `expanded`, `selected`, `description`, `placeholder`, `keyboard_shortcut`, `level`, `min`, `max`, when set |

A text child that only repeats its parent's label is dropped, so `{"label": "Save"}` names the
button and not also the text inside it.

The snapshot holds one `window` node per open window (`id` is `window:<n>`, `label` is the title,
`focused` is whether the window is active), followed by event nodes. An `AgentApp` can add nodes
and a `data` payload.

`accessibility_id` is the registry tier. `uipilot_egui` needed registered-widget helpers because
egui exposes no stable author id; GPUI's AccessKit integration has one, and it also reaches UI
Automation on Windows, so the same ids serve external test tools.

**Selector resolution with several windows.** A selector searches every window, or only the window
chosen with the `target_window` verb. When more than one window matches, a single match in the
active window wins; otherwise the selector is ambiguous.

GPUI 0.3 has no disabled state in its accessibility API, so `enabled` is always true for GPUI
nodes.

## 7. Actuation

Actuation resolves in tiers, as in `uipilot_egui`:

1. **The app.** `AgentApp::dispatch` sees every `Invoke`, `Custom`, and `SetValue` first.
2. **The element.** If the app returns `Unhandled` and the command has a target, the agent acts
   on the accessibility node.
3. **Built-in verbs.** If there is no target, the agent tries its own verbs.

### Actions on an element

| Action | Mechanism |
|---|---|
| `click`, `press` | AccessKit `Click`. GPUI runs the element's listener or synthesizes a click at its center |
| `focus`, `blur` | AccessKit `Focus` and `Blur` |
| Any other AccessKit action (`increment`, `expand`, `scroll_into_view`, ...) | Sent if the node lists it; `not_supported` otherwise |
| `mouse_click`, `double_click`, `right_click`, `hover`, `scroll` | Mouse events through `Window::dispatch_event` at the node's center. Each takes a `modifiers` list. A `click` with `modifiers` or `"mouse": true` is a `mouse_click` |
| `drag` | Press at the node's center, eight moves with the button held, release at the destination. A frame is drawn between the three phases |
| `drop_files` | `FileDrop::Entered` with the paths, a frame, then `FileDrop::Submit` |

GPUI handles an accessibility action asynchronously: the platform callback queues the request,
and a foreground task delivers it. To know when the action has run, the agent follows it with a
second request to a sentinel node (`NodeId(u64::MAX)`) and registers a listener for that node
with `Window::on_a11y_action`. Requests are delivered in order, so the sentinel's listener firing
means the real action has been handled.

### `set_value`

1. If the node supports `SetValue`, send it with the value. The element's `on_a11y_action`
   listener decides what it means.
2. If the value is a boolean and the node has a toggled state, click when they differ.
3. Otherwise treat the node as a text input: focus it, then replace its whole text through GPUI's
   input handler.

Step 3 needs the window's `PlatformInputHandler`, which GPUI gives to the platform at the end of
each frame and takes back at the start of the next. The agent sets a flag and forces a frame; the
decorator keeps the handler GPUI takes back and returns `None` in its place. Because the forced
frame repaints everything, the focused input registers a fresh handler for the platform, so the
window is never left without one. The agent then calls `text_for_range` to learn the current
length and `replace_text_in_range` to replace it, outside any window update, as a platform IME
does.

This path requires an input handler that reports its text for an oversized range. An input that
doesn't gets a `not_supported` error naming the alternatives.

### Built-in verbs (no target)

| Verb | Arguments | Effect |
|---|---|---|
| `key` | `{"keys": "ctrl-s"}` | Dispatches keystrokes through `Window::dispatch_keystroke` |
| `type` | `{"text": "..."}` | Types into the focused element |
| `action` | `{"name": "editor::Save", "data": ...}` | Builds and dispatches a registered GPUI action |
| `windows` | none | Lists windows |
| `target_window` | `{"id": "window:3"}` or none | Scopes selectors and input to one window, or clears the scope |

An app overrides any of these by handling the name in `dispatch`.

## 8. App surface

```rust
pub trait AgentApp: 'static {
    fn snapshot(&mut self, cx: &mut SnapshotCx<'_>) -> Snapshot;        // default: windows + events
    fn dispatch(&mut self, action: &Action, cx: &mut App) -> ActionResult; // default: Unhandled
}
```

`AgentView` is the same pair for a type that lives in an `Entity`, with `Context<Self>` in
`dispatch`; `Entity<V: AgentView>` implements `AgentApp`.

`Control` is the entry point:

- `Control::spawn(cfg)` creates the queue and starts the transport.
- `control.application()` replaces `gpui_platform::application()`. `control.platform(p)` wraps a
  platform you built yourself.
- `control.attach(cx)` or `control.attach_app(app, cx)` starts the runtime inside `run`.

`uipilot_gpui::emit(cx, name, data)` records a domain event.

## 9. Testing

`uipilot_gpui::test::run` starts an application with the decorator, attaches the agent, and gives
the test body a `Driver` that submits commands straight to the hub. No transport is involved.

On Linux the application is headless: no display is needed, and the runtime's forced frames stand
in for the missing frame clock. GPUI's headless platform refuses to open windows on Windows and
macOS, so there `test::run` uses the real platform and tests open their windows hidden. Hidden
windows on Windows work because of the sizing intercept in section 4.

macOS adds two constraints. GPUI's platform panics unless it is created on the main thread, and
Rust's test harness runs tests on worker threads. `Platform::quit` also ends the process (it calls
`[NSApp terminate:]`), so `Application::run` never returns, and one process can run only one test.
Two pieces handle this:

- `test::run` settles the outcome before the process ends. A panic in `body` exits with status 101,
  and so does an app that quits before `body` finishes. On other platforms `run` returns, and the
  panic resumes in the caller.
- `test_main!` (`test::main`) replaces the default harness in a target with `harness = false`. The
  parent process starts its own executable once per test and names the test in the
  `UIPILOT_GPUI_TEST` environment variable; the child runs that test on its main thread. Tests run
  one at a time. Every platform uses this path, because Cargo can't set `harness` per platform.

`body` starts as soon as `setup` returns. Windows opened in `setup` exist by then, and `body` can
open more.

GPUI's own `TestAppContext` is not used. It constructs a crate-private `TestPlatform`, so the
decorator can't be inserted, and without it there is no tree with bounds and no action entry point.

## 10. Screenshots

Two optional features, which an app can combine:

| Feature | Mechanism | Trade-off |
|---|---|---|
| `screenshot-render` | `Window::render_to_image`: GPUI's renderer draws the last scene offscreen | Works for hidden and covered windows. Turns on GPUI's `test-support` feature. Windows and macOS only |
| `screenshot-capture` | The `xcap` crate asks the OS for the window's pixels | No GPUI test code. Needs an unlocked desktop session with the window on screen; a locked session yields a black image or an error. Windows and macOS only |

With both on, the renderer is tried first and the capture is the fallback.

## 11. gpui-fast

`gpui-fast` (the Longbridge fork) keeps GPUI's crate layout, trait shapes, and accessibility API.
The `gpui-fast` feature swaps the dependency; `uipilot_gpui::gpui` re-exports whichever engine is
selected, and crate code reaches it through one alias. With both engine features on, `gpui-fast`
wins, so `--all-features` builds work on Linux.

On macOS, link one engine only. Each engine registers the same Objective-C classes from a
constructor that runs before `main`. The second registration fails, and the process aborts. The
build itself succeeds, so `cargo check` and `cargo clippy` with `--all-features` still work.

On Windows, link one engine only. Each engine embeds an application manifest, and the linker
rejects the duplicate (`CVT1100: duplicate resource`). Build the fork with
`--no-default-features --features gpui-fast`. The crate's self dev-dependency turns default
features off for this reason.

The fork's platform traits differ by a handful of methods, which is why it has its own generated
file.

## 12. Security

Unchanged from `uipilot_egui` (its design doc, section 13): off unless `Config::enabled`, local-only
transports, optional auth token, `read_only` mode, and an audit log. One addition: when the
channel is off, `Control::application` returns the plain platform, so the decorator is not in the
process at all.

## 13. Version bindings (GPUI 0.3.0, gpui-fast 0.1.24)

Re-verify these on every upgrade:

- `Platform` and `PlatformWindow` are public and implementable; `Application::with_platform`
  exists.
- `A11yCallbacks` has `activation`, `action`, and `deactivation`. Calling `activation` sets GPUI's
  active flag and schedules a redraw.
- GPUI sends the whole tree, not a diff, on every frame through `a11y_tree_update`.
- Node bounds are in device pixels.
- The frame callback registered with `on_request_frame` draws synchronously when called with
  `force_render`, and ignores re-entrant calls.
- `Window::draw` takes the input handler from the platform at the start of a frame and sets a
  fresh one at the end.
- `PlatformInputHandler::text_for_range` and `replace_text_in_range` are public and update the
  window themselves.
- `StatefulInteractiveElement::accessibility_id` writes AccessKit's `author_id`.
- `Window::render_to_image` exists behind `test-support`.
- Accessibility action requests are delivered in order, and `Window::on_a11y_action` accepts a
  listener for a node id that no element owns (the sentinel in section 7).
- macOS: the platform must be created on the main thread, and `Platform::quit` ends the process, so
  `Application::run` never returns (section 9). Quit observers run before the process exits.
- macOS: a window opened with `show: false` has its real size, so it needs no sizing intercept.
- macOS: GPUI draws text only with its `font-kit` feature, which `uipilot_gpui/font-kit` (on by
  default) turns on. Without it GPUI logs a warning and measures and draws no glyphs. The
  accessibility tree still has the text, so only a screenshot shows the problem.
- macOS: both engines have a `runtime_shaders` feature on their platform crate, which
  the `runtime_shaders` feature turns on. Without it, the build needs Xcode's Metal toolchain.
- Windows: a window opened with `show: false` has no real size until shown (section 4).
  `WindowParams` carries the bounds as `bounds` in GPUI and as `window_bounds` in gpui-fast.

## 14. Open items

- `#[derive(Snapshot)]` emits `uipilot_egui` paths, so it doesn't serve `uipilot_gpui` yet.
- Elements with no role are invisible to the agent. Coverage in `gpui-component` 1.0 is partial.
- Linux has no screenshot path.
- A disabled state, once GPUI exposes one.
