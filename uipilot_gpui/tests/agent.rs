//! End-to-end tests: a headless GPUI app driven through the command queue.

#[path = "../examples/demo/view.rs"]
mod view;

#[path = "support/pointer_view.rs"]
mod pointer_view;

use serde_json::{Value, json};
use uipilot_gpui::gpui::{App, AppContext as _, WindowOptions};
use uipilot_gpui::test::{Driver, run};
use uipilot_gpui::{AgentError, Command, Config, Predicate, ResponseBody, Selector};

/// Hidden windows: off Linux the tests run on the real platform.
fn hidden() -> WindowOptions {
    WindowOptions {
        show: false,
        focus: false,
        ..Default::default()
    }
}

fn id(id: &str) -> Selector {
    Selector::Id(id.into())
}

/// Runs `body` against the demo with its view attached as the `AgentApp`.
fn demo(cfg: Config, body: impl AsyncFnOnce(Driver, &mut uipilot_gpui::gpui::AsyncApp) + 'static) {
    run(
        cfg,
        |_cx: &mut App| (),
        async move |agent, cx| {
            let window = cx
                .open_window(hidden(), |_, cx| cx.new(view::Demo::new))
                .await
                .expect("window opens");
            cx.update(|cx| {
                let demo = window.entity(cx).expect("view exists");
                uipilot_gpui::test::attach_app(demo, cx);
            });
            body(agent, cx).await;
        },
    );
}

async fn label(agent: &Driver, name: &str) -> Option<String> {
    agent.query(id(name)).await.first()?.label.clone()
}

fn snapshot_describes_the_window() {
    demo(Config::default(), async |agent, _| {
        let snapshot = agent.snapshot().await;
        let window = &snapshot.nodes[0];
        assert_eq!(window.role, "window");
        assert!(window.id.as_deref().unwrap().starts_with("window:"));

        let button = snapshot.select_unique(&id("increment")).unwrap();
        assert_eq!(button.role, "button");
        assert_eq!(button.label.as_deref(), Some("Increment"));
        assert!(button.actions.iter().any(|a| a == "click"));
        assert!(button.node_id.is_some());
        let [x0, y0, x1, y1] = button.rect.expect("bounds");
        assert!(x1 > x0 && y1 > y0);

        // The app's own node and data ride along.
        assert_eq!(
            snapshot.select_unique(&id("clicks")).unwrap().value,
            Some(json!(0))
        );
        assert_eq!(snapshot.data.unwrap()["count"], json!(0));
    });
}

fn click_by_id_label_role_and_node() {
    demo(Config::default(), async |agent, _| {
        agent.click(id("increment")).await.unwrap();
        assert_eq!(label(&agent, "count").await.as_deref(), Some("Count: 1"));

        agent
            .click(Selector::Label("Increment".into()))
            .await
            .unwrap();
        agent
            .click(Selector::Role {
                role: "button".into(),
                name: Some("Increment".into()),
            })
            .await
            .unwrap();
        let node = agent.query(id("increment")).await[0].node_id.unwrap();
        agent.click(Selector::Node(node)).await.unwrap();
        assert_eq!(label(&agent, "count").await.as_deref(), Some("Count: 4"));
    });
}

fn invoke_returns_a_settled_snapshot() {
    demo(Config::default(), async |agent, _| {
        let reply = agent
            .request(Command::Invoke {
                target: Some(id("increment")),
                action: "click".into(),
                args: None,
                quiet: false,
            })
            .await
            .unwrap();
        let ResponseBody::Invoked { snapshot, .. } = reply else {
            panic!("unexpected reply");
        };
        let snapshot = snapshot.expect("snapshot attached");
        assert_eq!(
            snapshot
                .select_unique(&id("count"))
                .unwrap()
                .label
                .as_deref(),
            Some("Count: 1")
        );

        let reply = agent
            .request(Command::Invoke {
                target: Some(id("increment")),
                action: "click".into(),
                args: None,
                quiet: true,
            })
            .await
            .unwrap();
        assert!(matches!(
            reply,
            ResponseBody::Invoked { snapshot: None, .. }
        ));
    });
}

fn app_dispatch_comes_first() {
    demo(Config::default(), async |agent, _| {
        let result = agent
            .invoke(None, "add", Some(json!({ "amount": 5 })))
            .await
            .unwrap();
        assert_eq!(result, Some(json!(5)));
        assert_eq!(label(&agent, "count").await.as_deref(), Some("Count: 5"));

        let error = agent.invoke(None, "add", Some(json!({}))).await;
        assert!(matches!(error, Err(AgentError::BadArgs(_))));
        let error = agent.invoke(None, "no_such_verb", None).await;
        assert!(matches!(error, Err(AgentError::UnknownAction(_))));
    });
}

