---
title: Selectors and predicates
description: The JSON form of all eight selectors and all ten predicates, with the matching, uniqueness, and evaluation rules.
---

# Selectors and predicates

A selector names the node a command applies to. A predicate states a condition for `wait_for`.
This page gives the JSON form of each one and the rules that decide what it matches, so you can
predict the result before you send the command.

Both are part of the wire protocol described in
[Commands, responses, and errors](commands.md). The nodes they match are described in
[Snapshot format](snapshot.md).

## Selectors

A selector is a JSON object with one key.

| Selector | JSON form | Matches a node when |
|---|---|---|
| `id` | `{"id": "save"}` | The node's `id` equals the string. |
| `label` | `{"label": "Save"}` | The node's `label` equals the string. |
| `role` | `{"role": {"role": "button"}}` | The node's `role` equals the string. |
| `role` with `name` | `{"role": {"role": "button", "name": "Save"}}` | The node's `role` equals `role`, and its `label` or its `id` equals `name`. |
| `node` | `{"node": "14529614299240834936"}` | The node's `node_id` equals the number. |
| `label_contains` | `{"label_contains": "cannot cast"}` | The node's `label` contains the text, ignoring case. |
| `label_starts` | `{"label_starts": "database: "}` | The node's `label` starts with the text, ignoring case. |
| `within` | `{"within": {"scope": {"id": "results"}, "target": {"label": "Save"}}}` | The node matches `target` and is a descendant of a node that matches `scope`. |
| `nth` | `{"nth": {"target": {"label": "Save"}, "index": 1}}` | The node is the match of `target` at position `index`, counted from zero. |

`label_contains`, `label_starts`, `within`, and `nth` are new in 0.6.0. An app built with an
earlier version answers them with a `bad_request` error.

The `role` selector is an object inside an object: the outer key says that this is a role
selector, and the inner `role` field holds the role string. `name` is optional.

Examples in a command:

```json
{"id": 1, "command": {"query": {"target": {"role": {"role": "checkbox"}}}}}
```

```json
{"id": 2, "command": {"invoke": {"action": "click", "target": {"label": "Add"}}}}
```

## Matching rules

- `id`, `label`, `role`, and `node` compare the whole string, exactly and with case. For part of a
  label, use `label_contains` or `label_starts`; both ignore case. There are no wildcards or
  regular expressions.
- A node without an `id` never matches an `id` selector, and a node without a `label` never
  matches a `label` selector.
- The `name` of a `role` selector matches the node's `label` or its `id`. So
  `{"role": {"role": "button", "name": "add"}}` finds the button whose id is `add`, and
  `{"role": {"role": "button", "name": "Add"}}` finds the button whose label is `Add`.
- A selector searches the whole tree: top-level nodes and their `children`, at any depth.
- Results come in depth-first order: a node, then its children, then its next sibling.

`within` and `nth` take other selectors, so they can nest:

- `within` searches below every node that matches `scope`. A scope node is never its own result,
  and a node below two nested scopes is returned once.
- `nth` counts the matches of `target` in the order above. If there are fewer than `index + 1`
  matches, it matches nothing, and a command that needs a target fails with `target_not_found`.
- An `nth` inside the `target` of a `within` counts below each scope separately. An `nth` around a
  `within` counts over all scopes together.

For example, this selector names the second button in the node with the id `editor`:

```json
{"nth": {"index": 1, "target": {"within": {"scope": {"id": "editor"}, "target": {"role": {"role": "button"}}}}}}
```

## Uniqueness

How many nodes a selector may match depends on the command.

| Command | Matches allowed | No match | More than one match |
|---|---|---|---|
| `query` | Any number | Empty `nodes` list | All of them are returned |
| `invoke` with a `target` | Exactly one | `target_not_found` | `ambiguous_selector` |
| `set_value` | Exactly one | `target_not_found` | `ambiguous_selector` |
| `wait_for` | Any number | The predicate does not hold yet | See "How a predicate is evaluated" |

Two toolkit-specific rules apply to `invoke` and `set_value`:

