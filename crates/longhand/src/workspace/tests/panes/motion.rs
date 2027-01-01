//! Pane disclosure on the GPUI test clock.

use super::*;

fn tick(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(std::time::Duration::from_millis(ms));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn uneven_headers_follow_the_moving_split(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.workspace.update(novel.cx, |ws, cx| {
        ws.panels.pane_split = Some(0.7);
        cx.notify();
    });
    novel.beside(scene("harbour"));
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    tick(novel.cx, 0);
    let left = novel.cx.debug_bounds("pane-header-left").unwrap();
    let right = novel.cx.debug_bounds("pane-header-right").unwrap();
    novel.keys("ctrl-alt-b");
    tick(novel.cx, 0);
    let first = novel.cx.debug_bounds("pane-header-left").unwrap();
    assert!((first.right() - left.right()).abs() <= px(2.), "{first:?} vs {left:?}");
    tick(novel.cx, 30);
    let moving = novel.cx.debug_bounds("pane-header-left").unwrap();
    let other = novel.cx.debug_bounds("pane-header-right").unwrap();
    assert!(moving.left() < first.left());
    let width = other.right() - moving.left();
    let expected = novel.workspace.read_with(novel.cx, |ws, _| ws.left_width(width));
    assert!((moving.size.width - expected).abs() <= px(2.));
    assert!((other.left() - moving.right()).abs() <= px(2.));
    assert!((other.right() - right.right()).abs() <= px(2.));
}

#[gpui::test]
fn pane_motion_reverses_and_keeps_keyboard_input_live(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    tick(novel.cx, 0);
    let outer = novel.cx.debug_bounds("pane-single").unwrap().right();
    novel.beside(scene("harbour"));
    tick(novel.cx, 0);
    let start = novel.cx.debug_bounds("pane-right").unwrap();
    assert!((start.left() - outer).abs() <= px(1.));
    novel.type_text("Here.");
    tick(novel.cx, 30);
    let middle = novel.cx.debug_bounds("pane-right").unwrap();
    assert!(middle.left() < start.left() && middle.right() > outer);
    assert_eq!(middle.size, start.size);
    novel.keys("ctrl-w");
    assert!(novel.cx.debug_bounds("pane-right").is_none());
    assert!(novel.cx.debug_bounds("pane-single").is_some());
    novel.beside(scene("harbour"));
    tick(novel.cx, 0);
    assert_eq!(novel.cx.debug_bounds("pane-right").unwrap().left(), middle.left());
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(true);
        window.refresh();
    });
    tick(novel.cx, 0);
    assert_eq!(novel.cx.debug_bounds("pane-right").unwrap().right(), outer);
    novel.keys("f6");
    assert_eq!(novel.text_beside(), "Here.");
}

#[gpui::test]
fn pane_motion_closing_left_keeps_the_right_passage(cx: &mut TestAppContext) {
    init(cx);
    let prose = "The ship arrived on the evening tide. ".repeat(400);
    let mut novel = super::super::manuscript::start(cx, &[("harbour", &prose)]);
    novel.workspace.update_in(novel.cx, |ws, window, cx| ws.open_to_side(scene("harbour"), window, cx));
    novel.cx.run_until_parked();
    let editor = novel.workspace.read_with(novel.cx, |ws, _| ws.document_editor().unwrap().clone());
    editor.update(novel.cx, |editor, cx| {
        editor.state().update(cx, |state, cx| state.set_selected_range(0..0, cx));
        editor.set_scroll_y(-1900., cx);
    });
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    tick(novel.cx, 0);
    let (passage, before) = editor.read_with(novel.cx, |editor, cx| {
        let state = editor.state().read(cx);
        let offset = state.index_for_mouse_position(state.input_bounds().center()).0;
        (offset, state.range_to_bounds(&(offset..offset)).unwrap().top())
    });
    assert!(passage > 0);
    novel.keys("f6");
    novel.keys("ctrl-w");
    tick(novel.cx, 30);
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert_eq!(ws.pane.target(), Some(&scene("harbour")));
        assert!(ws.beside.is_none());
    });
    assert!(novel.cx.debug_bounds("pane-left").is_none());
    let exit = novel.cx.update(|window, _| {
        let scale = window.scale_factor();
        window.painted_quads().into_iter().any(|quad| {
            quad.content_mask.bounds.left() > px(200.).scale(scale)
                && quad.content_mask.bounds.right() < px(600.).scale(scale)
                && quad.content_mask.bounds.size.height > px(400.).scale(scale)
        })
    });
    assert!(exit, "the closed left pane is still drawn inside its moving clip");
    let after = editor.read_with(novel.cx, |editor, cx| {
        editor.state().read(cx).range_to_bounds(&(passage..passage)).unwrap().top()
    });
    assert!((after - before).abs() < px(2.), "{before:?} to {after:?}");
    tick(novel.cx, 160);
    assert!(novel.cx.debug_bounds("pane-single").is_some());
}