fn set_value_on_toggle_slider_and_text() {
    demo(Config::default(), async |agent, _| {
        // A toggle: clicked only when the state differs.
        agent.set_value(id("dark"), true).await.unwrap();
        assert_eq!(agent.query(id("dark")).await[0].value, Some(json!(true)));
        agent.set_value(id("dark"), true).await.unwrap();
        assert_eq!(agent.query(id("dark")).await[0].value, Some(json!(true)));

        // A slider with its own SetValue listener.
        agent.set_value(id("volume"), 8.5).await.unwrap();
        assert_eq!(agent.query(id("volume")).await[0].value, Some(json!(8.5)));

        // A text input, through GPUI's input handler.
        agent.set_value(id("name"), "Ada").await.unwrap();
        assert_eq!(agent.query(id("name")).await[0].value, Some(json!("Ada")));
        assert_eq!(
            label(&agent, "greeting").await.as_deref(),
            Some("Hello, Ada")
        );
        // Setting again replaces the text; it does not append.
        agent.set_value(id("name"), "Grace Höpper").await.unwrap();
        assert_eq!(
            label(&agent, "greeting").await.as_deref(),
            Some("Hello, Grace Höpper")
        );
    });
}

fn typing_and_keys_reach_the_focused_input() {
    demo(Config::default(), async |agent, _| {
        agent.invoke(Some(id("name")), "focus", None).await.unwrap();
        agent
            .invoke(None, "type", Some(json!({ "text": "abc" })))
            .await
            .unwrap();
        assert_eq!(agent.query(id("name")).await[0].value, Some(json!("abc")));
        assert!(agent.query(id("name")).await[0].focused);
    });
}

fn wait_for_sees_events_and_times_out() {
    demo(Config::default(), async |agent, _| {
        agent.click(id("increment")).await.unwrap();
        agent.invoke(None, "reset", None).await.unwrap();
        agent
            .wait_for(Predicate::Exists(Selector::Label("reset".into())), 2000)
            .await
            .unwrap();
        agent
            .wait_for(
                Predicate::DataEq {
                    pointer: "/count".into(),
                    value: json!(0),
                },
                2000,
            )
            .await
            .unwrap();

        let error = agent.wait_for(Predicate::Exists(id("never")), 150).await;
        assert!(matches!(error, Err(AgentError::Timeout(_))));
    });
}

fn errors_are_structured() {
    demo(Config::default(), async |agent, _| {
        let error = agent.click(id("missing")).await;
        assert!(matches!(error, Err(AgentError::TargetNotFound(_))));
        let error = agent
            .click(Selector::Role {
                role: "button".into(),
                name: None,
            })
            .await;
        assert!(matches!(error, Err(AgentError::AmbiguousSelector(_))));
        let error = agent.invoke(Some(id("count")), "increment", None).await;
        assert!(matches!(error, Err(AgentError::NotSupported(_))));
        let error = agent.invoke(Some(id("count")), "bogus", None).await;
        assert!(matches!(error, Err(AgentError::UnknownAction(_))));
    });
}

fn read_only_rejects_actuation() {
    let cfg = Config {
        read_only: true,
        ..Default::default()
    };
    demo(cfg, async |agent, _| {
        assert!(matches!(
            agent.click(id("increment")).await,
            Err(AgentError::ReadOnly)
        ));
        assert!(matches!(
            agent.set_value(id("dark"), true).await,
            Err(AgentError::ReadOnly)
        ));
        // Reading still works.
        assert_eq!(label(&agent, "count").await.as_deref(), Some("Count: 0"));
    });
}

fn several_windows_are_addressed_by_target() {
    run(
        Config::default(),
        |_cx: &mut App| (),
        async |agent, cx| {
            for _ in 0..2 {
                cx.open_window(hidden(), |_, cx| cx.new(view::Demo::new))
                    .await
                    .expect("window opens");
            }
            let snapshot = agent.snapshot().await;
            let windows: Vec<_> = snapshot
                .nodes
                .iter()
                .filter(|node| node.role == "window")
                .collect();
            assert_eq!(windows.len(), 2);
            let second = windows[1].id.clone().unwrap();

            let listed = agent.invoke(None, "windows", None).await.unwrap().unwrap();
            assert_eq!(listed.as_array().unwrap().len(), 2);

            // Both windows hold an `increment` button, so target one of them.
            agent
                .invoke(None, "target_window", Some(json!({ "id": second })))
                .await
                .unwrap();
            agent.click(id("increment")).await.unwrap();

            let snapshot = agent.snapshot().await;
            let counts: Vec<_> = snapshot
                .select(&id("count"))
                .map(|node| node.label.clone().unwrap())
                .collect();
            assert_eq!(counts, ["Count: 0", "Count: 1"]);

            let error = agent
                .invoke(None, "target_window", Some(json!({ "id": "window:none" })))
                .await;
            assert!(matches!(error, Err(AgentError::TargetNotFound(_))));
        },
    );
}

