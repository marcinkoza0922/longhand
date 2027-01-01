//! Issues selection across navigation and split panes.
use super::{ReviewKey,TestAppContext,setup,run,slug,reveal,selected};

#[gpui::test]
fn issues_lists_all_open_roots_and_preserves_selection(cx: &mut TestAppContext) {
    use super::{Outcome, PROPOSED, panel_focused, propose, redraw, rows};

    let (_dir, root, workspace, cx) = setup(cx);
    assert_eq!(rows(&workspace, cx).len(), 5);
    run(cx, "ctrl-shift-r");
    assert!(panel_focused(&workspace, cx));
    redraw(cx);
    let before = cx.debug_bounds("suggestion-before").unwrap();
    let after = cx.debug_bounds("suggestion-after").unwrap();
    let accept = cx.debug_bounds("proposal-accept").unwrap();
    let reject = cx.debug_bounds("proposal-reject").unwrap();
    let reason = cx.debug_bounds("suggestion-reason").unwrap();
    assert!(before.bottom() <= after.top() && after.bottom() <= reason.top() && reason.bottom() <= accept.top());
    assert_eq!((accept.top(), accept.size.width), (reject.top(), reject.size.width));
    let comparison = cx.debug_bounds("suggestion-comparison").unwrap();
    assert_eq!((comparison.left(), comparison.right()), (accept.left(), reject.right()));
    for passage in [before, after] {
        assert!(comparison.left() < passage.left() && passage.right() < comparison.right());
        assert!(comparison.top() < passage.top() && passage.bottom() < comparison.bottom());
    }
    assert!(comparison.bottom() <= reason.top());
    let first = ReviewKey::Scene(slug("untitled-scene"), "h1".into());
    assert_eq!(selected(&workspace, cx).summary.key, first);
    run(cx, "end");
    assert_eq!(selected(&workspace, cx).proposal.as_ref().unwrap().record, "Mara Voss");
    redraw(cx);
    assert!(cx.debug_bounds("diff-field-role").is_some());
    propose(&root, "p-0000", PROPOSED);
    workspace.update(cx, |ws, cx| ws.review_changed(cx));
    assert_eq!(rows(&workspace, cx).len(), 6);
    assert_eq!(selected(&workspace, cx).summary.key, ReviewKey::Record("p-1a2b".into()));
    run(cx, "s");
    assert_eq!(selected(&workspace, cx).summary.outcome, Outcome::Resolved);
    run(cx, "s s");
    assert_eq!(selected(&workspace, cx).summary.outcome, Outcome::Open);
}

#[gpui::test]
fn issues_dividers_follow_pointer_displacement(cx: &mut TestAppContext) {
    use super::redraw;
    use gpui::{Modifiers, MouseButton, point, px, size};

    let (_dir, _root, _workspace, cx) = setup(cx);
    run(cx, "ctrl-alt-i");
    run(cx, "ctrl-shift-r");
    for (width, dividers) in [
        (1440., &["list-divider"][..]),
        (2200., &["list-divider", "source-divider"][..]),
    ] {
        cx.simulate_resize(size(px(width), px(800.)));
        redraw(cx);
        for &selector in dividers {
            let start = cx.debug_bounds(selector).unwrap().center() - point(px(1.), px(0.));
            cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
            // Cross the drag threshold before checking the divider's position.
            cx.simulate_mouse_move(start + point(px(8.), px(0.)), MouseButton::Left, Modifiers::none());
            redraw(cx);
            for offset in [32., -16.] {
                let position = start + point(px(offset), px(0.));
                cx.simulate_mouse_move(position, MouseButton::Left, Modifiers::none());
                redraw(cx);
                let center = cx.debug_bounds(selector).unwrap().center();
                assert!((center.x - position.x - px(1.)).abs() < px(1.));
            }
            cx.simulate_mouse_up(start, MouseButton::Left, Modifiers::none());
        }
    }
}