- **`uipilot_egui`**: an `id` selector is taken as the id of a registered widget without a search.
  If no widget with that id draws within `Config::actuation_grace_frames` frames (2 by default),
  the error is `target_not_found`.
- **`uipilot_gpui`**: the search covers the elements of every open window. When a selector
  matches in several windows and exactly one match is in the active window, that match is used.
  Otherwise the error is `ambiguous_selector`. To restrict the search to one window, use a
  `within` selector with the window node as its scope, or call the `target_window` verb; see
  [Make elements addressable](../gpui/elements.md).

If an app's own `dispatch` handles the action, the app decides what the selector means, and these
rules don't apply.

## Node ids are strings

The `node` selector and the `node_id` field of a node hold an AccessKit node id. On the wire, the
id is a JSON **string**:

```json
{"node": "14529614299240834936"}
```

Node ids use the full unsigned 64-bit range. Many JSON parsers, including every JavaScript one,
read numbers as 64-bit floats and silently change any integer above 2^53. A string passes through
every JSON library unchanged.

The app always writes node ids as strings. On input it also accepts a JSON integer, but only when
the value arrives exact. Send strings.

In Rust the selector is `Selector::Node(u64)`. Serialization to a string is automatic.

## Which selector to use

| Selector | Stable across | Use it for |
|---|---|---|
| `id` | Runs and releases, as long as the developer keeps the id | Scripts, tests, and any repeated action. Prefer it. |
| `label` | Runs, until the visible text changes or is translated | Discovery, and widgets that have no id. |
| `role` with `name` | The same as `label` or `id`, whichever `name` matches | Telling apart two nodes that share a label, such as a button and a text with the same words. |
| `role` alone | Runs | `query`, to list all nodes of one kind, for example all `event` nodes. |
| `node` | One session at most | Acting on a node you found in the snapshot you hold, when it has no id and its label is not unique. |

Treat a `node_id` as valid for the snapshot it came from. The toolkit computes it as a hash, so
it can change when the UI changes.

Where ids come from:

- In `uipilot_egui`, the id is the one you pass to a helper in `uipilot_egui::widgets`. Nodes read
  from AccessKit have a `node_id` and no `id`. See [Make widgets addressable](../egui/widgets.md).
- In `uipilot_gpui`, the id is the element's `accessibility_id`. See
  [Make elements addressable](../gpui/elements.md).

## Predicates

A predicate is a JSON object with one key. There are ten.

| Predicate | JSON form | Holds when |
|---|---|---|
| `exists` | `{"exists": SELECTOR}` | At least one node matches the selector. |
| `not_exists` | `{"not_exists": SELECTOR}` | No node matches the selector. |
| `value_eq` | `{"value_eq": {"target": SELECTOR, "value": VALUE}}` | A matching node's `value` equals `VALUE`. |
| `enabled` | `{"enabled": SELECTOR}` | A matching node has `enabled` `true`. |
| `disabled` | `{"disabled": SELECTOR}` | A matching node has `enabled` `false`. |
| `focused` | `{"focused": SELECTOR}` | A matching node has `focused` `true`. |
| `data_eq` | `{"data_eq": {"pointer": "/path", "value": VALUE}}` | The snapshot's `data` payload, at the JSON pointer, equals `VALUE`. |
| `all` | `{"all": [PREDICATE, ...]}` | Every predicate in the list holds. |
| `any` | `{"any": [PREDICATE, ...]}` | At least one predicate in the list holds. |
| `not` | `{"not": PREDICATE}` | The inner predicate does not hold. |

One example of each, with selectors written out:

```json
{"exists": {"id": "results"}}
```

```json
{"not_exists": {"label": "Loading"}}
```

```json
{"value_eq": {"target": {"id": "task_count"}, "value": 2}}
```

```json
{"enabled": {"id": "submit"}}
```

```json
{"disabled": {"id": "submit"}}
```

```json
{"focused": {"id": "name"}}
```

```json
{"data_eq": {"pointer": "/total_added", "value": 2}}
```