fn windows_report_their_titles() {
    use uipilot_gpui::gpui::TitlebarOptions;
    run(
        Config::default(),
        |_cx: &mut App| (),
        async |agent, cx| {
            let mut handles = Vec::new();
            for title in ["Editor", "Results"] {
                let options = WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some(title.into()),
                        ..Default::default()
                    }),
                    ..hidden()
                };
                handles.push(
                    cx.open_window(options, |_, cx| cx.new(view::Demo::new))
                        .await
                        .expect("window opens"),
                );
            }
            let titles = async |agent: &Driver| -> Vec<Value> {
                let listed = agent.invoke(None, "windows", None).await.unwrap().unwrap();
                listed
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|window| window["title"].clone())
                    .collect()
            };
            assert_eq!(titles(&agent).await, [json!("Editor"), json!("Results")]);

            // A window can be targeted by its title.
            agent
                .invoke(None, "target_window", Some(json!({ "title": "Results" })))
                .await
                .unwrap();
            agent.click(id("increment")).await.unwrap();
            let snapshot = agent.snapshot().await;
            let counts: Vec<_> = snapshot
                .select(&id("count"))
                .map(|node| node.label.clone().unwrap())
                .collect();
            assert_eq!(counts, ["Count: 0", "Count: 1"]);
            let missing = agent
                .invoke(None, "target_window", Some(json!({ "title": "Nope" })))
                .await;
            assert!(matches!(missing, Err(AgentError::TargetNotFound(_))));

            // A later `set_title` shows up too.
            handles[0]
                .update(cx, |_, window, _| window.set_window_title("Editor 2"))
                .unwrap();
            assert_eq!(titles(&agent).await, [json!("Editor 2"), json!("Results")]);
        },
    );
}

fn selectors_match_part_of_a_label_and_inside_a_window() {
    let sel = |value: Value| -> Selector { serde_json::from_value(value).unwrap() };
    run(
        Config::default(),
        |_cx: &mut App| (),
        async move |agent, cx| {
            for _ in 0..2 {
                cx.open_window(hidden(), |_, cx| cx.new(view::Demo::new))
                    .await
                    .expect("window opens");
            }
            let snapshot = agent.snapshot().await;
            let second = snapshot
                .nodes
                .iter()
                .filter(|node| node.role == "window")
                .nth(1)
                .and_then(|node| node.id.clone())
                .unwrap();

            // Part of a label, ignoring case. Both windows hold a count.
            assert_eq!(
                agent
                    .query(sel(json!({"label_starts": "count:"})))
                    .await
                    .len(),
                2
            );
            assert_eq!(
                agent
                    .query(sel(json!({"label_contains": "CREMENT"})))
                    .await
                    .len(),
                2
            );

            // `within` a window, with no `target_window` call.
            let in_second =
                json!({"within": {"scope": {"id": second}, "target": {"id": "increment"}}});
            agent.click(sel(in_second)).await.unwrap();
            // `nth` picks the first window's button.
            let first = json!({"nth": {"target": {"label": "Increment"}, "index": 0}});
            agent.click(sel(first.clone())).await.unwrap();
            agent.click(sel(first)).await.unwrap();

            let snapshot = agent.snapshot().await;
            let counts: Vec<_> = snapshot
                .select(&id("count"))
                .map(|node| node.label.clone().unwrap())
                .collect();
            assert_eq!(counts, ["Count: 2", "Count: 1"]);

            agent
                .wait_for(
                    Predicate::Exists(sel(json!({"within": {"scope": {"id": second}, "target": {"label_contains": "count: 1"}}}))),
                    500,
                )
                .await
                .unwrap();
        },
    );
}

/// Runs `body` against the pointer view.
fn pointer(body: impl AsyncFnOnce(Driver) + 'static) {
    run(
        Config::default(),
        |_cx: &mut App| (),
        async move |agent, cx| {
            cx.open_window(hidden(), |_, cx| cx.new(pointer_view::Pointer::new))
                .await
                .expect("window opens");
            body(agent).await;
        },
    );
}

