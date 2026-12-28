# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

`uipilot_egui`: a reusable crate that lets an external agent (MCP, socket, or in-process tests) drive and introspect any egui/eframe app through semantic commands and structured snapshots — not screenshots or pixel coordinates.

`uipilot_gpui` is the sister crate for GPUI apps, on the same wire protocol and tools. `uipilot_core` holds everything toolkit-neutral that both share.

**`docs/design-egui.md` is the design source of truth** for egui and for the shared ideas; **`docs/design-gpui.md`** is the source of truth for the GPUI side. `README.md` describes the shipped surface. If implementation reality contradicts the design doc, surface the conflict — don't deviate silently.

## Names, docs, and site

The project was named `egui_agent` before 0.5.0 (crates `egui_agent`, `gpui_agent`, `agent_core`, `egui_agent_mcp`, `egui_agent_macros`). Don't reintroduce the old names except in the changelog and the "formerly" notes.

User docs are the markdown pages under `docs/` (`index.md`, `guide/`, `egui/`, `gpui/`, `reference/`). They are the source of https://ui-pilot.dev, built by `site/` (`cd site && npm ci && npm run build`; the build fails on a page missing from `site/nav.json` or a broken link). Keep them plain CommonMark with relative `.md` links: agents read them raw. When behaviour changes, update the matching page in the same change. `site/DESIGN.md` is the visual identity; follow it when touching templates or CSS.

## Current state

