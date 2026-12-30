//! Keyboard commands act on the visible Issues selection and scope.

use super::{ReviewKey, reveal, rows, run, selected, setup, slug};
use gpui::TestAppContext;

#[gpui::test]
fn resolve_comment_uses_the_selected_feedback(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    run(cx, "ctrl-shift-r");
    let key = ReviewKey::Scene(slug("harbour"), "c2".into());
    reveal(&workspace, cx, key.clone());
    assert_eq!(selected(&workspace, cx).summary.key, key);
    run(cx, "ctrl-shift-p");
    cx.simulate_input("resolve comment");
    cx.run_until_parked();
    assert_eq!(crate::picker::testing::rows(cx)[0], "Resolve comment");
    run(cx, "enter");
    assert_eq!(rows(&workspace, cx).len(), 4);
    reveal(&workspace, cx, key);
    assert_eq!(selected(&workspace, cx).summary.outcome, super::Outcome::Resolved);
}

#[gpui::test]
fn enter_on_resolve_runs_the_button_instead_of_opening_the_passage(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    run(cx, "ctrl-shift-r");
    let key = ReviewKey::Scene(slug("harbour"), "c2".into());
    reveal(&workspace, cx, key.clone());
    // From the detail pane, pass Jump to, Open to the side and Reply.
    run(cx, "tab tab tab tab");
    run(cx, "enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.issues().is_some()));
    assert_eq!(rows(&workspace, cx).len(), 4);
    reveal(&workspace, cx, key);
    assert_eq!(selected(&workspace, cx).summary.outcome, super::Outcome::Resolved);
}

#[gpui::test]
fn project_issues_and_clear_filters_leave_document_checks(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    for key in ["shift-f", "ctrl-shift-r"] {
        run(cx, "ctrl-shift-d");
        run(cx, key);
        workspace.read_with(cx, |ws, cx| {
            assert!(ws.issues().unwrap().read(cx).shows_open_project_issues(cx))
        });
        run(cx, "alt-left");
    }
}
