---
title: Screenshots, viewports, and troubleshooting
description: What the screenshot command needs in an egui app, how uipilot_egui treats apps with several viewports, how to reach collapsed UI, which versions are supported, and how to fix common errors.
---

# Screenshots, viewports, and troubleshooting

This page covers the edges of `uipilot_egui`. After reading it, you know what the `screenshot`
command needs, that the agent drives the root viewport only, how to reach UI that is collapsed or
hidden, which egui versions are supported, and how to fix the common errors.

## Screenshots

The `screenshot` command returns a PNG of the current frame. It is a fallback for what a
snapshot can't describe, such as a chart, a canvas, or a layout problem.

### What it needs

1. The `screenshot` cargo feature:

   ```toml
   uipilot_egui = { version = "0.6", features = ["screenshot"] }
   ```

2. A backend that delivers screenshots. The wrapper asks egui for a capture with
   `Context::request_screenshot`, and the backend that renders the frame has to answer. eframe's
   glow and wgpu renderers do. A headless run without a renderer, such as `TestHarness`, doesn't.

### What it returns

From the command line:

```console
$ uipilot --socket /tmp/myapp.sock screenshot
```

```json
{
  "image": {
    "format": "png",
    "width": 1280,
    "height": 800,
    "data": "iVBORw0KGgoAAAANSUhEUgAA..."
  }
}
```

| Field | Meaning |
|---|---|
| `format` | Always `"png"`. |
| `width`, `height` | The size of the captured image in pixels. |
| `data` | The PNG file, base64-encoded with the standard alphabet. |

The command-line client prints that JSON. To write the image to a file, decode the `data` field.
For example, with `jq` and `base64` installed:

```console
$ uipilot --socket /tmp/myapp.sock screenshot | jq -r .image.data | base64 -d > frame.png
```

The `screenshot` tool of the MCP server returns the image as image content. See
[Connect an MCP client](../guide/mcp.md).

`screenshot` is allowed in read-only mode, together with `snapshot`, `query`, and `wait_for`.

### When it fails

Both failures are the `not_supported` error. The detail says which one you have:

| Detail | Cause | Fix |
|---|---|---|
| "built without the `screenshot` feature" | The app was compiled without the feature. | Add `features = ["screenshot"]` and rebuild the app. |
| "backend did not deliver a screenshot (renderer may not support it)" | The wrapper asked for a capture and waited 10 frames, and no image arrived. | Run the app with a real renderer. Under `TestHarness`, expect this error. |

### When to use a screenshot

Use a snapshot first. A snapshot is text: it is small, exact, and the same on every machine. It
tells an agent which widgets exist, what they hold, and what it can do to them. A screenshot
costs far more to send and to read, and an agent can't act on a pixel position, because every
command takes a selector.

| You want to know | Use |
|---|---|
| Whether a button exists, is enabled, or has focus | `snapshot` or `query` |
| The text in a field, the state of a checkbox, a slider's value | `snapshot` or `query` |
| When an operation has finished | `wait_for` |
| What a custom-painted chart or canvas shows | `screenshot` |
| Whether the layout, colours, or fonts look right | `screenshot` |

If an agent needs a screenshot to learn a piece of state, that is a sign the snapshot is missing
that state. Add it with `widgets::expose` or in your `snapshot` method. See
[Add app state and custom verbs](app-state-and-verbs.md).

## Several viewports

egui calls each native window a viewport. **The agent drives the root viewport only.** For an
app that opens more windows with deferred or immediate viewports, that means:

| Area | Behaviour |
|---|---|
| AccessKit nodes in the snapshot | Only the root viewport's accessibility tree is kept. Plain egui widgets in another viewport don't appear. |
| Actions on plain egui widgets | An injected click, focus, or text entry waits for a pass of the root viewport and goes into that pass's input. It can't reach a widget in another viewport. |
| Screenshots | The capture is of the viewport that the command runs in, which under eframe is the root viewport. |
| Your `snapshot` and `dispatch` | Not affected. They run on the app, not on a viewport. |

