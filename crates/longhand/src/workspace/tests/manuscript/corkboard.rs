//! Tests for corkboard enhancements: inline title editing + Tab to synopsis,
//! ghost add cards, multi-select batch bar, display options (size, color
//! stripe, grouping, columns), section heading keyboard navigation, and
//! drag-and-drop for collapsed sections and Kanban status lanes.

use gpui::{Modifiers, MouseButton, TestAppContext, point, px};
use longhand_core::scene::SceneStatus;

use super::{BinderRef, ManuscriptView, Novel, init, scene, start};

fn board_novel(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    start(cx, &[("untitled-scene", "Cold rain over the jetty."), ("harbour", "Lanterns sway.")])
}

#[gpui::test]
fn inline_title_editing_tabs_into_synopsis_and_saves(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c right e");
    assert!(novel.drawn("card-edit-title-harbour"));
    novel.type_text("The Quay");
    novel.keys("tab");
    novel.type_text("Fog rolls in.");
    novel.keys("escape");
    assert_eq!(novel.meta("harbour").title, "The Quay");
    assert_eq!(novel.meta("harbour").synopsis, "Fog rolls in.");
}

#[gpui::test]
fn ghost_card_inserts_scene_and_multi_select_bar_handles_escape(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c");
    let ch1 = novel.workspace.read_with(novel.cx, |ws, _| ws.project.structure.sections[0].id.clone());
    let selector: &'static str = format!("board-ghost-add-{ch1}").leak();
    assert!(novel.drawn(selector), "expanded chapter shows ghost add card");
    novel.click(selector);
    novel.type_text("Added by ghost card.");
    novel.keys("escape");
    assert_eq!(novel.order().len(), 4);

    // Select all visible cards shows the multi-select bar; Escape clears it without leaving the board.
    novel.keys("ctrl-a");
    assert!(novel.drawn("corkboard-selection-bar"));
    novel.keys("escape");
    assert!(!novel.drawn("corkboard-selection-bar"));
    assert_eq!(novel.at().0, Some(BinderRef::Manuscript(ManuscriptView::Corkboard)));
}

#[gpui::test]
fn display_options_cycle_size_color_columns_and_kanban_status_drag(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c");
    let medium_h = novel.cx.debug_bounds("card-harbour").unwrap().size.height;
    novel.keys("=");
    let large_h = novel.cx.debug_bounds("card-harbour").unwrap().size.height;
    assert!(large_h > medium_h, "Large cards taller than Medium");
    novel.keys("- -");
    let compact_h = novel.cx.debug_bounds("card-harbour").unwrap().size.height;
    assert!(compact_h < medium_h, "Compact cards shorter than Medium");

    // Cycle color stripe and switch to Status-grouped Columns mode via Display menu.
    novel.keys("s");
    novel.click("corkboard-display");
    novel.click("planning-choice-Group by Status");
    novel.click("planning-choice-Layout: Columns");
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
fn section_heading_folding_and_chapter_card_level_drag(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c");
    // `]` steps to the next expanded section heading (Chapter 2).
    novel.keys("]");
    let ch1 = novel.workspace.read_with(novel.cx, |ws, _| ws.project.chapters().next().unwrap().id.clone());
    let ch2 = novel.workspace.read_with(novel.cx, |ws, _| ws.project.chapters().nth(1).unwrap().id.clone());
    assert_eq!(novel.selected(), Some(BinderRef::Section(ch2.clone())));

    // `z` folds Chapter 2 in place (hides Storm without morphing heading into a card).
    novel.keys("z");
    assert!(novel.drawn("board-heading-Chapter 2"));
    assert!(!novel.drawn(format!("card-section-{ch2}").leak()));
    assert!(!novel.drawn("card-storm"));
    // `right` unfolds the selected folded heading again.
    novel.keys("right");
    assert!(novel.drawn("card-storm"));

    // Switch card level to Chapters: chapters render as draggable stacked cards.
    novel.click("board-level-chapter");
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

    // Switch back to Scenes; Storm is now the first scene!
    novel.click("board-level-scenes");
    assert!(novel.drawn("card-storm"));
    novel.keys("home");
    assert_eq!(novel.selected(), Some(scene("storm")));
}
