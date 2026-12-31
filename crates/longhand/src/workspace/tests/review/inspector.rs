//! Review navigation keeps the editor selection and follows decisions.
use super::*;
use gpui::Modifiers;

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    redraw(cx);
    let point = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} not drawn"))
        .center();
    cx.simulate_click(point, Modifiers::none());
    redraw(cx);
}

#[gpui::test]
fn read_only_issues_disable_acceptance(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    run(cx, "ctrl-shift-r");
    let key = ReviewKey::Scene(slug("harbour"), "s2".into());
    reveal(&workspace, cx, key.clone());
    workspace.update(cx, |ws, cx| {
        let mut model = ws.story_doc.feedback.as_ref().clone();
        model.readonly = true;
        ws.issues().unwrap().update(cx, |page, cx| page.update_model(Rc::new(model), cx));
    });
    cx.run_until_parked();
    click(cx, "proposal-accept");
    assert_eq!(selected(&workspace, cx).summary.key, key);
    assert!(Project::open(&root).unwrap().review(None).0.iter()
        .any(|row| row.key == key && row.outcome == Outcome::Open));
}

#[gpui::test]
fn hovering_review_previews_the_passage_without_moving_the_cursor(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update_in(cx, |ws, window, cx| ws.set_inspector_shown(true, window, cx));
    click(cx, "inspector-tab-review");
    let before = cursor(&workspace, cx);
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let color = crate::theme::document::theme(cx).primary.opacity(0.32);
            window.painted_quads().into_iter().filter(|q| q.background.as_solid() == Some(color)).count()
        })
    };
    let resting = painted(cx);
    let highlights = |cx: &mut VisualTestContext| {
        workspace.update_in(cx, |ws, _, cx| ws.prose_editor(cx).unwrap().read(cx).review_highlights(cx))
    };
    for (row, range) in [("annotation-h1", 5..11), ("annotation-w1", 15..23)] {
        let point = cx.debug_bounds(row).unwrap().center();
        cx.simulate_mouse_move(point, None, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(highlights(cx), vec![range]);
        assert!(painted(cx) > resting, "hover must paint over the existing background of {row}");
        assert_eq!(cursor(&workspace, cx), before);
        assert!(cx.debug_bounds("review-detail").is_none());
    }
    cx.simulate_mouse_move(gpui::point(gpui::px(1.), gpui::px(1.)), None, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(painted(cx), resting);
    assert!(highlights(cx).is_empty());
}

#[gpui::test]
fn selecting_feedback_jumps_once_and_keeps_the_detail_open(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update_in(cx, |ws, window, cx| ws.set_inspector_shown(true, window, cx));
    click(cx, "inspector-tab-review");
    click(cx, "annotation-h1");
    assert_eq!(cursor(&workspace, cx).0, 5);
    assert!(cx.debug_bounds("review-detail").is_some());
    assert!(cx.debug_bounds("annotation-card").is_none());
    // The expanded row's bounds include the detail below the toggle.
    let bounds = cx.debug_bounds("annotation-h1").unwrap();
    cx.simulate_click(gpui::point(bounds.center().x, bounds.top() + gpui::px(12.)), Modifiers::none());
    redraw(cx);
    assert!(cx.debug_bounds("review-detail").is_none());
    click(cx, "annotation-w1");
    assert_eq!(cursor(&workspace, cx).0, 15);
}

#[gpui::test]
fn clicking_a_mark_reveals_the_fold_and_preserves_the_selection(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update_in(cx, |ws, window, cx| {
        ws.set_inspector_shown(true, window, cx);
        ws.marks.clean_page = false;
        ws.marks.hide_suggestions = false;
        ws.marks.hide_comments = true;
        ws.sync_marks(cx);
    });
    click(cx, "inspector-tab-review");
    click(cx, "review-Suggestions");
    assert!(cx.debug_bounds("annotation-h1").is_none());
    workspace.update_in(cx, |ws, window, cx| {
        ws.prose_editor(cx).unwrap().update(cx, |editor, cx| {
            editor
                .state()
                .update(cx, |state, cx| state.set_selected_range(0..4, cx));
            editor.focus(window, cx);
        });
    });
    redraw(cx);
    click(cx, "mark-5");
    assert!(cx.debug_bounds("annotation-h1").is_some());
    assert!(cx.debug_bounds("proposal-reject").is_some());
    assert!(cursor(&workspace, cx).1);
    assert_eq!(
        workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).selection(cx)),
        0..4
    );
    redraw(cx);
    assert!(cx.debug_bounds("proposal-reject").is_some());
    click(cx, "proposal-reject");
    assert!(cx.debug_bounds("review-Suggestions").is_none());
    assert!(cx.debug_bounds("proposal-reject").is_none());
    assert!(cx.debug_bounds("review-Resolved").is_some());
    assert!(cursor(&workspace, cx).1);
    click(cx, "review-Resolved");
    assert!(cx.debug_bounds("annotation-h1").is_some());
}