To let an agent work with a secondary window, don't depend on the window's widgets:

- Put the state the agent needs in the snapshot, with `Node::value` or the `data` payload. Your
  `snapshot` method can describe any window's state.
- Give the operations a verb in `dispatch`, such as `apply_settings`, so that the agent calls
  the operation and doesn't need the button in the other window.

An `egui::Window` is not a viewport. It is an area inside its viewport, so widgets in an
`egui::Window` that the root viewport draws are reachable like any other widget.

## Collapsed and conditional UI

egui rebuilds the UI every frame. A widget that isn't drawn in a frame doesn't exist in that
frame: it isn't in the snapshot, and no selector matches it. This applies to:

- The content of a closed `CollapsingHeader`.
- A window or panel that the app hasn't opened.
- Anything behind an `if` in your UI code.
- A tab that isn't selected.

An action on such a widget returns `target_not_found`. There are two ways to handle it.

### Open it, wait, then act

With the `accesskit-introspection` feature, a `CollapsingHeader` is a node with the role
`button`, the header text as its label, and a `click` action. Its content appears only after the
section opens, so wait for the content before you use it:

```console
$ uipilot --socket /tmp/myapp.sock query '{"label":"Inner"}'
{
  "nodes": []
}
$ uipilot --socket /tmp/myapp.sock invoke click --target '{"label":"Advanced"}' --quiet
$ uipilot --socket /tmp/myapp.sock wait-for '{"exists":{"label":"Inner"}}' --timeout 2000 --quiet
$ uipilot --socket /tmp/myapp.sock invoke click --target '{"label":"Inner"}' --quiet
```

The app for that session:

```rust
egui::CollapsingHeader::new("Advanced").show(ui, |ui| {
    if ui.button("Inner").clicked() {
        app.inner_clicks += 1;
    }
});
```

A second click on the header closes the section. To wait for the content to go away, use
`{"not_exists":{"label":"Inner"}}`.

If the content uses the `uipilot_egui::widgets` helpers, a command that targets `{"id": ...}`
waits `Config::actuation_grace_frames` frames (2 by default) for the widget to be drawn. That
covers a widget that appears one or two frames after the command arrives. For anything slower,
use the explicit `wait-for`.

### Or add a verb

For a flow that scripts and agents run often, a verb in `dispatch` is sturdier than driving
disclosure widgets:

```rust
fn dispatch(&mut self, action: &Action, _ctx: &egui::Context) -> ActionResult {
    match action.name() {
        "open_settings" => {
            self.settings_open = true;
            ActionResult::ok()
        }
        _ => ActionResult::Unhandled,
    }
}
```

```console
$ uipilot --socket /tmp/myapp.sock invoke open_settings
$ uipilot --socket /tmp/myapp.sock set-value '{"id":"settings_name"}' '"Ada"'
```

The verb keeps working when you move the section, rename its header, or change how it opens.

## Version compatibility

| `uipilot_egui` | egui, eframe, egui_kittest | accesskit | Where to get it |
|---|---|---|---|
| 0.5 | 0.37 | 0.25 | crates.io |

Version 0.5.0 is the first release on crates.io. Earlier versions exist only as git tags under
the project's previous name. See the [uipilot documentation](../index.md) index for the old
names.

Your app must use the same egui and eframe minor version as `uipilot_egui`, because egui types
cross the API boundary. `uipilot_egui` reads egui's AccessKit tree with the accesskit version
that egui itself depends on, so you don't add accesskit to your own dependencies.

The wire protocol can change between 0.x releases. Keep the app's `uipilot_egui` and the
installed `uipilot` tools on the same version.

## Troubleshooting

### The first snapshot after launch is empty

A snapshot describes the last completed frame. A command that arrives before the first frame
has finished sees no registered widgets and no AccessKit nodes. Wait for something you expect
before you read:

```console
$ uipilot --socket /tmp/myapp.sock wait-for '{"exists":{"id":"submit"}}' --timeout 5000
```

