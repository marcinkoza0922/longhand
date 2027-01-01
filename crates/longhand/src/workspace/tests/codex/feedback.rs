//! Source feedback survives reopening and leaves the entry alone until accepted.
use super::*;
use crate::sheet::FeedbackAction;
use crate::workspace::Doc;
use longhand_core::{
    entity::Provenance,
    review::{Document, Outcome, ReviewKey, Target},
};

#[gpui::test]
fn review_is_navigation_and_empty_fields_offer_feedback_at_the_source(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton};
    let (_dir, root, workspace, cx) = setup(cx);
    let id = slug("mara-voss");
    workspace.update_in(cx, |ws, window, cx| ws.open_entity(id.clone(), true, window, cx));
    cx.run_until_parked();
    let click = |cx: &mut VisualTestContext, name: &'static str| {
        let point = cx.debug_bounds(name).unwrap().center();
        cx.simulate_click(point, Modifiers::none());
        cx.run_until_parked();
    };
    click(cx, "sheet-review-");
    for name in ["review-add-comment", "review-suggest", "review-report", "review-add", "sheet-review-aliases"] {
        assert!(cx.debug_bounds(name).is_none(), "{name}");
    }
    let point = cx.debug_bounds("field-review-aliases").unwrap().center();
    cx.simulate_mouse_down(point, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(point, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    click(cx, "menu-item-Add comment…");
    cx.simulate_input("Check aliases");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    click(cx, "sheet-review-aliases");
    workspace.update_in(cx, |ws, window, cx| {
        let Some(Doc::Entity(sheet)) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!() };
        sheet.update(cx, |sheet, cx| sheet.reveal_feedback(None, Some(0..1), window, cx));
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-alt-m");
    cx.simulate_input("Check opening");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    let rows = Project::open(&root).unwrap().review(Some(&Document::Entry(id))).0;
    assert!(rows.iter().any(|r| r.title == "Check aliases" && r.locations.first().unwrap().field.as_deref() == Some("aliases")));
    assert!(rows.iter().any(|r| r.title == "Check opening" && r.locations.first().unwrap().excerpt == "A"));
}

#[gpui::test]
fn review_entry_and_field_without_changing_ownership(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let id = slug("mara-voss");
    let before = fs::read_to_string(root.join(MARA)).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.open_entity(id.clone(), true, window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-alt-m");
    cx.simulate_input("   Check the name   ");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| {
        ws.entry_feedback(FeedbackAction::Report, Some("name".into()), window, cx);
    });
    cx.run_until_parked();
    cx.simulate_input("Name changes");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(root.join(MARA)).unwrap(), before);
    let project = Project::open(&root).unwrap();
    let rows = project.review(Some(&Document::Entry(id.clone()))).0;
    assert_eq!(
        rows.len(),
        2,
        "notice {:?} files {:?}",
        workspace.read_with(cx, |ws, _| ws.notice.clone()),
        fs::read_dir(root.join("entry-annotations")).map(|d| d.count())
    );
    assert!(rows.iter().any(|r| r.title == "Check the name"));
    assert!(
        rows.iter()
            .any(|r| r.title == "Name changes" && r.locations.first().unwrap().field.as_deref() == Some("name"))
    );
    assert_eq!(project.entity(&id).unwrap().meta().provenance, Provenance::Agent);
    workspace.update_in(cx, |ws, window, cx| {
        ws.entry_feedback(FeedbackAction::Suggest, Some("name".into()), window, cx);
    });
    cx.run_until_parked();
    let name = cx.debug_bounds("suggest-name").unwrap();
    cx.simulate_click(name.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Mara Vale");
    let button = cx.debug_bounds("prompt-ok").unwrap();
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(root.join(MARA)).unwrap(), before);
    let records = Project::open(&root).unwrap().open_record_suggestions().0;
    assert_eq!(records.len(), 1);
    assert!(records[0].proposed.contains("Mara Vale"));
}

#[gpui::test]
fn linked_issue_and_independent_field_decisions(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let id = slug("mara-voss");
    let scene = slug("untitled-scene");
    let second = slug("second");
    fs::write(root.join("manuscript/scenes/second.html"),"<html><head><template id='longhand'>id: second\ntitle: Second\n</template></head><body><p>Mara was here.</p></body></html>").unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
        ws.open_entity(id.clone(), true, window, cx);
        let issue = ws
            .project
            .report_issue(
                longhand_core::issue::IssueKind::Contradiction,
                "Which name?",
                "human",
                &Target::Field(id.clone(), "name".into()),
            )
            .unwrap();
        ws.project
            .add_issue_location(&issue, &Target::Scene(scene.clone(), 0..4), "")
            .unwrap();
        ws.project
            .add_issue_location(&issue, &Target::Scene(second.clone(), 0..4), "Another chapter")
            .unwrap();
        assert!(
            ws.project
                .add_issue_location(&issue, &Target::Field(id.clone(), "name".into()), "")
                .is_err()
        );
        let mut draft = ws.project.entity(&id).unwrap().clone();
        let mut meta = draft.meta().clone();
        meta.name = "Mara Vale".into();
        draft.set_meta(meta).unwrap();
        let suggestion = ws
            .project
            .suggest_entry(&draft, "human", "Use her full name", Some(issue.clone()))
            .unwrap();
        ws.refresh_feedback(cx);
        let row = ws
            .story_doc
            .feedback
            .rows
            .iter()
            .find(|r| r.summary.key == ReviewKey::Record(suggestion.clone()))
            .unwrap()
            .clone();
        let Some(Doc::Entity(sheet)) = ws.pane.open.as_ref().map(|o| &o.doc) else {
            panic!()
        };
        sheet.update(cx, |sheet, cx| {
            sheet.set_field_for_test("summary", Some("A new detail".into()), cx)
        });
        ws.mark_unsaved(cx);
        ws.decide_feedback(&row, true, window, cx);
    });
    cx.run_until_parked();
    let project = Project::open(&root).unwrap();
    let entry = project.entity(&id).unwrap();
    assert_eq!(
        entry.meta().name,
        "Mara Vale",
        "{:?}",
        workspace.read_with(cx, |ws, _| ws.notice.clone())
    );
    assert_eq!(entry.meta().field("summary").unwrap(), "A new detail");
    let rows = project.review(Some(&Document::Entry(id))).0;
    assert!(rows.iter().any(|r| r.outcome == Outcome::Accepted));
    assert!(
        rows.iter()
            .any(|r| r.outcome == Outcome::Open && r.locations.len() == 3)
    );
}

#[gpui::test]
fn mcp_entry_feedback_refreshes_issues_and_the_open_inspector_once(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let id = slug("mara-voss");
    workspace.update_in(cx, |ws, window, cx| ws.open_entity(id.clone(), true, window, cx));
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| ws.set_inspector_shown(true, window, cx));
    cx.run_until_parked();
    let mut server = longhand_mcp::Server::new(Project::open(&root).unwrap(), Default::default()).unwrap();
    let answer = server.handle(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call", "params":{
            "name":"add_annotation", "arguments":{"entry":id,"slot":"field","key":"name","kind":"comment","body":"Check spelling"}
        }
    })).unwrap();
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let rows = &ws.story_doc.feedback.rows;
        let row = rows.iter().find(|row| row.summary.title == "Check spelling").unwrap();
        assert_eq!(rows.iter().filter(|r| r.summary.key == row.summary.key).count(), 1);
        let inspector = ws.inspector.read(cx);
        assert_eq!(inspector.saved_feedback_rows().iter().filter(|r| r.summary.key == row.summary.key).count(), 1);
    });
    cx.simulate_keystrokes("ctrl-shift-r");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.issues().unwrap().read(cx).row().unwrap().summary.title, "Check spelling");
    });
}