fn clicks_carry_modifier_keys() {
    pointer(async |agent| {
        agent.click(id("pick")).await.unwrap();
        assert_eq!(
            label(&agent, "picked").await.as_deref(),
            Some("Picked: plain")
        );

        let args = json!({ "modifiers": ["shift", "ctrl"] });
        agent
            .invoke(Some(id("pick")), "click", Some(args))
            .await
            .unwrap();
        assert_eq!(
            label(&agent, "picked").await.as_deref(),
            Some("Picked: ctrl+shift")
        );

        let bad = agent
            .invoke(
                Some(id("pick")),
                "click",
                Some(json!({ "modifiers": ["hyper"] })),
            )
            .await;
        assert!(matches!(bad, Err(AgentError::BadArgs(_))));
    });
}

fn a_mouse_click_respects_what_covers_the_element() {
    pointer(async |agent| {
        // A mouse click lands on the cover, as a person's would.
        agent
            .invoke(Some(id("covered")), "mouse_click", None)
            .await
            .unwrap();
        assert_eq!(
            label(&agent, "covered_clicks").await.as_deref(),
            Some("Covered clicks: 0")
        );
        // An uncovered element takes it.
        agent
            .invoke(Some(id("pick")), "mouse_click", None)
            .await
            .unwrap();
        assert_eq!(
            label(&agent, "picked").await.as_deref(),
            Some("Picked: plain")
        );
    });
}

fn drag_moves_an_element_onto_a_drop_target() {
    pointer(async |agent| {
        let args = json!({ "to": { "id": "bin" } });
        agent
            .invoke(Some(id("chip")), "drag", Some(args))
            .await
            .unwrap();
        assert_eq!(
            label(&agent, "binned").await.as_deref(),
            Some("Binned: true")
        );

        let missing = agent.invoke(Some(id("chip")), "drag", None).await;
        assert!(matches!(missing, Err(AgentError::BadArgs(_))));
    });
}

fn files_drop_onto_an_element() {
    pointer(async |agent| {
        let args = json!({ "paths": ["/tmp/a.sql", "/tmp/b.sql"] });
        agent
            .invoke(Some(id("files")), "drop_files", Some(args))
            .await
            .unwrap();
        assert_eq!(
            label(&agent, "dropped").await.as_deref(),
            Some("Dropped: /tmp/a.sql, /tmp/b.sql")
        );
        // One bad entry fails the whole drop.
        let bad = json!({ "paths": ["/tmp/a.sql", 5] });
        let bad = agent
            .invoke(Some(id("files")), "drop_files", Some(bad))
            .await;
        assert!(matches!(bad, Err(AgentError::BadArgs(_))));
    });
}

#[cfg(unix)]
fn a_socket_client_drives_the_app() {
    let path = std::env::temp_dir().join(format!("uipilot_gpui_test_{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let cfg = Config {
        transport: uipilot_gpui::Transport::UnixSocket(path.clone()),
        auth: uipilot_gpui::Auth::Token("secret".into()),
        ..Default::default()
    };
    demo(cfg, async move |_agent, _| {
        // The client blocks, so it runs on its own thread, as an external tool would.
        let (done_tx, done_rx) = flume::bounded(1);
        std::thread::spawn(move || {
            let mut client = uipilot_gpui::client::connect_uds(&path, Some("secret")).unwrap();
            client
                .request(Command::Invoke {
                    target: Some(id("increment")),
                    action: "click".into(),
                    args: None,
                    quiet: true,
                })
                .unwrap()
                .unwrap();
            let reply = client.request(Command::Query {
                target: id("count"),
            });
            let _ = done_tx.send(reply);
        });
        let reply = done_rx.recv_async().await.unwrap().unwrap();
        let Ok(ResponseBody::Nodes(nodes)) = reply else {
            panic!("unexpected reply");
        };
        assert_eq!(nodes[0].label.as_deref(), Some("Count: 1"));
    });
}

uipilot_gpui::test_main! {
    snapshot_describes_the_window,
    click_by_id_label_role_and_node,
    invoke_returns_a_settled_snapshot,
    app_dispatch_comes_first,
    set_value_on_toggle_slider_and_text,
    typing_and_keys_reach_the_focused_input,
    wait_for_sees_events_and_times_out,
    errors_are_structured,
    read_only_rejects_actuation,
    several_windows_are_addressed_by_target,
    windows_report_their_titles,
    selectors_match_part_of_a_label_and_inside_a_window,
    clicks_carry_modifier_keys,
    a_mouse_click_respects_what_covers_the_element,
    drag_moves_an_element_onto_a_drop_target,
    files_drop_onto_an_element,
    #[cfg(unix)]
    a_socket_client_drives_the_app,
}