```json
{"all": [{"exists": {"id": "results"}}, {"not_exists": {"label": "Loading"}}]}
```

```json
{"any": [{"exists": {"label": "Saved"}}, {"exists": {"label": "Save failed"}}]}
```

```json
{"not": {"focused": {"id": "name"}}}
```

A predicate goes in the `predicate` field of a `wait_for` command:

```json
{"id": 3, "command": {"wait_for": {
  "predicate": {"exists": {"id": "results"}},
  "timeout_ms": 3000
}}}
```

## How a predicate is evaluated

The app evaluates the predicate against a fresh snapshot: once at the start, and then again each
time the UI updates or the poll interval passes, until it holds or the timeout passes.

- A predicate never returns an error because of its selector. When no node matches, `exists`,
  `value_eq`, `enabled`, `disabled`, and `focused` do not hold, and `not_exists` holds.
- When several nodes match, `value_eq`, `enabled`, `disabled`, and `focused` hold if **any** of
  the matching nodes meets the condition. A predicate does not require a unique match. If the
  selector can match more than one node, narrow it, or the wait can end on a node you did not
  mean.
- `value_eq` compares JSON values exactly, including the type. The number `2` does not equal the
  string `"2"`, and `true` does not equal `"true"`. A node with no `value` never equals anything,
  including `null`.
- An integer does not equal a float: `5` does not equal `5.0`. Write the number the way the
  snapshot shows it. Sliders report floats, so wait for `7.0`, not `7`. Counters that the app
  stores as integers report `7`.
- `not` inverts the result as a whole. `{"not": {"enabled": SELECTOR}}` holds when no matching
  node is enabled, which includes the case where no node matches. `{"disabled": SELECTOR}` holds
  only when a matching node exists and is disabled.
- `all` with an empty list holds. `any` with an empty list does not.

## `data_eq` and JSON pointers

`data_eq` reads the snapshot's `data` field, the free-form payload an app can attach to its
snapshot. `pointer` is a JSON Pointer (RFC 6901): a path of `/`-separated keys and array indexes
from the root of `data`.

For this snapshot:

```json
{"nodes": [], "data": {"tasks": [{"text": "write docs", "done": false}], "total_added": 1}}
```

| Pointer | Value it reads |
|---|---|
| `/total_added` | `1` |
| `/tasks/0/text` | `"write docs"` |
| `/tasks/0/done` | `false` |
| `` (empty string) | The whole `data` value |

`data_eq` does not hold when the snapshot has no `data`, or when the pointer leads nowhere. In a
key, write `~1` for `/` and `~0` for `~`.

## Recipes

### Wait for an event

An app can emit named events. Each one appears in the snapshot as a node with the role `event`,
the event name as its `label`, and the id `event:<seq>`. To wait until an event named `saved` is
in the buffer:

```json
{"exists": {"role": {"role": "event", "name": "saved"}}}
```

This also holds for a `saved` event from earlier that is still in the buffer. To wait for an
event that is new, first read the highest sequence number with
`{"query": {"target": {"role": {"role": "event"}}}}`, run your action, and then wait for the next
number. If the highest was 4:

```json
{"exists": {"id": "event:5"}}
```

Sequence numbers start at 0 and go up by one per event, of any name. See
[How a command runs](../guide/how-commands-run.md) for the event buffer.

### Wait for a value

```json
{"value_eq": {"target": {"id": "status"}, "value": "ready"}}
```

For text shown by a label, the text is in the node's `label`, so wait for the label to exist:

```json
{"exists": {"label": "Count: 3"}}
```

### Wait for a node to go away

```json
{"not_exists": {"id": "spinner"}}
```

### Wait for either of two outcomes

```json
{"any": [{"exists": {"label": "Saved"}}, {"exists": {"label": "Save failed"}}]}
```

The `satisfied` response includes the snapshot, unless you set `quiet`. Read it to see which
outcome occurred.

### Wait until a button can be clicked

```json
{"all": [{"exists": {"id": "submit"}}, {"enabled": {"id": "submit"}}]}
```
