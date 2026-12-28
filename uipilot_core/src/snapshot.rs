//! Structured snapshots: the "text instead of a screenshot" payload.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::protocol::Selector;

/// Well-known role strings. Roles are open-ended (`Node::role` is a `String`);
/// these constants cover the common widgets and match what the registry helpers emit.
pub mod roles {
    pub const BUTTON: &str = "button";
    pub const CHECKBOX: &str = "checkbox";
    pub const TEXT_INPUT: &str = "text_input";
    pub const SLIDER: &str = "slider";
    pub const LABEL: &str = "label";
    pub const VALUE: &str = "value";
    pub const WINDOW: &str = "window";
    pub const EVENT: &str = "event";
    pub const UNKNOWN: &str = "unknown";
}

/// One UI/state node in a snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    /// Developer-assigned stable semantic id, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Widget/state role, e.g. `"button"`. See [`roles`].
    pub role: String,
    /// Accessible label / display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Current value (text content, slider position, checked state...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub focused: bool,
    /// Action names invokable on this node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<String>,
    /// Screen rect `[min_x, min_y, max_x, max_y]`, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<[f32; 4]>,
    /// AccessKit node id, when the node came from the a11y tree.
    /// Serialized as a **string** — node ids use the full u64 range and
    /// corrupt through JSON parsers that read numbers as f64.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "crate::protocol::opt_u64_as_string"
    )]
    pub node_id: Option<u64>,
    /// Extra state that has no dedicated field, such as `expanded`, `selected`,
    /// `description`, or `placeholder`. Absent when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attrs: Option<serde_json::Map<String, Value>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

fn default_true() -> bool {
    true
}

impl Node {
    pub fn new(role: impl Into<String>) -> Self {
        Self {
            id: None,
            role: role.into(),
            label: None,
            value: None,
            enabled: true,
            focused: false,
            actions: Vec::new(),
            rect: None,
            node_id: None,
            attrs: None,
            children: Vec::new(),
        }
    }

    pub fn button(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(roles::BUTTON)
            .with_id(id)
            .with_label(label)
            .with_actions(["click"])
    }

    pub fn checkbox(id: impl Into<String>, label: impl Into<String>, checked: bool) -> Self {
        Self::new(roles::CHECKBOX)
            .with_id(id)
            .with_label(label)
            .with_value(checked)
            .with_actions(["toggle", "set_value"])
    }

    pub fn text_input(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self::new(roles::TEXT_INPUT)
            .with_id(id)
            .with_value(text.into())
            .with_actions(["set_value"])
    }

    pub fn slider(id: impl Into<String>, value: f64) -> Self {
        Self::new(roles::SLIDER)
            .with_id(id)
            .with_value(value)
            .with_actions(["set_value"])
    }

    pub fn label(text: impl Into<String>) -> Self {
        Self::new(roles::LABEL).with_label(text)
    }