#[gpui::test]
fn preview_tracks_unsaved_prose_without_moving_the_editor(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    run(cx, "ctrl-shift-r");
    workspace.update_in(cx, |ws, window, cx| {
        ws.open_to_side(crate::binder::BinderRef::Document(slug("harbour")), window, cx);
    });
    cx.run_until_parked();
    let editor = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    cx.dispatch_action(crate::workspace::pane::FocusOtherPane);
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| {
        // A conflict keeps a programmatic edit in the neighboring editor.
        ws.beside.as_mut().unwrap().save_state = crate::workspace::SaveState::Conflict;
        editor.update(cx, |editor, cx| {
            assert!(editor.replace_matches(&[(0..0, String::new(), "Été. ".into())], window, cx));
        });
    });
    let before = editor.read_with(cx, |editor, cx| editor.text(cx));
    let cursor = editor.read_with(cx, |editor, cx| editor.cursor(cx));
    for note in ["s2", "c2", "s2"] {
        reveal(&workspace, cx, ReviewKey::Scene(slug("harbour"), note.into()));
    }
    workspace.read_with(cx, |ws, cx| {
        let preview = ws.issues().unwrap().read(cx).source_preview().unwrap();
        assert_eq!(preview.text, before);
        assert_eq!(preview.text.get(preview.range.clone().unwrap()), Some("The tide"));
        assert!(ws.beside_unsaved());
    });
    assert_eq!(editor.read_with(cx, |editor, cx| editor.text(cx)), before);
    assert_eq!(editor.read_with(cx, |editor, cx| editor.cursor(cx)), cursor);
    assert!(!std::fs::read_to_string(root.join("manuscript/scenes/harbour.html")).unwrap().contains("Été"));
}

#[gpui::test]
fn missing_scene_replaces_the_highlight_with_recorded_text(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    run(cx, "ctrl-shift-r");
    let key = ReviewKey::Scene(slug("harbour"), "s2".into());
    reveal(&workspace, cx, key.clone());
    let page = workspace.read_with(cx, |ws, _| ws.issues().unwrap());
    assert!(page.read_with(cx, |page, _| page.source_preview().unwrap().range.is_some()));
    std::fs::remove_file(root.join("manuscript/scenes/harbour.html")).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    reveal(&workspace, cx, key);
    page.read_with(cx, |page, _| {
        let source = page.source_preview().unwrap();
        assert!(source.recorded);
        assert_eq!(source.text, "The tide");
        assert!(source.range.is_none());
    });
}

#[gpui::test]
fn issues_keeps_a_filtered_selection_across_back_and_split(cx:&mut TestAppContext){
    let (_dir,_root,workspace,cx)=setup(cx);
    run(cx,"ctrl-shift-r");
    let key=ReviewKey::Scene(slug("harbour"),"c2".into());
    reveal(&workspace,cx,key.clone());
    run(cx,"enter");
    assert_eq!(workspace.read_with(cx,|ws,_|ws.open_document_id().cloned()),Some(slug("harbour")));
    run(cx,"alt-left");
    assert!(workspace.read_with(cx,|ws,_|ws.issues().is_some()),"Back should return to Issues");
    assert_eq!(selected(&workspace,cx).summary.key,key);
    workspace.update_in(cx,|ws,window,cx|{
        ws.open_to_side(crate::binder::BinderRef::Document(slug("harbour")),window,cx);
    });
    cx.run_until_parked();
    run(cx,"ctrl-shift-r");
    assert!(workspace.read_with(cx,|ws,_|ws.issues().is_some()),"Open issues should focus the other pane");
    assert_eq!(selected(&workspace,cx).summary.key,key);
    workspace.read_with(cx,|ws,_|assert!(ws.is_beside(&crate::binder::BinderRef::Document(slug("harbour")))));
}

#[gpui::test]
fn type_dropdown_cancels_and_returns_to_the_issues_list(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    run(cx, "ctrl-shift-r");
    let original = selected(&workspace, cx).summary.key.clone();
    run(cx, "t down escape");
    assert_eq!(selected(&workspace, cx).summary.key, original);
    run(cx, "t down down enter");
    assert_eq!(selected(&workspace, cx).summary.kind, longhand_core::review::Kind::Comment);
    run(cx, "s");
    assert!(workspace.read_with(cx, |ws, _| ws.issues().is_some()));
}
