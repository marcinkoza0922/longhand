//! Corkboard interactions with folder cards, editing, display options and grouped lanes.

use gpui::{Modifiers, MouseButton, TestAppContext, point, px, size};
use std::time::Duration;
use longhand_core::scene::SceneStatus;

use super::{BinderRef, Novel, init, scene, start};

fn board_novel(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    start(cx, &[("untitled-scene", "Cold rain over the jetty."), ("harbour", "Lanterns sway.")])
}

#[gpui::test]
fn hover_scales_only_the_paint_and_reverses_from_the_current_size(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c");
    let bounds = novel.cx.debug_bounds("card-harbour").unwrap();
    let paint = |cx: &mut gpui::VisualTestContext| {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
            let center = bounds.center().scale(window.scale_factor());
            let width = f64::from(bounds.size.width.scale(window.scale_factor()));
            window.painted_quads().into_iter()
                .filter(|quad| quad.bounds.contains(&center))
                .map(|quad| quad.bounds.size.width)
                .min_by(|a, b| (f64::from(*a) - width).abs().total_cmp(&(f64::from(*b) - width).abs()))
                .unwrap()
        })
    };
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.simulate_mouse_move(bounds.center(), cx);
    });
    let start = paint(novel.cx);
    novel.cx.executor().advance_clock(Duration::from_millis(60));
    let middle = paint(novel.cx);
    assert!(middle > start);
    assert_eq!(novel.cx.debug_bounds("card-harbour"), Some(bounds));
    novel.cx.update(|window, cx| window.simulate_mouse_move(point(px(0.), px(0.)), cx));
    assert_eq!(paint(novel.cx), middle);
    novel.cx.executor().advance_clock(Duration::from_millis(120));
    assert_eq!(paint(novel.cx), start);
}

#[gpui::test]
fn inline_title_editing_tabs_into_synopsis_and_saves(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c");
    novel.keys("right e");
    assert!(novel.drawn("card-edit-title-harbour"));
    novel.type_text("The Quay");
    novel.keys("tab");
    novel.type_text("Fog rolls in.");
    novel.keys("escape");
    assert_eq!(novel.meta("harbour").title, "The Quay");
    assert_eq!(novel.meta("harbour").synopsis, "Fog rolls in.");
}

#[gpui::test]
fn folder_button_inserts_document_and_multi_select_bar_handles_escape(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c");
    novel.keys("backspace");
    let ch1 = novel.workspace.read_with(novel.cx, |ws, _| ws.project.structure.sections[0].id.clone());
    let selector: &'static str = format!("add-in-{ch1}").leak();
    assert!(novel.drawn(selector), "folder offers to add a document");
    novel.click(selector);
    novel.click("menu-item-New document…");
    novel.type_text("Sunset");
    novel.keys("enter escape");
    assert_eq!(novel.order().len(), 4);

    // Select all visible cards shows the multi-select bar; Escape clears it without leaving the board.
    novel.keys("ctrl-a");
    assert!(novel.drawn("corkboard-selection-bar"));
    novel.keys("escape");
    assert!(!novel.drawn("corkboard-selection-bar"));
    assert_eq!(novel.at().0, Some(BinderRef::Section(ch1)));
}

#[gpui::test]
fn display_options_cycle_size_color_columns_and_kanban_status_drag(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c");
    let size = |book: &mut Novel<'_>| {
        book.workspace.read_with(book.cx, |ws, cx| {
            ws.current_view_states(cx)["corkboard"]["size"].as_str().unwrap().to_owned()
        })
    };
    assert_eq!(size(&mut novel), "medium");
    novel.keys("=");
    assert_eq!(size(&mut novel), "large");
    novel.keys("- -");
    assert_eq!(size(&mut novel), "compact");

    // Cycle color stripe and switch to Status-grouped Columns mode via Display menu.
    novel.keys("s");
    novel.click("corkboard-display");
    novel.click("planning-choice-Group by Status");
    novel.click("planning-choice-Use columns");
    novel.keys("escape");
    assert!(novel.drawn("corkboard-columns"));
    assert!(novel.drawn("board-col-status-draft"));
    assert!(novel.drawn("board-col-status-revised"));

    // Drag Harbour from Draft column into Outline column -> updates status!
    let from = novel.cx.debug_bounds("card-harbour").unwrap().center();
    let dest = novel.cx.debug_bounds("board-col-status-outline").unwrap().center();
    novel.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    novel.cx.simulate_mouse_move(from + point(px(6.), px(0.)), MouseButton::Left, Modifiers::none());
    novel.cx.simulate_mouse_move(dest, MouseButton::Left, Modifiers::none());
    novel.cx.run_until_parked();
    novel.cx.simulate_mouse_up(dest, MouseButton::Left, Modifiers::none());
    novel.cx.run_until_parked();
    assert_eq!(novel.meta("harbour").status, SceneStatus::Outline);
}

