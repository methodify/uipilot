//! Converts the AccessKit tree GPUI builds into snapshot [`Node`]s.

use std::collections::HashMap;

use serde_json::Value;
use uipilot_core::{Node, roles};

use crate::g::accesskit::{self, Action, NodeId, Role, Toggled, TreeUpdate};

/// Every AccessKit action the agent can name, with its wire name.
pub(crate) const ACTIONS: &[(Action, &str)] = &[
    (Action::Click, "click"),
    (Action::Focus, "focus"),
    (Action::Blur, "blur"),
    (Action::Collapse, "collapse"),
    (Action::Expand, "expand"),
    (Action::Decrement, "decrement"),
    (Action::Increment, "increment"),
    (Action::HideTooltip, "hide_tooltip"),
    (Action::ShowTooltip, "show_tooltip"),
    (Action::ReplaceSelectedText, "replace_selected_text"),
    (Action::ScrollDown, "scroll_down"),
    (Action::ScrollLeft, "scroll_left"),
    (Action::ScrollRight, "scroll_right"),
    (Action::ScrollUp, "scroll_up"),
    (Action::ScrollIntoView, "scroll_into_view"),
    (Action::SetValue, "set_value"),
    (Action::ShowContextMenu, "show_context_menu"),
];

/// The AccessKit action with this wire name.
pub(crate) fn action_named(name: &str) -> Option<Action> {
    ACTIONS
        .iter()
        .find(|(_, wire)| *wire == name)
        .map(|(action, _)| *action)
}

/// The snapshot role for an AccessKit role. Matches `uipilot_egui`, so one
/// selector works against either toolkit.
pub(crate) fn role_name(role: Role) -> String {
    match role {
        Role::Button => roles::BUTTON.to_owned(),
        Role::CheckBox => roles::CHECKBOX.to_owned(),
        Role::TextInput | Role::MultilineTextInput => roles::TEXT_INPUT.to_owned(),
        Role::Slider => roles::SLIDER.to_owned(),
        Role::Label => roles::LABEL.to_owned(),
        Role::Window => roles::WINDOW.to_owned(),
        other => format!("{other:?}").to_lowercase(),
    }
}

/// Roles whose accessible name comes from their text content when they have
/// no label of their own, as in ARIA.
fn named_from_content(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::Link
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::Tab
            | Role::ListItem
            | Role::ListBoxOption
            | Role::TreeItem
            | Role::Cell
            | Role::GridCell
            | Role::ColumnHeader
            | Role::RowHeader
            | Role::Heading
    )
}

/// The children of the tree's root as snapshot nodes, nested as in the tree.
/// Rects are in logical pixels relative to the window.
pub(crate) fn convert(update: &TreeUpdate, scale_factor: f32) -> Vec<Node> {
    let nodes: HashMap<NodeId, &accesskit::Node> =
        update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let Some(root) = update.tree.as_ref().map(|tree| tree.root) else {
        return Vec::new();
    };
    let Some(root_node) = nodes.get(&root) else {
        return Vec::new();
    };
    let cx = Convert {
        nodes: &nodes,
        focus: update.focus,
        scale: if scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        },
    };
    root_node
        .children()
        .iter()
        .filter_map(|child| cx.node(*child, 0))
        .collect()
}

struct Convert<'a> {
    nodes: &'a HashMap<NodeId, &'a accesskit::Node>,
    focus: NodeId,
    scale: f32,
}

impl Convert<'_> {
    fn node(&self, id: NodeId, depth: usize) -> Option<Node> {
        // A cycle would be a GPUI bug; the depth limit keeps it from hanging the agent.
        if depth > 512 {
            return None;
        }
        let src = self.nodes.get(&id)?;
        let role = src.role();
        let mut node = Node::new(role_name(role));
        node.node_id = Some(id.0);
        node.id = src.author_id().map(str::to_owned);
        node.label = src.label().map(str::to_owned);
        node.enabled = !src.is_disabled();
        node.focused = self.focus == id;
        node.rect = src.bounds().map(|rect| {
            [
                rect.x0 as f32 / self.scale,
                rect.y0 as f32 / self.scale,
                rect.x1 as f32 / self.scale,
                rect.y1 as f32 / self.scale,
            ]
        });
        node.actions = ACTIONS
            .iter()
            .filter(|(action, _)| src.supports_action(*action))
            .map(|(_, name)| (*name).to_owned())
            .collect();

        node.value = match (src.toggled(), src.numeric_value(), src.value()) {
            (Some(Toggled::True), _, _) => Some(Value::Bool(true)),
            (Some(Toggled::False), _, _) => Some(Value::Bool(false)),
            (Some(Toggled::Mixed), _, _) => Some(Value::String("mixed".into())),
            (None, Some(number), _) => Some(Value::from(number)),
            (None, None, Some(text)) => Some(Value::String(text.to_owned())),
            (None, None, None) => None,
        };
        // GPUI text elements carry their text in `value`. Mirror it into `label`
        // so `Selector::Label` finds them, as `uipilot_egui` does.
        if role == Role::Label && node.label.is_none() {
            node.label = src.value().map(str::to_owned);
        }

        if let Some(expanded) = src.is_expanded() {
            node = node.with_attr("expanded", expanded);
        }
        if let Some(selected) = src.is_selected() {
            node = node.with_attr("selected", selected);
        }
        if let Some(description) = src.description() {
            node = node.with_attr("description", description);
        }
        if let Some(placeholder) = src.placeholder() {
            node = node.with_attr("placeholder", placeholder);
        }
        if let Some(shortcut) = src.keyboard_shortcut() {
            node = node.with_attr("keyboard_shortcut", shortcut);
        }
        if let Some(level) = src.level() {
            node = node.with_attr("level", level as u64);
        }
        if let Some(min) = src.min_numeric_value() {
            node = node.with_attr("min", min);
        }
        if let Some(max) = src.max_numeric_value() {
            node = node.with_attr("max", max);
        }

        node.children = src
            .children()
            .iter()
            .filter_map(|child| self.node(*child, depth + 1))
            .collect();

        if node.label.is_none() && named_from_content(role) {
            let mut parts = Vec::new();
            collect_text(&node.children, &mut parts);
            if !parts.is_empty() {
                node.label = Some(parts.join(" "));
            }
        }
        // A text child that only repeats its parent's label would make
        // `Selector::Label` ambiguous, so it is left out.
        if let Some(label) = node.label.clone() {
            node.children.retain(|child| {
                !(child.role == roles::LABEL
                    && child.id.is_none()
                    && child.children.is_empty()
                    && child.label.as_deref() == Some(label.as_str()))
            });
        }
        Some(node)
    }
}

fn collect_text(nodes: &[Node], out: &mut Vec<String>) {
    for node in nodes {
        if node.role == roles::LABEL
            && let Some(label) = &node.label
        {
            out.push(label.clone());
        }
        collect_text(&node.children, out);
    }
}
