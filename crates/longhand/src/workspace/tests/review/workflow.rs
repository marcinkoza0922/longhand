//! A writer and an independent agent handle work on the same issue.
use super::*;
use crate::workspace::Doc;
use longhand_core::review::Target as Location;
use serde_json::json;

#[gpui::test]
fn scene_issue_with_agent_reply_and_a_sibling_pane_edit(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    let entry = slug("mara-voss");
    let issue = slug("mara-changes-roles");
    let key = ReviewKey::Issue(issue.clone());
    let first = slug("untitled-scene");
    let second = slug("harbour");
    let before = Project::open(&root).unwrap().review(None).0;
    let open = before.iter().filter(|row| row.outcome == Outcome::Open).count();
    select(&ws, 0..4, cx);
    cx.dispatch_action(crate::workspace::NewFinding);
    run(cx, "enter");
    cx.run_until_parked();
    cx.simulate_input("Mara changes roles");
    run(cx, "ctrl-enter");
    ws.update_in(cx, |ws, window, cx| {
        let record = ws.project.issue(&issue).unwrap().issue();
        assert_eq!(record.passages.first().unwrap().scene, first);
        ws.link_location(issue.clone(), Location::Scene(second.clone(), 0..8), window, cx);
    });
    cx.run_until_parked();
    run(cx, "ctrl-enter");
    ws.update_in(cx, |ws, window, cx| {
        ws.link_location(issue.clone(), Location::Field(entry.clone(), "role".into()), window, cx);
    });
    cx.run_until_parked();
    run(cx, "ctrl-enter");
    let mut agent = longhand_mcp::Server::new(Project::open(&root).unwrap(), Default::default()).unwrap();
    for (name, arguments) in [
        ("reply_to_issue", json!({"id":issue,"body":"Compare the harbour scene."})),
        ("suggest_entry_change", json!({"entry":entry,"fields":{"role":"rival"},"issue":issue,"reason":"She opposes the crew."})),
    ] {
        let answer = agent.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":arguments}})).unwrap();
        assert_eq!(answer["result"]["isError"], false, "{answer}");
    }
    ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    run(cx, "ctrl-shift-r");
    reveal(&ws, cx, key.clone());
    let row = selected(&ws, cx);
    assert_eq!(row.summary.locations.len(), 3);
    let page = ws.read_with(cx, |ws, _| ws.issues().unwrap());
    page.update(cx, |page, cx| page.choose_location(2, cx));
    cx.run_until_parked();
    page.read_with(cx, |page, _| {
        let preview = page.source_preview().unwrap();
        assert_eq!(preview.text, "ally");
        assert!(!preview.recorded);
    });
    ws.update(cx, |ws, cx| ws.refresh_feedback(cx));
    cx.run_until_parked();
    page.read_with(cx, |page, _| assert_eq!(page.source_preview().unwrap().text, "ally"));
    let suggestion = ws.read_with(cx, |ws, _| {
        let model = &ws.story_doc.feedback;
        assert_eq!(model.open_count(), open + 2);
        model.rows.iter().find(|r| r.summary.issue.as_ref() == Some(&issue)).unwrap().summary.key.clone()
    });
    reveal(&ws, cx, suggestion.clone());
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(crate::binder::BinderRef::Entity(entry.clone()), window, cx));
    cx.run_until_parked();
    ws.update(cx, |ws, cx| {
        let Some(Doc::Entity(sheet)) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!() };
        sheet.update(cx, |sheet, cx| sheet.set_field_for_test("summary", Some("A new detail".into()), cx));
        ws.mark_unsaved(cx);
    });
    run(cx, "ctrl-shift-r");
    assert_eq!(selected(&ws, cx).summary.key, suggestion);
    run(cx, "ctrl-alt-a");
    reveal(&ws, cx, key.clone());
    ws.update_in(cx, |ws, window, cx| ws.decide_feedback(&row, true, window, cx));
    cx.run_until_parked();
    let p = Project::open(&root).unwrap();
    let meta = p.entity(&entry).unwrap().meta();
    assert_eq!(meta.field("summary"), Some(json!("A new detail")));
    assert_eq!(meta.field("role"), Some(json!("rival")));
    let record = p.issue(&issue).unwrap().issue();
    assert_eq!(record.replies.len(), 1);
    assert!(record.replies.first().unwrap().author.starts_with("agent:"));
    let rows = p.review(None).0;
    assert_eq!(rows.iter().filter(|r| r.outcome == Outcome::Open).count(), open);
    assert!(rows.iter().any(|r| r.key == key && r.outcome == Outcome::Resolved && r.locations.len() == 3));
    assert!(rows.iter().any(|r| r.key == suggestion && r.outcome == Outcome::Accepted && r.issue == Some(issue.clone())));
}

#[gpui::test]
fn a_replaced_suggestion_requires_a_new_comparison(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    run(cx, "ctrl-shift-r end");
    propose(&root, "p-1a2b", &PROPOSED.replace("Grey eyes.", "Blue eyes."));
    run(cx, "ctrl-alt-a");
    assert_eq!(fs::read_to_string(root.join(MARA)).unwrap(), MARA_TEXT);
    assert!(Project::open(&root).unwrap().open_record_suggestion("p-1a2b").is_ok());
    assert!(notice(&workspace, cx).unwrap().contains("Review it again"));
}
