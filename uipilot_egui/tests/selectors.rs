//! Selectors that match part of a label, search inside a node, or take the
//! nth match, through `query`, `invoke`, `set_value`, and `wait_for`.

use serde_json::json;
use uipilot_egui::{AgentApp, AgentError, Command, Predicate, ResponseBody, Selector, TestHarness};

#[derive(Default)]
struct Rows {
    deleted: Vec<usize>,
    note: String,
    status: String,
}

impl AgentApp for Rows {}

fn harness() -> TestHarness<'static, Rows> {
    TestHarness::new(Rows::default(), |app, ui| {
        for row in 1..=3 {
            let id = format!("delete_{row}");
            let label = format!("Delete row {row}");
            if uipilot_egui::widgets::button(ui, &id, &label).clicked() {
                app.deleted.push(row);
                app.status = format!("Deleted row {row} of 3");
            }
        }
        uipilot_egui::widgets::text_edit_singleline(ui, "note", &mut app.note);
        ui.label(app.status.clone());
        uipilot_egui::widgets::expose(ui.ctx(), "deleted", json!(app.deleted));
    })
}

fn sel(value: serde_json::Value) -> Selector {
    serde_json::from_value(value).unwrap()
}

fn click(h: &mut TestHarness<'static, Rows>, target: Selector) -> Result<ResponseBody, AgentError> {
    h.send(Command::Invoke {
        action: "click".into(),
        target: Some(target),
        args: None,
        quiet: true,
    })
}

#[test]
fn query_matches_part_of_a_label() {
    let mut h = harness();
    let ResponseBody::Nodes(nodes) = h
        .send(Command::Query {
            target: sel(json!({"label_starts": "delete row"})),
        })
        .unwrap()
    else {
        panic!()
    };
    // The accessibility tree repeats each button; the registered ones carry ids.
    let registered = nodes.iter().filter(|node| node.id.is_some()).count();
    assert_eq!(registered, 3);
    let ResponseBody::Nodes(nodes) = h
        .send(Command::Query {
            target: sel(json!({"label_contains": "ROW 2"})),
        })
        .unwrap()
    else {
        panic!()
    };
    assert!(nodes
        .iter()
        .any(|node| node.id.as_deref() == Some("delete_2")));
    assert!(nodes
        .iter()
        .all(|node| node.label.as_deref() == Some("Delete row 2")));
}

#[test]
fn invoke_takes_partial_and_nth_selectors() {
    let mut h = harness();
    // Three buttons start with the text, so the bare selector is ambiguous.
    let ambiguous = click(&mut h, sel(json!({"label_starts": "Delete row"})));
    assert!(matches!(ambiguous, Err(AgentError::AmbiguousSelector(_))));

    click(
        &mut h,
        sel(json!({"nth": {"target": {"label_starts": "Delete row"}, "index": 2}})),
    )
    .unwrap();
    click(&mut h, sel(json!({"label_contains": "row 1"}))).unwrap();
    assert_eq!(h.app().deleted, [3, 1]);

    let missing = click(
        &mut h,
        sel(json!({"nth": {"target": {"label_starts": "Delete row"}, "index": 9}})),
    );
    assert!(matches!(missing, Err(AgentError::TargetNotFound(_))));
}

#[test]
fn set_value_and_wait_for_take_them_too() {
    let mut h = harness();
    h.send(Command::SetValue {
        target: sel(json!({"nth": {"target": {"role": {"role": "text_input"}}, "index": 0}})),
        value: json!("hello"),
        quiet: true,
    })
    .unwrap();
    assert_eq!(h.app().note, "hello");

    click(&mut h, sel(json!({"label": "Delete row 2"}))).unwrap();
    h.send(Command::WaitFor {
        predicate: Predicate::Exists(sel(json!({"label_contains": "deleted row 2"}))),
        timeout_ms: 500,
        quiet: true,
    })
    .expect("the status line is found by part of its text");
}
