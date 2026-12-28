---
title: uipilot documentation
description: Documentation for uipilot, which lets AI agents and tests drive native Rust GUI apps built with egui or GPUI through semantic commands and structured snapshots.
---

# uipilot documentation

uipilot lets an AI agent, a script, or a test drive and inspect a native Rust GUI app. The app
describes itself in structured snapshots and accepts named commands, so nothing depends on
screenshots or pixel coordinates. It works with apps built with egui or GPUI, over one wire
protocol, with one set of tools.

To learn why this approach is more reliable and how the parts fit, read
[What uipilot is](guide/overview.md).

## Start here

| You are | Read first | Then |
|---|---|---|
| Building an egui or eframe app | [egui quickstart](egui/quickstart.md) | [Make widgets addressable](egui/widgets.md) |
| Building a GPUI app | [GPUI quickstart](gpui/quickstart.md) | [Make elements addressable](gpui/elements.md) |
| An agent, or wiring an agent to an app | [Connect an MCP client](guide/mcp.md) | [Commands, responses, and errors](reference/commands.md) |
| Driving an app from a shell or a script | [Drive an app from the command line](guide/cli.md) | [Selectors and predicates](reference/selectors-and-predicates.md) |
| Writing tests | [Test an egui app with TestHarness](egui/testing.md) or [Test a GPUI app](gpui/testing.md) | [How a command runs](guide/how-commands-run.md) |
| Reviewing an app that ships the control channel | [Security model](guide/security.md) | [Configuration and transports](reference/configuration.md) |

## The crates

Version 0.5.0 is the first release on crates.io.

| Crate | What it is | How to get it |
|---|---|---|
| `uipilot_egui` | The integration for egui and eframe apps. Built against egui, eframe, and egui_kittest 0.37, and accesskit 0.25. | `uipilot_egui = "0.6"` |
| `uipilot_gpui` | The integration for GPUI apps, on the same wire protocol. Built against `gpui` 0.3, or `gpui-fast` 0.1.23 or later. | `uipilot_gpui = "0.6"` |
| `uipilot_core` | The toolkit-neutral core: protocol, command queue, transports, and a Rust client. Both toolkit crates re-export it. | `uipilot_core = "0.6"` |
| `uipilot_macros` | `#[derive(Snapshot)]` for app state. Serves `uipilot_egui` only. | `uipilot_macros = "0.6"` |
| `uipilot` | The tools: the `uipilot` command-line client and the `uipilot-mcp` MCP server. | `cargo install uipilot` |

An app depends on one toolkit crate. The tools are installed once and work with any app.

## All pages

### Guide

| Page | What it covers |
|---|---|
| [What uipilot is](guide/overview.md) | Why semantic control is more reliable than screenshots, the three ways to drive an app, and how to choose a crate. |
| [How a command runs](guide/how-commands-run.md) | The path of a command, who handles an action, settling, `wait_for`, and events. |
| [Drive an app from the command line](guide/cli.md) | Installing the tools, a first session, and the full `uipilot` reference. |
| [Connect an MCP client](guide/mcp.md) | Registering `uipilot-mcp`, a session pattern for agents, and the seven tools. |
| [Security model](guide/security.md) | What the channel exposes, and the controls for an app you ship. |

### egui

| Page | What it covers |
|---|---|
| [egui quickstart](egui/quickstart.md) | Adding `uipilot_egui` to an eframe app and driving it. |
| [Make widgets addressable](egui/widgets.md) | Registered widgets, stable ids, and plain egui widgets through AccessKit. |
| [Add app state and custom verbs](egui/app-state-and-verbs.md) | `snapshot`, `dispatch`, `#[derive(Snapshot)]`, and events. |
| [Test an egui app with TestHarness](egui/testing.md) | Headless integration tests that send commands. |
| [Screenshots, viewports, and troubleshooting](egui/screenshots-and-viewports.md) | The screenshot fallback, several viewports, and common errors. |

### GPUI

| Page | What it covers |
|---|---|
| [GPUI quickstart](gpui/quickstart.md) | Adding `uipilot_gpui` to a GPUI app and driving it. |
| [Make elements addressable](gpui/elements.md) | Roles, ids, values, element actions, built-in verbs, and several windows. |
| [Add app state and custom verbs](gpui/app-state-and-verbs.md) | `AgentView`, `AgentApp`, snapshots, dispatch, and events. |
| [Test a GPUI app](gpui/testing.md) | `test::run`, the `Driver`, and the `test_main!` runner. |
| [Engines, platforms, and screenshots](gpui/engines-and-platforms.md) | `gpui` and `gpui-fast`, per-platform notes, and screenshots. |

### Reference

| Page | What it covers |
|---|---|
| [Commands, responses, and errors](reference/commands.md) | The JSON of all seven commands, every response body, and all eleven error kinds. |
| [Selectors and predicates](reference/selectors-and-predicates.md) | The eight selectors, the ten predicates, and their matching rules. |
| [Snapshot format](reference/snapshot.md) | Node fields, roles, `attrs`, event nodes, and building nodes in Rust. |
| [Configuration and transports](reference/configuration.md) | Every `Config` field, framing, the auth handshake, and the Rust client. |

## For agents and LLMs

The documentation is written to be read as plain text.

| Resource | What it is |
|---|---|
| [`llms.txt`](https://ui-pilot.dev/llms.txt) | An index of every page, with a one-line description and a link to its raw markdown. |
| [`llms-full.txt`](https://ui-pilot.dev/llms-full.txt) | Every page in one file. |
| Raw markdown | The site publishes each page's `.md` source next to its HTML page. `llms.txt` links to each one. |

The markdown files in the repository's
[`docs/` directory](https://github.com/methodify/uipilot/tree/master/docs) are the source of the
site and hold the same text.

If you are an agent that drives an app through the MCP tools, the two pages you need are
[Connect an MCP client](guide/mcp.md) and
[Selectors and predicates](reference/selectors-and-predicates.md).

## Formerly `egui_agent` and `gpui_agent`

Before 0.5.0, this project was named `egui_agent`. The crates were renamed for the first
crates.io release:

| Old name | New name |
|---|---|
| crate `egui_agent` | `uipilot_egui` |
| crate `gpui_agent` | `uipilot_gpui` |
| crate `agent_core` | `uipilot_core` |
| crate `egui_agent_macros` | `uipilot_macros` |
| crate `egui_agent_mcp` | `uipilot` |
| binary `egui-agent-cli` | `uipilot` |
| binary `egui-agent-mcp` | `uipilot-mcp` |

Type, trait, method, feature, and command names did not change, and neither did the wire
protocol. Versions before 0.5.0 were never on crates.io. They exist only as git tags under the
old `egui_agent` name.

## Licence and source

uipilot is published by methodify under either the MIT licence or the Apache License 2.0, at
your option (`MIT OR Apache-2.0`).

The source, the issue tracker, and the changelog are at
[github.com/methodify/uipilot](https://github.com/methodify/uipilot).
