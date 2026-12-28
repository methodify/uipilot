# Changelog

All notable changes to this project (`uipilot_core`, `uipilot_egui`, `uipilot_gpui`,
`uipilot`, `uipilot_macros`; named `egui_agent` before 0.5.0) are documented here. Versions are shared across the
workspace. Format follows [Keep a Changelog](https://keepachangelog.com);
versioning follows [SemVer](https://semver.org) (0.x: minor bumps may break).

## [0.6.0] - 2026-12-28

### Added

- **Four selectors**, for labels that hold changing text and for labels that repeat:
  - `{"label_contains": "cannot cast"}` and `{"label_starts": "database: "}` match part of a
    label, ignoring case.
  - `{"within": {"scope": <selector>, "target": <selector>}}` searches below the nodes that
    match `scope`.
  - `{"nth": {"target": <selector>, "index": 0}}` takes one of several matches, in snapshot
    order.

  They work in `query`, `invoke`, `set_value`, and `wait_for`, for egui and GPUI. One resolver
  in `uipilot_core` (`find_nodes`) now serves all of them. Exact matching is unchanged.
- **`uipilot_gpui`: more pointer actions.**
  - `drag` from one element to another element or point.
  - `mouse_click`: a click through GPUI's hit test, which a covered element doesn't receive.
    `click` still sends an accessibility action, which does no hit test.
  - `drop_files`: files dropped from outside the window.
  - A `modifiers` list (`shift`, `ctrl`, `alt`, `cmd`, `fn`, `secondary`) on every pointer
    action. A `click` with `modifiers`, or with `"mouse": true`, goes through the mouse.
- `uipilot_gpui`: `target_window` takes `{"title": "..."}` as well as an id, and a `within`
  selector can name a window node as its scope.

### Fixed

- `uipilot_gpui`: window titles on Windows. GPUI doesn't report them there, so `window` nodes
  had no `label`, `windows` listed `"title": null`, and `screenshot-capture` could pick the
  wrong window of several. The agent now keeps the title the app set.

### Changed

- `uipilot_gpui`: a selector is resolved in one search over every window, in snapshot order.
  Results are the same as before for the selectors that existed.

### Wire compatibility

- Additive. Existing messages are unchanged, and 0.5.0 tools work against 0.6.0 apps. A 0.5.0
  app answers a new selector with a `bad_request` error.

## [0.5.0] - 2026-12-27

The first release on crates.io, under a new name.

### Renamed

- **The project is now `uipilot`.** The crate names `gpui_agent` and `agent_core` belong to
  other projects on crates.io, so the family took one name.

  | Before | Now |
  |---|---|
  | crate `egui_agent` | `uipilot_egui` |
  | crate `gpui_agent` (new in this release) | `uipilot_gpui` |
  | crate `agent_core` (new in this release) | `uipilot_core` |
  | crate `egui_agent_macros` | `uipilot_macros` |
  | crate `egui_agent_mcp` | `uipilot` |
  | binary `egui-agent-cli` | `uipilot` |
  | binary `egui-agent-mcp` | `uipilot-mcp` |
  | `EGUI_AGENT_SOCKET`, `EGUI_AGENT_PIPE`, `EGUI_AGENT_TOKEN` | `UIPILOT_SOCKET`, `UIPILOT_PIPE`, `UIPILOT_TOKEN` |
  | repository `methodify/egui_agent` | `methodify/uipilot` |

  To migrate an app, change the dependency to `uipilot_egui = "0.5"` and replace `egui_agent::`
  with `uipilot_egui::`. Types, traits, features, and the wire protocol keep their names. The
  old environment variables are no longer read. The MCP server reports its name as
  `uipilot-mcp`.
- The docs moved: user docs are the pages under `docs/` (published at https://ui-pilot.dev),
  and replace `docs/USAGE.md`. The design notes are `docs/design-egui.md` and
  `docs/design-gpui.md`.

### Added

- **A documentation site**, https://ui-pilot.dev, built from the markdown in `docs/` by the
  generator in `site/`. It also publishes each page's markdown, `llms.txt`, and `llms-full.txt`
  for agents.
- **`uipilot_gpui`: the same control channel for GPUI apps.** It speaks the `uipilot_egui` wire
  protocol, so `uipilot-mcp` and `uipilot` drive a GPUI app unchanged. See
  `docs/gpui/quickstart.md` to use it and `docs/design-gpui.md` for the design.
  - Snapshots come from the AccessKit tree GPUI builds. A platform decorator
    (`uipilot_gpui::platform`) turns the tree on, reads it, and sends actions back, so an app
    needs two lines of setup and no per-widget code.
  - `Selector::Id` matches GPUI's `accessibility_id`.
  - Element actions: `click`, `focus`, `blur`, any AccessKit action the element listens for,
    and `double_click`, `right_click`, `hover`, `scroll`.
  - `set_value` on elements with a `SetValue` listener, on toggles, and on text inputs.
  - Built-in verbs: `key`, `type`, `action` (a registered GPUI action), `windows`, and
    `target_window`.
  - Every open window is in the snapshot.
  - `AgentApp` and `AgentView` add app state and verbs; `uipilot_gpui::emit` records events.
  - `uipilot_gpui::test::run` drives a headless app from a test. `uipilot_gpui::test_main!` is the
    runner for such tests: it gives each one the main thread of its own process, which macOS
    requires. Use it in a test target with `harness = false`.
  - The `font-kit` feature (on by default) turns on GPUI's text backend on macOS. If you turn
    default features off, add it back, or a macOS app draws no text.
  - The `runtime_shaders` feature builds on a Mac without Xcode's Metal toolchain.
  - Screenshots through two optional features: `screenshot-render` (GPUI's renderer) and
    `screenshot-capture` (the OS, through `xcap`). Windows and macOS.
  - Builds against `gpui` 0.3 (default) or `gpui-fast` 0.1.23+ (the `gpui-fast` feature).
  - On Windows, a window opened hidden (`show: false`) is given its real size, so an agent
    can click in it before the app shows it.
- **`uipilot_core`: the toolkit-neutral core as its own crate.** It holds the protocol,
  snapshots, predicates, command queue, transports, client, and event buffer. `uipilot_egui`
  re-exports all of it, so existing paths such as `uipilot_egui::Command` and
  `uipilot_egui::client` are unchanged.
- **`Node::attrs`**: an optional map on snapshot nodes for state with no dedicated field
  (`expanded`, `selected`, `description`, `placeholder`). `uipilot_gpui` fills it. The field
  is omitted when empty, and older tools ignore it.

### Changed

- **The 0.4.0 changes (egui 0.37) are on the main line.** 0.4.0 was tagged on a branch cut from
  0.3.2. This release joins it with 0.3.3, so it builds against egui, eframe, and egui_kittest
  0.37 and accesskit 0.25, and it has the license files.
- `uipilot_gpui` is a workspace of its own inside the repository, with its own lockfile. GPUI 0.3
  and egui 0.37 need versions of `unicode-properties` that one lockfile can't hold. This
  affects contributors only: run cargo commands for it from `uipilot_gpui/`.
- `uipilot` depends on `uipilot_core`, not `uipilot_egui`, so installing the tools no
  longer compiles egui.
- `Snapshot::from_accesskit` is now a method of the `uipilot_egui::SnapshotExt` trait, because
  `Snapshot` moved to `uipilot_core`. Add `use uipilot_egui::SnapshotExt;` where you call it.
- The audit log target is `agent::audit` (was `egui_agent::audit`), and transport log lines
  start with `agent:`.

### Fixed

- The test suites of `uipilot_egui` and `uipilot` build and pass on Windows. Tests that
  need a Unix socket are skipped there, and the MCP session tests use a named pipe.

### Wire compatibility

- No change to existing messages. 0.3.x and 0.4.0 tools work against 0.5.0 apps and the reverse.

## [0.4.0] - 2026-10-30

### Changed

- **egui 0.37 / eframe 0.37 / egui_kittest 0.37 / accesskit 0.25.** Screenshots use egui 0.37's
  callback form of `ViewportCommand::Screenshot` (`Context::request_screenshot`): the capture is
  filed under the viewport that asked, so the `Event::Screenshot` catcher plugin is gone.
  `Id::new` → `Id::unique` throughout. The test harness turns off kittest's accessible-name check
  (an agent inspects and drives apps as they are; unlabeled widgets are reached by node id) and
  bundles egui's default fonts. A collapsing header reports the `button` role (egui 0.37 gives it
  AccessKit's `DisclosureTriangle`), so label selectors keep working.
## [0.3.3] - 2026-11-17

### Added

- License files. The manifests have declared `MIT OR Apache-2.0` since 0.1.0,
  but the repository shipped no license text, so consumers had no actual
  grant. `LICENSE-MIT` and `LICENSE-APACHE` (copyright Bryon Williams) are now
  at the repository root, with a License section in the README. No code change.

## [0.3.2] - 2026-10-18

### Fixed

- **macOS build of the `pipe` (and `uds`) client** failed with E0275 (overflow evaluating
  `&Retained<_>: Read`). `Client::from_stream`'s `for<'a> &'a S: Read + Write` bound was checked
  before `S` was inferred, and on macOS objc2 (pulled in by eframe/winit) has a blanket
  `impl Read for &Retained<T>` that sent the solver into infinite recursion. `connect_pipe` and
  `connect_uds` now name the stream type explicitly. No API change.

### Known issue (upstream)

- On macOS, building `egui_agent` with the default `eframe` feature but no
  renderer fails inside eframe 0.36.2 itself: its `lib.rs` re-exports
  `native::macos::WindowChromeMetrics` without a feature gate, while `mod native`
  only exists with `glow` or `wgpu`. Apps always enable a renderer, so they are
  not affected; enable `glow` (or `eframe/wgpu`) when checking the crate alone.

## [0.3.1] - 2026-10-18

### Fixed

- **Apps with more than one native window** (deferred or immediate viewports).
  egui runs every plugin hook once per viewport pass, and eframe hands every
  captured screenshot to whichever viewport renders next. With a second window
  open, three things went wrong intermittently:
  - `screenshot` failed with "backend did not deliver a screenshot" when the
    capture landed in the other window's input. A small plugin now catches
    screenshot events in any viewport's input and `poll` finds the root's.
  - AccessKit actuation (plain-widget clicks, typing) could be injected into
    the other window's pass and lost. Queued events now wait for a root pass.
  - The AccessKit snapshot cache was replaced by whichever viewport finished
    last, often an empty secondary window. Only the root viewport's tree is
    kept now. Pass viewports are tracked as a stack because immediate
    viewports run nested inside their parent's pass.

  No API or wire-protocol change.

## [0.3.0] - 2026-09-16

### Changed (breaking for consumers)

- **Pinned to egui, eframe, and egui_kittest 0.36** (from 0.35). Apps that
  depend on this crate must move to egui/eframe 0.36 in the same change:
  egui types cross the API boundary, so mixed versions don't compile.
  accesskit stays at 0.24.1, which egui 0.36 also pins.
- Every version-specific binding was re-verified against the 0.36.2 source and
  none changed: `App::logic`/`ui` and the `glow`-dependent `on_exit`
  signature, the `Plugin` `input_hook`/`output_hook` capture and injection
  paths, `PlatformOutput::accesskit_update`, the `AccessKitActionRequest` and
  `Screenshot` events, the kittest `Harness` API, and the accesskit Click
  path that drives plain widgets. TextEdit still handles only
  `SetTextSelection`, so the emulated-typing path for string `set_value`
  stays.

No source changes were needed. The wire protocol is unchanged, so 0.2.x tools
(`egui-agent-mcp`, `egui-agent-cli`) keep working against 0.3.0 apps.

## [0.2.2] - 2026-07-20

### Added

- Regression tests pinning down CollapsingHeader actuation after a field
  report that headers "ignore" accesskit clicks. Not reproducible on 0.2.1:
  egui 0.35 headers register a `button` a11y node and its interact path
  honors accesskit Click requests — expand/collapse works by label and by
  node id, including nested in a ScrollArea. The report most likely predates
  the 0.2.0 node-id fixes, when corrupted node ids silently no-oped.
  If it recurs, capture the failing selector + `query` output.
- USAGE.md: guidance on collapsed/conditional UI (content nodes don't exist
  until drawn — click the header, `wait_for` the content, then interact; or
  prefer app-level dispatch verbs for scripted flows).

## [0.2.1] - 2026-07-20

### Fixed

- **`wait_for` no longer stalls on an idle or hidden app.** The predicate is
  re-evaluated once per frame, but an idle app produces no frames: repaint
  scheduling only ran at the end of the `ui` pass, which eframe skips entirely
  for hidden/minimized windows, so a pending `wait_for` could stop advancing.
  Two-sided fix: the transport thread now re-pumps `request_repaint()` every
  `poll_interval` while a `wait_for` is outstanding (works even when hidden —
  eframe still runs `logic` on repaint requests), and the agent also schedules
  pending-command repaints from the pre-pass, not just the post-pass.
- **Long waits are no longer killed by the liveness guard.** The transport
  bounded every command by `Config::request_timeout` (default 10s), so e.g. a
  300s `wait_for` died at 10s. `wait_for`'s transport deadline is now
  `timeout_ms + request_timeout`; other commands keep the flat guard.

## [0.2.0] - 2026-07-20

First-use feedback release. **Contains a breaking wire-format change** — keep
app and tools (`egui-agent-mcp` / `egui-agent-cli`) on matching versions.

### Changed (breaking)

- **Node ids are strings on the wire.** AccessKit node ids use the full u64
  range, which silently corrupts through any JSON stack that parses numbers as
  f64 (anything above 2^53 — notably JavaScript-based MCP hosts). Snapshot
  `node_id` fields and `{"node": ...}` selectors now serialize as strings
  (`{"node": "12345"}`). Plain JSON integers are still accepted on input when
  exact; precision-lossy floats are rejected with an error instead of being
  truncated.

### Added

- **`quiet` flag** on `invoke`, `set_value`, and `wait_for` (protocol field,
  MCP tool argument, and `--quiet` on `egui-agent-cli`): suppresses the echoed
  post-action snapshot, which is heavy for large UIs. Results and errors are
  unchanged; actions still settle before responding.
- **Unknown node ids now error.** Actuating `{"node": ...}` for a node absent
  from the a11y tree returns `target_not_found` instead of silently no-oping
  (egui drops ActionRequests for unknown targets, so stale/corrupted ids
  previously looked like success).

### Fixed

- MCP tool schemas now declare explicit types for `args` and `value`
  (previously untyped, which led at least one host to stringify structured
  arguments). Additionally, the server defensively parses JSON-encoded-string
  arguments for `target`, `predicate`, and invoke/custom `args` from
  noncompliant hosts. `set_value.value` is never de-stringified — a string is
  a first-class value for text fields; send numbers/booleans as native JSON.

## [0.1.0] - 2026-07-20

Initial implementation of the full design (`docs/egui_agent_design.md`,
milestones M0–M5), against egui/eframe/egui_kittest 0.35 and accesskit 0.24.

- Core: transport-agnostic `Command`/`Response` protocol, UI-thread command
  queue with settle semantics (`Queued → Executed → Settled → Responded`),
  `AgentApp` trait with registry-backed defaults, `Agent<A>` eframe wrapper,
  `WaitFor` predicates, domain-event stream, read-only mode, auth, audit log.
- Actuation tiers: semantic dispatch → registered-widget helpers → AccessKit
  `ActionRequest` injection for plain egui widgets (zero app code).
- Introspection: hand-written snapshots, registry auto-snapshots, and
  `Snapshot::from_accesskit` via egui's Plugin API.
- Transports: UDS (default), WebSocket (127.0.0.1), stdio, and cross-platform
  local socket / Windows named pipe (`pipe` feature) — all plain std threads.
- `egui_agent_mcp`: MCP stdio server + `egui-agent-cli` driver, both speaking
  `--socket` (UDS) and `--pipe` (Windows named pipe).
- `egui_agent_macros`: `#[derive(Snapshot)]`.
- In-process `TestHarness` over `egui_kittest`; Windows cross-compilation
  verified (`x86_64-pc-windows-msvc`).
