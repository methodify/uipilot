---
title: Engines, platforms, and screenshots
description: Choose between gpui and gpui-fast, pick the uipilot_gpui features for Linux, Windows, or macOS, enable screenshots, and fix common build and runtime problems.
---

# Engines, platforms, and screenshots

This page gives you the right `uipilot_gpui` feature list for your GPUI engine and operating
system, shows how to enable the `screenshot` command, and lists each platform's limits. It ends
with troubleshooting for GPUI apps.

If you want a starting point and nothing else, use this table:

| You build | Dependency line |
|---|---|
| `gpui` 0.3, Linux or macOS | `uipilot_gpui = "0.5"` |
| `gpui` 0.3, Windows or every platform | `uipilot_gpui = { version = "0.5", features = ["pipe"] }` |
| `gpui-fast`, every platform | `uipilot_gpui = { version = "0.5", default-features = false, features = ["gpui-fast", "font-kit", "x11", "wayland", "pipe"] }` |

The [GPUI quickstart](quickstart.md#features) has the table of every feature.

## Two engines

`uipilot_gpui` builds against one of two GPUI engines:

| Feature | Engine | Version |
|---|---|---|
| `gpui-pre` (default) | `gpui`, Zed's GPUI from crates.io | 0.3 |
| `gpui-fast` | `gpui-fast`, the Longbridge fork | 0.1.23 or later |

Your app must build against the same engine, at a compatible version, so that the build holds one
copy of GPUI. GPUI types cross the API boundary. A second copy fails with errors such as
"expected `gpui::App`, found `gpui::App`".

To select `gpui-fast`, turn the default features off and list what you need:

```toml
[dependencies]
uipilot_gpui = { version = "0.5", default-features = false, features = ["gpui-fast", "font-kit", "x11", "wayland", "pipe"] }
```

Turning the defaults off also removes `font-kit`, `x11`, `wayland`, and `uds`, which is why the
line lists the first three again. If you use `Transport::UnixSocket`, add `uds` too.

Rules for the engine features:

- **Neither on:** the build stops with a compile error that asks for `gpui-pre` or `gpui-fast`.
- **Both on:** the build uses `gpui-fast`. Both engines are compiled, so the build is slower.
  This is what a build with `--all-features` gets on Linux.
- **Both on, on Windows:** linking fails with `CVT1100: duplicate resource`. Each engine embeds an
  application manifest, and the linker rejects the second one. On Windows, a build links one
  engine only.
- **Both on, on macOS:** the build succeeds, but the app aborts before `main` runs. Both engines
  register the same Objective-C classes, and the second registration panics. On macOS, a build
  uses one engine only.

The command set, the snapshot format, and the API of `uipilot_gpui` are the same for both
engines.

## Name GPUI types through `uipilot_gpui::gpui`

The module `uipilot_gpui::gpui` re-exports the selected engine: `gpui`, or `gpui-fast` when that
feature is on.

```rust
use uipilot_gpui::gpui::{App, Role, Window, div, prelude::*};
```

Code that imports GPUI this way builds against either engine with no change, and needs no direct
dependency on either crate. Imports from your own `gpui` or `gpui-fast` dependency work too, as
long as they resolve to the engine `uipilot_gpui` selected.

## Linux

- **Display features.** `x11` and `wayland` mirror GPUI's features of the same names. Both are on
  by default. They change the GPUI platform interface that `uipilot_gpui` wraps, so keep them
  equal to the features your app enables on GPUI.
- **`libxkbcommon-x11`.** With the `x11` feature, GPUI links this library. If linking fails with
  `unable to find library -lxkbcommon-x11`, install the development package
  (`libxkbcommon-x11-dev` on Debian and Ubuntu), or build without `x11`:

  ```toml
  uipilot_gpui = { version = "0.5", default-features = false, features = ["gpui-pre", "wayland", "uds"] }
  ```

- **Headless runs.** An application built with `control.headless_application()` opens windows
  with no display. The agent draws each frame itself, so snapshots and actions work as they do
  with a visible window. Tests with `test::run` use this mode on Linux.
- **Transport.** `uds` (on by default) serves a Unix socket at a path. `pipe` also works, and
  serves a local socket by name.
- **Screenshots.** Linux has no screenshot path. The `screenshot` command returns
  `not_supported`.

## Windows

- **Transport.** Unix sockets aren't available. Enable `pipe`, and use
  `Transport::Pipe("myapp.agent".into())`. Clients connect with `--pipe myapp.agent`.
- **One engine per build.** See [Two engines](#two-engines). For `gpui-fast`, set
  `default-features = false`.
- **Hidden windows.** A window opened with `show: false` gets its real size at once when the
  control channel is on, so an agent can click in it before the app shows it. Tests use this.
- **Headless.** GPUI's headless platform can't open windows on Windows. Use
  `control.application()` with hidden windows.
- **Screenshots.** Both screenshot features work.

To build one app for every platform, choose the transport with `cfg`, as the demo does:

```rust
use uipilot_gpui::Transport;

#[cfg(unix)]
fn transport() -> Transport {
    Transport::UnixSocket("/tmp/myapp.sock".into())
}

#[cfg(not(unix))]
fn transport() -> Transport {
    Transport::Pipe("myapp.agent".into())
}
```

`Transport::UnixSocket` needs the `uds` feature, and `Transport::Pipe` needs `pipe`. Or use
`Transport::Pipe` on every platform, and skip the `cfg`.

## macOS

**Status.** On macOS (arm64), the crate's tests, the live demo, and both screenshot features pass.
Two paths are not yet verified:

- the default build, which compiles GPUI's Metal shaders at build time
- `screenshot-capture` when the Screen Recording permission is denied

**Features that matter on macOS:**

| Feature | Default | Why |
|---|---|---|
| `font-kit` | Yes | GPUI's text backend on macOS. Without it, the app draws no text. The accessibility tree still holds the text, so snapshots look correct and only the window or a screenshot shows the problem. If you turn default features off, list `font-kit` again |
| `runtime_shaders` | No | Compiles GPUI's Metal shaders when the app starts, not at build time. Enable it on a Mac without Xcode's Metal toolchain |

Both features have no effect on other platforms, so you can leave them in a cross-platform
feature list.

**One engine per build.** See [Two engines](#two-engines). For `gpui-fast`, set
`default-features = false`.

**The main thread.** GPUI must start on the main thread on macOS, and quitting a GPUI app ends
the process, so `Application::run` never returns. A normal `main` already satisfies both. Tests
need the `test_main!` runner; see [Test a GPUI app](testing.md).

**Headless.** GPUI's headless platform can't open windows on macOS. Use `control.application()`
with hidden windows.

## Screenshots

The `screenshot` command returns a PNG of one window. Two optional features provide it. Enable
either, or both:

| Feature | How it gets the pixels | Works when the window is hidden or covered | Requirements | Platforms |
|---|---|---|---|---|
| `screenshot-render` | GPUI's own renderer draws the window's last frame to an image | Yes | Turns on GPUI's `test-support` feature in your build | Windows, macOS |
| `screenshot-capture` | The operating system captures the window, through the `xcap` crate | No | An unlocked desktop session with the window on screen. A locked or disconnected session gives a black image or an error | Windows, macOS |

```toml
uipilot_gpui = { version = "0.5", features = ["pipe", "screenshot-render"] }
```

With both features on, the agent tries the renderer first and uses the capture as the fallback.

Which to choose:

- Choose `screenshot-render` for tests, hidden windows, and machines with no one logged in at the
  screen.
- Choose `screenshot-capture` when you don't want GPUI's `test-support` code in the build. It
  captures what the operating system shows. On Windows, if the window-capture call fails, the
  agent captures the window's rectangle from its monitor, and anything that covers the window is
  in the image. A minimized window gives an error. On macOS,
  the image includes the title bar, so it is taller than the window's content and element `rect`s
  don't line up with it. A hidden window gives an error on macOS.

Take a screenshot:

```console
$ uipilot --pipe myapp.agent screenshot
```

The response holds the image as base64 text:

```json
{
  "image": {
    "format": "png",
    "width": 960,
    "height": 640,
    "data": "iVBORw0KGgo..."
  }
}
```

With several windows open, the screenshot shows the window chosen with the `target_window` verb,
or else the active window, or else the first open window.
[Make elements addressable](elements.md#several-windows) describes `target_window`.

The `screenshot` command returns `not_supported` when the build has neither feature, when the
platform is Linux, or when every enabled method failed. The error detail names the reason for
each method.

A snapshot is the better tool for most tasks: it is smaller, exact, and works on every platform.
To check what the snapshot can't describe, such as layout, colour, or missing text, use a
screenshot.

## Troubleshooting

### The snapshot has no windows

The application wasn't built through `Control`. Build it with `control.application()`, or wrap
your platform with `control.platform(...)`. Also check that `Config::enabled` is true in this run:
when it is false, `control.application()` returns the plain GPUI application.

### The snapshot has windows but no elements

No element has both an element id and a role. Add `.id(...)` and `.role(...)` to the elements the
agent should see. [Make elements addressable](elements.md) shows how.

### A selector with `id` finds nothing

`{"id": "save"}` matches `.accessibility_id("save")`, not the element id from `.id("save")`. Add
`accessibility_id` to the element.

### `set_value` on a text input returns `not_supported`

The agent replaces text through GPUI's input handler, and this input's handler either didn't take
focus or doesn't report its text. Register
`.on_a11y_action(accesskit::Action::SetValue, ...)` on the element, or handle `set_value` in your
app's `dispatch`. [Make elements addressable](elements.md) lists the steps `set_value` takes.

### A command fails with `ambiguous_selector`

The selector matches more than one element. If the matches are in different windows, scope the
commands with `target_window`. If they are in one window, give each element its own
`accessibility_id`.

### A command fails with `target_not_found` on `window:<n>`

Window ids are GPUI's own ids and are often large numbers, such as `window:4294967297`. Read the
ids from the `windows` verb or from the snapshot. Don't guess them.

### Build errors such as "expected `gpui::App`, found `gpui::App`"

The build holds two copies of GPUI. Make your app depend on the same engine and version that
`uipilot_gpui` selected, or name GPUI types through `uipilot_gpui::gpui`. `cargo tree -d` lists
duplicated crates.

### Linking fails on Linux with `unable to find library -lxkbcommon-x11`

Install `libxkbcommon-x11-dev`, or build without the `x11` feature. See [Linux](#linux).

### Linking fails on Windows with `CVT1100: duplicate resource. type:MANIFEST`

Both engines are in the build. Use `default-features = false` with `gpui-fast`.

### A macOS app aborts at startup with `panic in a function that cannot unwind`

If the backtrace names `build_classes`, both engines are in the build. Use
`default-features = false` with `gpui-fast`.

### The build fails on macOS with `cannot execute tool 'metal' due to missing Metal Toolchain`

Xcode ships the Metal compiler as a separate download. Enable the `runtime_shaders` feature, or
install the compiler with `xcodebuild -downloadComponent MetalToolchain`.

### A macOS app draws no text

Default features are off, and `font-kit` went with them. Add `font-kit` to the feature list.

### A test panics on macOS with `Mac platform not created on main thread`

The test runs under Rust's default harness. Set `harness = false` for the test target and list
the tests in `test_main!`. See [Test a GPUI app](testing.md).

### `screenshot` returns `not_supported`

Enable `screenshot-render` or `screenshot-capture`, and run on Windows or macOS. On Linux, no
screenshot method exists. If a feature is on, read the error detail: it names why each method
failed.

### A client can't connect

Check that the app runs with the channel enabled, and that the client names the same endpoint:
`--socket <path>` for `Transport::UnixSocket`, `--pipe <name>` for `Transport::Pipe`. If the app
sets `Config::auth`, the client must send the token.
[Drive an app from the command line](../guide/cli.md) covers the client's options.

## Next steps

- [GPUI quickstart](quickstart.md): the setup, and the full feature table.
- [Test a GPUI app](testing.md): the test runner and per-platform behaviour.
- [Configuration and transports](../reference/configuration.md): every transport in detail.