#[gpui::test]
fn folder_cards_move_with_their_documents(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c backspace right");
    let ch1 = novel.workspace.read_with(novel.cx, |ws, _| ws.project.chapters().next().unwrap().id.clone());
    let ch2 = novel.workspace.read_with(novel.cx, |ws, _| ws.project.chapters().nth(1).unwrap().id.clone());
    assert_eq!(novel.selected(), Some(BinderRef::Section(ch2.clone())));

    assert!(!novel.drawn("card-storm"));
    assert!(!novel.drawn("board-heading-Chapter 2"));
    assert!(!novel.drawn("corkboard-level-switcher"));
    assert!(novel.drawn(format!("card-section-{ch1}").leak()));
    assert!(novel.drawn(format!("card-section-{ch2}").leak()));

    // Drag Chapter 2 before Chapter 1 -> reorders sections!
    let from = novel.cx.debug_bounds(format!("card-section-{ch2}").leak()).unwrap().center();
    let over = novel.cx.debug_bounds(format!("card-section-{ch1}").leak()).unwrap();
    let to = point(over.left() + px(12.), over.center().y);
    novel.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    novel.cx.simulate_mouse_move(from + point(px(6.), px(0.)), MouseButton::Left, Modifiers::none());
    novel.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    novel.cx.run_until_parked();
    novel.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    novel.cx.run_until_parked();
    let first_section = novel.workspace.read_with(novel.cx, |ws, _| ws.project.chapters().next().unwrap().id.clone());
    assert_eq!(first_section, ch2, "dragging chapter card reorders chapters");

    novel.keys("home enter");
    assert!(novel.drawn("card-storm"));
    novel.keys("home");
    assert_eq!(novel.selected(), Some(scene("storm")));
}

#[gpui::test]
fn display_and_columns_menus_host_thread_legend_and_card_details(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c");
    assert!(!novel.drawn("thread-legend"));
    novel.click("corkboard-display");
    novel.type_text("legend");
    novel.click("planning-choice-Show thread legend");
    novel.keys("escape");
    assert!(novel.drawn("thread-legend"));
    novel.click("corkboard-display");
    novel.type_text("details");
    novel.click("planning-choice-Card details…");
    assert!(novel.drawn("planning-choice-Open project settings"));
    novel.keys("escape");

    novel.keys("ctrl-alt-v o c escape");
    assert!(!novel.drawn("thread-legend"));
    novel.click("columns");
    novel.type_text("legend");
    novel.click("planning-choice-Show thread legend");
    novel.keys("escape");
    assert!(novel.drawn("thread-legend"));
}