All milestones M0–M5 implemented and tested (50+ tests, headless via `egui_kittest`). Pinned to egui/eframe/egui_kittest **0.37**, accesskit **0.25** (egui 0.37's pin). The design doc's open research questions (§10/§11/§18) are resolved — see "Resolved version bindings" below.

## Commands

- `cargo build --workspace` / `cargo check --workspace`
- `cargo test --workspace` — everything runs headlessly; no display server needed. Transport tests use real sockets in `/tmp`.
- `cargo test -p uipilot_egui --test accesskit` — run one integration-test file; add a name filter for a single test
- `cargo clippy --workspace --all-features --all-targets` and `cargo fmt --all` before committing (both must be clean)
- Feature-gated checks: `cargo check -p uipilot_egui --no-default-features`, `--all-features`
- Live demo: `DEMO_AGENT=1 cargo run -p demo_app`, then drive it with
  `cargo run -p uipilot --bin uipilot -- --socket /tmp/uipilot_egui_demo.sock snapshot`
- **`uipilot_gpui` is its own workspace** (own `Cargo.lock`; excluded from the root workspace) because GPUI 0.3 pins `unicode-properties = "=0.1.3"` and egui 0.37 needs 0.1.4. Root `--workspace` commands don't cover it: run its build, test, clippy, and fmt from `uipilot_gpui/`, or with `--manifest-path uipilot_gpui/Cargo.toml --target-dir target`. Keep its `version` equal to the root's.
- GPUI: `cd uipilot_gpui && cargo test` (headless, real GPUI event loop). Add `--features gpui-fast` to run the same tests against the fork (on Windows and macOS: `--no-default-features --features gpui-fast,font-kit,uds`; with two engines, Windows doesn't link and macOS aborts before `main`). Live demo: `GPUI_DEMO_AGENT=1 cargo run --example demo` (in `uipilot_gpui/`) (add `GPUI_DEMO_HEADLESS=1` for no window), socket `/tmp/uipilot_gpui_demo.sock`.
- GPUI on macOS: without Xcode's Metal toolchain, add `--features runtime_shaders`. GPUI tests go in a `harness = false` target and must be listed in `test_main!`.
- GPUI links `libxkbcommon-x11` on Linux. If the `-dev` package is missing, either install it or build with `--no-default-features --features gpui-pre,wayland,uds`.

## Architecture

Three layers (design doc §5):

1. **Core (transport-agnostic)**, in `uipilot_core/src/`: `protocol.rs` (serde `Command`/`Response`/`Selector`/`Predicate` + wire types), `hub.rs` (`CommandHub`: flume queue + bounded-1 reply channels bridging transport threads → UI thread; the toolkit sets a waker and drains with `try_recv`), `action.rs` (`Action`/`ActionResult`), `snapshot.rs`, `config.rs`, `predicate.rs`, `events.rs` (domain-event ring buffer), `transport/`, `client.rs`. `uipilot_egui/src/lib.rs` aliases these back under their old `crate::` paths.
2. **egui integration**, in `uipilot_egui/src/`: `app.rs` (`AgentApp` trait — the only per-app surface), `agent.rs` — `Agent<A>` runs the per-command state machine (`Queued → Executed(frame N) → Settled(frame N+1) → Responded`) in `pre_frame`/`post_frame` around the app's UI. `registry.rs` + `widgets.rs` — per-frame registry powering auto-snapshot/auto-actuation of registered widgets. `introspection.rs` — AccessKit tree capture + ActionRequest injection via an `egui::Plugin`. `test_harness.rs` — kittest-backed `TestHarness`.
3. **Adapters**: `uipilot_core`'s `transport/` (uds/ws/stdio/pipe, all blocking std threads — no tokio anywhere) and `client.rs` (blocking client used by the MCP crate), `uipilot` (depends on `uipilot_core` only) (hand-rolled MCP stdio JSON-RPC server + `uipilot`), `uipilot_macros` (`#[derive(Snapshot)]`).

**Actuation resolves in tiers** (`Agent::dispatch_action` → `registry_fallback`): app `dispatch` first; `Unhandled` falls through to registry actuation (semantic ids, one hand-off frame for the widget helper to consume); then AccessKit `ActionRequest` injection for plain egui widgets. Keep this ordering — apps override behavior by handling actions in `dispatch`.

Load-bearing constraints (design doc §4): commands only execute on the UI thread inside the frame loop; every enqueue calls `request_repaint()` on a cloned context (never switch to continuous rendering); actuating commands settle over an extra frame so snapshots aren't stale.

## uipilot_gpui architecture

All in `uipilot_gpui/src/` (design doc: `docs/design-gpui.md`):

- `platform.rs`: `AgentPlatform`/`AgentWindow` decorate GPUI's `Platform`/`PlatformWindow`. They turn the AccessKit tree on, cache each `TreeUpdate`, keep GPUI's action, frame, and input callbacks, and can take the text input handler. **`platform/generated_{pre,fast}.rs` are generated** by `tools/gen_delegate.py` from each engine's `src/platform.rs`. Never edit them by hand; rerun the generator on every GPUI or gpui-fast upgrade, then re-verify design doc §13.
- `runtime.rs`: one foreground task per command. `sync()` yields, then forces a frame on every window so the cached trees are current. Tiers: `AgentApp::dispatch` → the element (AccessKit action, mouse events, or text through the input handler) → built-in verbs (`key`, `type`, `action`, `windows`, `target_window`).
- `tree.rs`: AccessKit → `Node`. `Selector::Id` matches `accessibility_id` (AccessKit `author_id`).
- `test.rs`: `test::run` drives a headless application. GPUI's `TestAppContext` can't be used: its platform is crate-private, so the decorator can't wrap it.
- `lib.rs`: `uipilot_gpui::gpui` re-exports the selected engine (`gpui`, or `gpui-fast` when that feature is on; with both on, fast wins). Crate code, tests, and the demo name GPUI types only through it.
- Screenshots: `screenshot-render` (needs GPUI `test-support`) and `screenshot-capture` (`xcap`), both Windows/macOS only.

## Resolved version bindings (egui 0.37 — re-verify on every egui upgrade)

The pin moved from 0.36 to 0.37 in 0.4.0 (2026-10-30). What changed then: screenshots go through `Context::request_screenshot`, ids use `Id::unique`, a collapsing header has the `DisclosureTriangle` role (reported as `button`), and kittest fails a frame on a widget with no accessible name unless the harness is built with `with_accessibility_check(false)`.

- **eframe (since 0.35) splits `App::update` into `logic()` + `ui()`.** `Agent<A>` maps `pre_frame` onto `logic` and `post_frame` onto the end of `ui`. `App::on_exit`'s signature changes with eframe's `glow` feature — mirrored by the `uipilot_egui/glow` passthrough feature.
- **AccessKit read path**: an `egui::Plugin`'s `output_hook` clones `FullOutput::platform_output::accesskit_update` into a cache (`introspection.rs`); requires `ctx.enable_accesskit()`.
- **Generic actuation**: the same plugin's `input_hook` injects `egui::Event::AccessKitActionRequest` events — the mechanism kittest and screen readers use. egui 0.37 widgets handle `Click` (buttons/checkboxes), `SetValue` (sliders, NumericValue only). **TextEdit does not handle `SetValue`** — text is set by emulating a user: `Focus` request, then select-all + backspace + `Event::Text` batches injected over successive passes.
- A11y label quirk: `Role::Label` nodes carry their text in the accesskit `value` property; `introspection::convert` mirrors it into `label` so `Selector::Label` matches.
- **Multiple viewports (0.3.1+)**: egui runs every plugin hook once per viewport pass, and immediate viewports run nested inside the parent's pass, so `introspection.rs` tracks the pass viewport as a stack. The agent drives the root viewport only: event injection waits for a root pass, only the root's a11y tree is cached, and a screenshot is requested with `Context::request_screenshot`, which files the capture under the viewport that asked. Keep new hooks viewport-aware.

## Cautions

- Wire-format invariant (0.2.0+): AccessKit node ids serialize as **strings** in JSON (`node_id`, `{"node": "..."}` selectors) because they exceed JSON's f64-safe integer range — don't regress them to numbers. Protocol changes require a version bump and a `CHANGELOG.md` entry.

- Security posture is part of the design (§13): off unless `Config::enabled`, local-only transports, optional auth token, `read_only` mode, audit log. Don't weaken defaults.
- Every feature must keep the transport-free kittest path working (§16) — test new commands through `TestHarness`, not just over sockets.
- The MCP server is deliberately hand-rolled (line-delimited JSON-RPC, no tokio); keep the core free of async runtimes.
- `uipilot_egui` has a self-dev-dependency enabling test features so plain `cargo test --workspace` runs the full suite — don't remove it.