    /// A named piece of app state that isn't a widget.
    pub fn value(id: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::new(roles::VALUE).with_id(id).with_value(value)
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn with_value(mut self, value: impl Into<Value>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn with_actions<S: Into<String>>(mut self, actions: impl IntoIterator<Item = S>) -> Self {
        self.actions = actions.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn with_rect(mut self, rect: [f32; 4]) -> Self {
        self.rect = Some(rect);
        self
    }

    /// Sets one entry of [`Node::attrs`].
    pub fn with_attr(mut self, name: impl Into<String>, value: impl Into<Value>) -> Self {
        self.attrs
            .get_or_insert_with(Default::default)
            .insert(name.into(), value.into());
        self
    }

    pub fn with_children(mut self, children: Vec<Node>) -> Self {
        self.children = children;
        self
    }

    pub fn matches(&self, sel: &Selector) -> bool {
        match sel {
            Selector::Id(id) => self.id.as_deref() == Some(id.as_str()),
            Selector::Label(l) => self.label.as_deref() == Some(l.as_str()),
            Selector::Role { role, name } => {
                self.role == *role
                    && name.as_ref().is_none_or(|n| {
                        self.label.as_deref() == Some(n.as_str())
                            || self.id.as_deref() == Some(n.as_str())
                    })
            }
            Selector::Node(n) => self.node_id == Some(*n),
            Selector::LabelContains(text) => self
                .label
                .as_deref()
                .is_some_and(|label| label.to_lowercase().contains(&text.to_lowercase())),
            Selector::LabelStarts(text) => self
                .label
                .as_deref()
                .is_some_and(|label| label.to_lowercase().starts_with(&text.to_lowercase())),
            // These depend on where the node sits in the tree. Use `find`.
            Selector::Within { .. } | Selector::Nth { .. } => false,
        }
    }
}

/// Every node under `roots` that `sel` names, in document order (a node comes
/// before its children). This is the one place selectors are resolved, so
/// `query`, actions, and predicates agree on what a selector means.
pub fn find<'a>(roots: &'a [Node], sel: &Selector) -> Vec<&'a Node> {
    fn walk<'a>(nodes: &'a [Node], sel: &Selector, out: &mut Vec<&'a Node>) {
        for node in nodes {
            if node.matches(sel) {
                out.push(node);
            }
            walk(&node.children, sel, out);
        }
    }
    match sel {
        Selector::Within { scope, target } => {
            let mut out: Vec<&'a Node> = Vec::new();
            for scope_node in find(roots, scope) {
                for node in find(&scope_node.children, target) {
                    // Nested scopes reach the same node twice.
                    if !out.iter().any(|seen| std::ptr::eq(*seen, node)) {
                        out.push(node);
                    }
                }
            }
            out
        }
        Selector::Nth { target, index } => find(roots, target)
            .into_iter()
            .nth(*index)
            .into_iter()
            .collect(),
        _ => {
            let mut out = Vec::new();
            walk(roots, sel, &mut out);
            out
        }
    }
}

/// A structured view of the current UI/app state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Snapshot {
    /// UI/state nodes (a tree; flat lists are trees of depth 1).
    #[serde(default)]
    pub nodes: Vec<Node>,
    /// Free-form app-specific state the agent can also reason over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl Snapshot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn node(mut self, node: Node) -> Self {
        self.nodes.push(node);
        self
    }

    pub fn nodes<I: IntoIterator<Item = Node>>(mut self, nodes: I) -> Self {
        self.nodes.extend(nodes);
        self
    }

    /// Attach serializable app state as the free-form `data` payload.
    pub fn with_data<T: Serialize>(mut self, data: &T) -> Self {
        self.data = serde_json::to_value(data).ok();
        self
    }

    /// Depth-first iteration over all nodes.
    pub fn iter(&self) -> impl Iterator<Item = &Node> {
        let mut stack: Vec<&Node> = self.nodes.iter().rev().collect();
        std::iter::from_fn(move || {
            let n = stack.pop()?;
            stack.extend(n.children.iter().rev());
            Some(n)
        })
    }

    /// All nodes matching a selector, depth-first.
    pub fn select<'a>(&'a self, sel: &'a Selector) -> impl Iterator<Item = &'a Node> + 'a {
        find(&self.nodes, sel).into_iter()
    }

    /// The unique node matching `sel`, or a structured error.
    pub fn select_unique(&self, sel: &Selector) -> Result<&Node, crate::AgentError> {
        match find(&self.nodes, sel).as_slice() {
            [] => Err(crate::AgentError::TargetNotFound(sel.to_string())),
            [one] => Ok(one),
            _ => Err(crate::AgentError::AmbiguousSelector(sel.to_string())),
        }
    }
}

/// Types that can describe themselves as snapshot nodes.
///
/// Implemented by hand or via `#[derive(Snapshot)]` from `uipilot_macros`.
pub trait ToSnapshot {
    fn to_snapshot_nodes(&self) -> Vec<Node>;