// docs/spec/history.md#history-009. Crossing the compact threshold depends
// on the pane that owns History, even when its neighbour leads.
#[gpui::test]
fn responsive_history_uses_its_own_pane(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.cx.simulate_resize(size(px(1280.), px(820.)));
    novel.beside(scene("harbour"));
    novel.type_text("Lantern");
    novel.save();
    novel.workspace.update(novel.cx, |ws, cx| ws.commit_blocking(None, cx));
    novel.keys("ctrl-shift-h");
    let selected = |novel: &mut Novel| novel.workspace.read_with(novel.cx, |ws, cx| {
        ws.history_view.read(cx).selected_history().unwrap().0.id.clone()
    });
    let commit = selected(&mut novel);
    assert!(novel.cx.debug_bounds("back-to-list").is_some());
    novel.click("back-to-list");
    for (width, split, list) in [(1800., 0.3, false), (1280., 0.7, true)] {
        novel.cx.simulate_resize(size(px(width), px(820.)));
        novel.workspace.update(novel.cx, |ws, cx| {
            ws.panels.pane_split = Some(split);
            cx.notify();
        });
        tick(novel.cx, 0);
        assert_eq!(novel.cx.debug_bounds("comparison").is_none(), list);
        assert_eq!(selected(&mut novel), commit);
    }
}

// docs/spec/workspace.md#ui-021. Track the actual board, outline and tab
// across the same frames as the headers, including a reversal.
#[gpui::test]
fn responsive_planning_panes_and_bottom_follow_the_divider(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.go(BinderRef::Manuscript(ManuscriptView::Corkboard));
    novel.beside(BinderRef::Manuscript(ManuscriptView::Outline));
    novel.keys("ctrl-alt-j");
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    tick(novel.cx, 160);
    let edges = |cx: &mut VisualTestContext| {
        let [left, right, board, outline, tab] =
            ["pane-header-left", "pane-header-right", "corkboard", "outline", "bottom-tab-search"]
                .map(|id| cx.debug_bounds(id).unwrap());
        assert_eq!((left.left(), left.right()), (board.left(), board.right()));
        assert_eq!((right.left(), right.right()), (outline.left(), outline.right()));
        assert_eq!(board.right(), outline.left());
        (left.left(), tab.left() - left.left(), right.right())
    };
    let start = edges(novel.cx);
    novel.keys("ctrl-alt-b");
    tick(novel.cx, 0);
    assert_eq!(edges(novel.cx), start);
    tick(novel.cx, 40);
    let moving = edges(novel.cx);
    assert!(moving.0 < start.0);
    assert_eq!(moving.1, start.1);
    novel.keys("ctrl-alt-b");
    tick(novel.cx, 0);
    assert_eq!(edges(novel.cx), moving);
    tick(novel.cx, 160);
    assert_eq!(edges(novel.cx), start);
}

// At this width the inspector squeezes the binder as well. Starting the
// opposite command should pick up both edges where they were drawn.
#[gpui::test]
fn responsive_opposite_sidebar_retargets_both_fitted_edges(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.cx.simulate_resize(size(px(820.), px(720.)));
    novel.go(BinderRef::Manuscript(ManuscriptView::Corkboard));
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    tick(novel.cx, 0);
    let edges = |cx: &mut VisualTestContext| {
        let board = cx.debug_bounds("corkboard").unwrap();
        let header = cx.debug_bounds("pane-header-single").unwrap();
        assert_eq!(header.left(), board.left());
        assert_eq!(header.right(), board.right());
        (header.left(), header.right())
    };
    let start = edges(novel.cx);
    novel.keys("ctrl-alt-i");
    tick(novel.cx, 0);
    assert_eq!(edges(novel.cx), start);
    tick(novel.cx, 40);
    let middle = edges(novel.cx);
    assert_ne!(start.0, middle.0);
    assert_ne!(start.1, middle.1);
    novel.keys("ctrl-alt-b");
    tick(novel.cx, 0);
    assert_eq!(edges(novel.cx), middle);
    tick(novel.cx, 40);
    assert!(edges(novel.cx).0 < middle.0);
    tick(novel.cx, 160);
    let settled = edges(novel.cx);
    assert_eq!(settled.0, px(28.));
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(true);
        window.refresh();
    });
    novel.keys("ctrl-alt-b ctrl-alt-i");
    assert_eq!(edges(novel.cx), start);
    novel.keys("ctrl-alt-i ctrl-alt-b");
    assert_eq!(edges(novel.cx), settled);
}