#[gpui::test]
fn structure_columns_open_folders_and_reorder_siblings(cx: &mut TestAppContext) {
    let mut book = board_novel(cx);
    book.keys("ctrl-alt-v c backspace c m home");
    let drag_before = |book: &mut Novel<'_>, source, target| {
        let from = book.cx.debug_bounds(source).unwrap().center();
        let over = book.cx.debug_bounds(target).unwrap();
        assert!(from.x > over.right());
        let to = point(over.left() + px(12.), over.center().y);
        book.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        book.cx.simulate_mouse_move(from + point(px(6.), px(0.)), MouseButton::Left, Modifiers::none());
        book.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        book.cx.run_until_parked();
        assert!(book.drawn("board-drop-line"));
        book.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        book.cx.run_until_parked();
    };
    book.keys("right");
    assert_eq!(book.selected(), Some(BinderRef::Section(super::slug("chapter-2"))));
    book.keys("left down");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    book.keys("up enter");
    assert!(book.drawn("planning-up-parent"));
    assert!(book.drawn("corkboard-columns"));
    let column = book.cx.debug_bounds("board-col-doc-harbour").unwrap();
    let card = book.cx.debug_bounds("card-harbour").unwrap();
    assert_eq!(column.size.width, card.size.width);
    drag_before(&mut book, "card-harbour", "card-untitled-scene");
    book.keys("home");
    assert_eq!(book.selected(), Some(scene("harbour")));
    book.keys("backspace");
    drag_before(&mut book, "card-section-chapter-2", "card-section-chapter-1");
    book.keys("home");
    assert_eq!(book.selected(), Some(BinderRef::Section(super::slug("chapter-2"))));
    book.double_click("card-section-chapter-1");
    assert!(book.drawn("planning-up-parent"));
    assert!(!book.drawn("card-storm"));
}

#[gpui::test]
fn display_fits_all_choices_in_one_column(cx: &mut TestAppContext) {
    let mut book = board_novel(cx);
    book.keys("ctrl-alt-v c");
    book.click("corkboard-display");
    let menu = book.cx.debug_bounds("planning-dropdown").unwrap();
    let first = book.cx.debug_bounds("planning-choice-Compact cards").unwrap();
    let last = book.cx.debug_bounds("planning-choice-Card details…").unwrap();
    assert_eq!(last.left(), first.left());
    assert!(last.top() > first.bottom());
    assert!(last.bottom() <= menu.bottom());
    book.cx.simulate_resize(size(px(900.), px(420.)));
    book.cx.run_until_parked();
    let short = book.cx.debug_bounds("planning-dropdown").unwrap();
    assert!(short.top() >= px(0.) && short.bottom() <= px(420.));
    assert!(short.size.height < menu.size.height);
    book.cx.simulate_resize(size(px(900.), px(640.)));
    book.cx.run_until_parked();
    let restored = book.cx.debug_bounds("planning-dropdown").unwrap();
    assert_eq!(restored.size.height, menu.size.height);
}

#[gpui::test]
fn corkboard_filters_open_independently(cx: &mut TestAppContext) {
    let mut book = board_novel(cx);
    book.workspace.update(book.cx, |ws, cx| {
        let chapter = ws.project.structure.sections[0].id.clone();
        ws.project.set_section_hint(&chapter, Some(longhand_core::structure::CollationHint::Chapter)).unwrap();
        ws.story_changed(cx);
    });
    book.cx.run_until_parked();
    book.keys("ctrl-alt-v c backspace");
    assert!(!book.drawn("filter-scenes"));
    book.keys("f");
    book.cx.update(|window, cx| window.draw(cx).clear(cx));
    book.keys("enter");
    book.cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
    book.cx.run_until_parked();
    assert!(book.drawn("planning-choice-Any Hint"));
    assert!(!book.drawn("planning-choice-Prologue"));
    assert!(!book.drawn("planning-choice-Draft"));
    book.click("planning-choice-Chapter");
    assert!(book.drawn("planning-matches-1"));
    book.click("planning-choice-Any Hint");
    assert!(!book.drawn("clear-filters"));
    book.keys("escape");
    book.click("filter-status");
    assert!(book.drawn("planning-choice-Any Status"));
    assert!(!book.drawn("planning-choice-Scene"));
    book.click("planning-choice-Draft");
    assert!(!book.drawn("planning-dropdown"));
    book.click("filter-missing");
    book.workspace.read_with(book.cx, |ws, _| {
        assert_eq!(ws.planning.filters.status, Some(SceneStatus::Draft));
        assert!(ws.planning.filters.missing_synopsis);
    });
    book.keys("shift-f");
    assert!(!book.drawn("clear-filters"));
}