### A widget is on screen, but the snapshot doesn't have it

- If the widget is drawn with a plain egui call such as `ui.button(...)`, it appears only with
  the `accesskit-introspection` feature. Otherwise, draw it with a helper from
  `uipilot_egui::widgets`. See [Make widgets addressable](widgets.md).
- If you wrote your own `snapshot` method, it returns only what you add. Add
  `cx.registry_nodes()`, and `cx.accesskit_nodes()` if you use the feature.
- If the widget is in a second native window, see [Several viewports](#several-viewports).

### `target_not_found` for a widget that exists

- The widget isn't drawn in the current frame. See
  [Collapsed and conditional UI](#collapsed-and-conditional-ui).
- The widget is a registered widget inside a disabled `Ui`. Disabled registered widgets don't
  accept actions. Check the node's `enabled` field.
- The selector names an id, and the widget is a plain egui widget. Plain widgets have no `id`.
  Select them by label, role, or node id.
- The selector is a `node` id from an earlier run. Read a new snapshot.

### `unknown_action` for a verb of your own

Your `dispatch` returned `ActionResult::Unhandled` for that name, and the command had no target.
Check the spelling in the `match`, and check that the app you run is wrapped with
`uipilot_egui::wrap`.

### A build error about `on_exit`

eframe's `glow` feature changes the signature of `eframe::App::on_exit`, and `uipilot_egui`'s
`glow` feature must match it. If the error is in `uipilot_egui`, your build has eframe's `glow`
feature on: add `features = ["glow"]` to `uipilot_egui`. If the error is in your own
`impl eframe::App` and you don't use the glow renderer, remove `glow` from `uipilot_egui`,
because that feature turns on eframe's. Cargo unifies features across the whole build, so another
crate in your workspace can turn on eframe's `glow` feature too. To see which crate does, run
`cargo tree -e features -i eframe`.

### "expected `egui::Context`, found `egui::Context`"

Your build has two versions of egui: the one your app uses and the one `uipilot_egui` uses. To
list them, run `cargo tree -d`, or `cargo tree -i egui`. Move your app to egui and eframe 0.37,
or use the `uipilot_egui` release that matches your egui version.

### `not_supported` from `screenshot`

See [When it fails](#when-it-fails).

### `not_supported` with the detail "agent control disabled"

The app's `Config::enabled` is `false`. With a socket or pipe transport, a disabled app doesn't
open the channel at all, so you see this detail only from in-process callers such as
`TestHarness`. Over a transport, a disabled app looks like an app that isn't running.

### The tools can't connect

The app isn't running, it was started without the environment variable that your code ties to
`Config::enabled`, or the socket path or pipe name differs between the app and the tool. See
[Drive an app from the command line](../guide/cli.md).

### On macOS, `uipilot_egui` doesn't build on its own

eframe 0.37 on macOS doesn't compile with no renderer feature: it re-exports a type from a
module that exists only with `glow` or wgpu. An app always turns on a renderer, so an app build
isn't affected. You can see the error when you check a crate that depends on `uipilot_egui` with
its default `eframe` feature and on nothing that selects a renderer. To fix it, turn on a
renderer: add `features = ["glow"]` to `uipilot_egui`, or depend on eframe with its `wgpu`
feature.

### A command times out when the window is hidden

The wrapper keeps asking egui for repaints while a command is pending, and it runs commands in
eframe's `logic` step, which eframe also calls for a hidden window. If commands still time out,
check that your code doesn't block the UI thread, and that a custom integration runs a frame
whenever egui requests a repaint. See [egui quickstart](quickstart.md#without-eframe).

## Related pages

- [egui quickstart](quickstart.md): the feature table and the `glow` rule.
- [Make widgets addressable](widgets.md): registered widgets and AccessKit.
- [How a command runs](../guide/how-commands-run.md): frames, settling, and waiting.
- [Commands, responses, and errors](../reference/commands.md): every error kind.
