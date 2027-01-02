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
    let editor = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    editor.update_in(cx, |editor, window, cx| {
        // A single concealed marker puts the entire document on the inline layout path.
        let end = FIRST.len();
        assert!(editor.replace_matches(&[(end..end, String::new(), " *Later.*".into())], window, cx));
        editor.focus(window, cx);
        editor.select_range(0..4, window, cx);
    });
    cx.run_until_parked();
    assert!(editor.read_with(cx, |e, cx| !e.state().read(cx).tokens().is_empty()));
    let scroll = editor.read_with(cx, |e, cx| e.scroll_y(cx));
    let painted = |range: std::ops::Range<usize>, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let state = editor.read(cx).state().read(cx);
            let point = state.range_to_bounds(&range).unwrap().center().scale(window.scale_factor());
            let color = crate::theme::document::theme(cx).primary.opacity(0.32);
            window.painted_quads().iter().any(|q| {
                q.bounds.contains(&point) && q.content_mask.bounds.contains(&point) && q.background.as_solid() == Some(color)
            })
        })
    };
    assert!(!painted(5..11, cx));
    assert!(!painted(15..23, cx));
    for (row, range) in [("annotation-h1", 5..11), ("annotation-w1", 15..23), ("annotation-h1", 5..11)] {
        let point = cx.debug_bounds(row).unwrap().center();
        cx.simulate_mouse_move(point, None, Modifiers::none());
        cx.run_until_parked();
        assert!(painted(range.clone(), cx), "hover must paint over the existing background of {row}");
        cx.update(|window, cx| {
            let state = editor.read(cx).state().read(cx);
            let Some(gpui_base::input::RangeLocation::Visible(fragment)) = state.range_location(&range) else {
                panic!("missing passage");
            };
            let tip = gpui::point(fragment.right(), fragment.center().y).scale(window.scale_factor());
            let (_, color) = workspace.read(cx).review_hover.as_ref()
                .and_then(|(key, _)| workspace.read(cx).inspector.read(cx).preview_origin(key)).unwrap();
            assert!(window.painted_quads().iter().any(|q| {
                q.bounds.contains(&tip) && q.background.as_solid() == Some(color.opacity(0.55))
            }), "missing connector endpoint");
        });
        assert_eq!(editor.read_with(cx, |e, cx| e.review_highlights(cx)), vec![range]);
        assert!(cursor(&workspace, cx).1);
        assert_eq!(editor.read_with(cx, |e, cx| e.selection(cx)), 0..4);
        assert_eq!(editor.read_with(cx, |e, cx| e.scroll_y(cx)), scroll);
        assert!(cx.debug_bounds("review-detail").is_none());
    }
    cx.simulate_mouse_move(gpui::point(gpui::px(1.), gpui::px(1.)), None, Modifiers::none());
    cx.run_until_parked();
    assert!(!painted(5..11, cx));
    assert!(!painted(15..23, cx));
}

#[gpui::test]
fn selecting_feedback_jumps_once_and_keeps_the_detail_open(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update_in(cx, |ws, window, cx| ws.set_inspector_shown(true, window, cx));
    click(cx, "inspector-tab-review");
    click(cx, "annotation-h1");
    redraw(cx);
    assert!(workspace.read_with(cx, |ws, _| ws.review_hover.is_none()));
    assert_eq!(cursor(&workspace, cx).0, 5);
    assert!(cx.debug_bounds("review-detail").is_some());
    assert!(cx.debug_bounds("annotation-card").is_none());
    let editor = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(!editor.read_with(cx, |e, _| e.has_arrival_highlight()));
    for row in ["annotation-w1", "annotation-h1"] {
        let center = cx.debug_bounds(row).unwrap().center();
        cx.simulate_mouse_move(center, None, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(editor.read_with(cx, |e, cx| e.selected_review_ranges(cx)), vec![5..11]);
        assert_eq!(workspace.read_with(cx, |ws, _| ws.review_hover.is_some()), row == "annotation-w1");
    }
    cx.update(|window, cx| {
        let state = editor.read(cx).state().read(cx);
        let point = state.range_to_bounds(&(5..11)).unwrap().center().scale(window.scale_factor());
        let color = crate::theme::document::theme(cx).primary.opacity(0.32);
        assert!(window.painted_quads().iter().any(|q| {
            q.bounds.contains(&point) && q.background.as_solid() == Some(color)
        }));
    });
    // The expanded row's bounds include the detail below the toggle.
    let bounds = cx.debug_bounds("annotation-h1").unwrap();
    cx.simulate_click(gpui::point(bounds.center().x, bounds.top() + gpui::px(12.)), Modifiers::none());
    redraw(cx);
    assert!(cx.debug_bounds("review-detail").is_none());
    assert!(editor.read_with(cx, |e, cx| e.selected_review_ranges(cx)).is_empty());
    click(cx, "annotation-w1");
    assert_eq!(cursor(&workspace, cx).0, 15);
}

#[gpui::test]
fn closing_review_clears_the_preview_on_the_first_frame(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update_in(cx, |ws, window, cx| ws.set_inspector_shown(true, window, cx));
    click(cx, "inspector-tab-review");
    let editor = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    for _ in 0..16 {
        run(cx, "tab");
        if workspace.read_with(cx, |ws, _| ws.review_hover.is_some()) {
            break;
        }
    }
    assert!(!editor.read_with(cx, |e, cx| e.review_highlights(cx)).is_empty());
    cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    redraw(cx);
    run(cx, "ctrl-alt-i");
    assert!(workspace.read_with(cx, |ws, _| ws.review_hover.is_none() && ws.review_selection.is_none()));
    assert!(editor.read_with(cx, |e, cx| e.review_highlights(cx)).is_empty());
}

#[gpui::test]
fn tab_previews_and_enter_dismisses_the_connector(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update_in(cx, |ws, window, cx| ws.set_inspector_shown(true, window, cx));
    click(cx, "inspector-tab-review");
    let before = cursor(&workspace, cx).0;
    for _ in 0..16 {
        run(cx, "tab");
        if workspace.read_with(cx, |ws, _| ws.review_hover.is_some()) {
            break;
        }
    }
    let editor = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    let range = editor.read_with(cx, |e, cx| e.review_highlights(cx)).pop().expect("Tab previews a passage");
    assert_eq!(cursor(&workspace, cx).0, before);
    let keystroke = gpui::Keystroke::parse("enter").unwrap();
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    redraw(cx);
    assert_eq!(cursor(&workspace, cx).0, range.start);
    assert!(workspace.read_with(cx, |ws, _| ws.review_hover.is_none()));
    assert!(editor.read_with(cx, |e, cx| e.review_highlights(cx)).is_empty());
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
    cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    click(cx, "proposal-reject");
    let editor = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    let range = editor.read_with(cx, |editor, _| editor.dissolved_suggestion_range().cloned());
    assert_eq!(range, Some(5..11));
    assert!(cx.debug_bounds("review-Suggestions").is_none());
    assert!(cx.debug_bounds("proposal-reject").is_none());
    assert!(cx.debug_bounds("review-Resolved").is_some());
    assert!(cursor(&workspace, cx).1);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    click(cx, "review-Resolved");
    assert!(cx.debug_bounds("annotation-h1").is_some());
}