#[gpui::test]
fn responsive_wrapping_filters_follow_the_bar_through_reversal(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.cx.simulate_resize(size(px(900.), px(640.)));
    novel.go(BinderRef::Manuscript(ManuscriptView::Threads));
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    tick(novel.cx, 0);
    let groups = |cx: &mut VisualTestContext| {
        let status = cx.debug_bounds("filter-status").unwrap();
        let missing = cx.debug_bounds("filter-missing").unwrap();
        let display = cx.debug_bounds("thread-display").unwrap();
        assert!(!status.intersects(&missing), "{status:?} vs {missing:?}");
        assert!(!missing.intersects(&display), "{missing:?} vs {display:?}");
        (status.origin, missing.origin, display.origin)
    };
    let before = groups(novel.cx);
    novel.keys("ctrl-alt-i");
    tick(novel.cx, 0);
    assert_eq!(groups(novel.cx), before);
    tick(novel.cx, 20);
    groups(novel.cx);
    tick(novel.cx, 20);
    let current = groups(novel.cx);
    assert_ne!(current.2.y, before.2.y);
    novel.keys("ctrl-alt-i");
    tick(novel.cx, 0);
    assert_eq!(groups(novel.cx), current);
    tick(novel.cx, 20);
    groups(novel.cx);
    tick(novel.cx, 160);
    assert_eq!(groups(novel.cx), before);
}

// Both panes have wrapping filters at 1280 px. Hint belongs to the
// last painted pane and Display is specific to the board on the left.
#[gpui::test]
fn responsive_split_filters_stay_between_moving_edges(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.cx.simulate_resize(size(px(1280.), px(820.)));
    novel.go(BinderRef::Manuscript(ManuscriptView::Corkboard));
    novel.beside(BinderRef::Manuscript(ManuscriptView::Outline));
    if !novel.workspace.read_with(novel.cx, |ws, _| ws.inspector_shown()) {
        novel.keys("ctrl-alt-i");
    }
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    tick(novel.cx, 160);
    for _ in 0..2 {
        novel.keys("ctrl-alt-b");
        for ms in [0, 20, 20, 20, 20, 20, 20, 20, 20] {
            tick(novel.cx, ms);
            for (pane, control) in [("pane-header-left", "corkboard-display"), ("pane-header-right", "filter-hint")] {
                let header = novel.cx.debug_bounds(pane).unwrap();
                let button = novel.cx.debug_bounds(control).unwrap();
                assert!(button.left() >= header.left() && button.right() <= header.right(),
                    "{control} at {button:?} outside {header:?}");
            }
        }
    }
}

// A narrow reading outline must not squeeze a wide row's title between
// its action buttons and statistics. Reveal the wider controls only once
// their whole group fits (docs/spec/workspace.md#ui-021).
#[gpui::test]
fn responsive_outline_expands_without_clipping_the_selected_view_or_row(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Harbour");
    longhand_core::sample::create(&root).unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    let mut novel = Novel { dir, root, workspace, cx };
    novel.cx.simulate_resize(size(px(900.), px(640.)));
    novel.go(BinderRef::Manuscript(ManuscriptView::Outline));
    novel.keys("backspace backspace home");
    if !novel.workspace.read_with(novel.cx, |ws, _| ws.inspector_shown()) {
        novel.keys("ctrl-alt-i");
    }
    novel.keys("ctrl-alt-j");
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    tick(novel.cx, 160);
    let title = "outline-section-part-one-title";
    let narrow = novel.cx.debug_bounds(title).unwrap();
    assert!(novel.cx.debug_bounds("pane-views").is_some());
    assert!(novel.cx.debug_bounds("planning-more").is_some());
    novel.keys("ctrl-alt-i");
    for ms in [0, 20, 20, 20, 20, 20, 20, 20, 20] {
        tick(novel.cx, ms);
        let header = novel.cx.debug_bounds("pane-header-single").unwrap();
        let mut button = |id| novel.cx.debug_bounds(id);
        let commands = button("pane-views").or_else(|| button("pane-views-strip")).unwrap();
        assert!(commands.left() >= header.left() && commands.right() <= header.right());
        if header.size.width < px(560.) {
            assert!(button("pane-views").is_some());
        } else {
            let selected = button("pane-view-outline").unwrap();
            assert!(commands.contains(&selected.center()));
        }
        let extras = button("planning-more")
            .or_else(|| button("expand-all"))
            .or_else(|| button("collapse-all")).unwrap();
        assert!(extras.right() <= header.right(), "{extras:?} in {header:?}");
        assert!(button("planning-add").unwrap().right() <= extras.left());
        let heading = button(title).unwrap();
        assert!(heading.size.height <= narrow.size.height, "{heading:?} vs {narrow:?}");
    }
    assert!(novel.cx.debug_bounds("pane-view-outline").is_some());
    assert!(novel.cx.debug_bounds("planning-more").is_none());
}