    fn to_snapshot(&self) -> Snapshot {
        Snapshot {
            nodes: self.to_snapshot_nodes(),
            data: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn labelled(role: &str, label: &str) -> Node {
        let mut node = Node::new(role);
        node.label = Some(label.to_owned());
        node
    }

    /// Two panels that each hold a `Save` button, and a status line.
    fn tree() -> Vec<Node> {
        vec![
            Node::new("group").with_id("editor").with_children(vec![
                labelled("button", "Save"),
                labelled("button", "Close"),
            ]),
            Node::new("group").with_id("results").with_children(vec![
                labelled("button", "Save"),
                Node::new("group")
                    .with_id("footer")
                    .with_children(vec![labelled("label", "Database: sales")]),
            ]),
        ]
    }

    fn sel(value: serde_json::Value) -> Selector {
        serde_json::from_value(value).expect("a selector")
    }

    fn labels(nodes: &[Node], selector: serde_json::Value) -> Vec<String> {
        find(nodes, &sel(selector))
            .into_iter()
            .map(|node| node.label.clone().unwrap_or_default())
            .collect()
    }

    #[test]
    fn partial_labels_ignore_case() {
        let nodes = tree();
        assert_eq!(
            labels(&nodes, json!({"label_contains": "SALES"})),
            ["Database: sales"]
        );
        assert_eq!(
            labels(&nodes, json!({"label_starts": "database: "})),
            ["Database: sales"]
        );
        assert!(labels(&nodes, json!({"label_starts": "sales"})).is_empty());
        // Exact matching is unchanged.
        assert!(labels(&nodes, json!({"label": "database: sales"})).is_empty());
    }

    #[test]
    fn within_searches_below_the_scope() {
        let nodes = tree();
        let scoped = json!({"within": {"scope": {"id": "results"}, "target": {"label": "Save"}}});
        let found = find(&nodes, &sel(scoped.clone()));
        assert_eq!(found.len(), 1);
        assert!(std::ptr::eq(found[0], &nodes[1].children[0]));
        // Unscoped, the same label is ambiguous.
        assert_eq!(labels(&nodes, json!({"label": "Save"})).len(), 2);
        // The scope is not its own descendant, and nested scopes don't repeat a node.
        assert!(labels(
            &nodes,
            json!({"within": {"scope": {"id": "footer"}, "target": {"id": "footer"}}})
        )
        .is_empty());
        let nested = json!({"within": {"scope": {"role": {"role": "group"}}, "target": {"label_contains": "database"}}});
        assert_eq!(labels(&nodes, nested), ["Database: sales"]);
    }

    #[test]
    fn nth_counts_from_zero_in_document_order() {
        let nodes = tree();
        let second = sel(json!({"nth": {"target": {"label": "Save"}, "index": 1}}));
        let found = find(&nodes, &second);
        assert!(std::ptr::eq(found[0], &nodes[1].children[0]));
        assert!(labels(
            &nodes,
            json!({"nth": {"target": {"label": "Save"}, "index": 2}})
        )
        .is_empty());
        // They compose: the first button inside `editor`.
        let composed = json!({"nth": {"index": 1, "target":
            {"within": {"scope": {"id": "editor"}, "target": {"role": {"role": "button"}}}}}});
        assert_eq!(labels(&nodes, composed), ["Close"]);
    }

    #[test]
    fn select_unique_uses_the_same_rules() {
        let snapshot = Snapshot::new().nodes(tree());
        assert!(matches!(
            snapshot.select_unique(&sel(json!({"label": "Save"}))),
            Err(crate::AgentError::AmbiguousSelector(_))
        ));
        let one = sel(json!({"nth": {"target": {"label": "Save"}, "index": 0}}));
        assert!(snapshot.select_unique(&one).is_ok());
        assert_eq!(one.to_string(), "match 0 of (label=Save)");
    }
}
