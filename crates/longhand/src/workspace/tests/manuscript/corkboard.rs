//! Tests for corkboard enhancements: inline title editing + Tab to synopsis,
//! chapter add buttons, multi-select batch bar, display options (size, color
//! stripe, grouping, columns), section heading keyboard navigation, and
//! drag-and-drop for collapsed sections and Kanban status lanes.

use gpui::{Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext, point, px, size};
use longhand_core::Project;
use longhand_core::scene::SceneStatus;

use super::{BinderRef, ManuscriptView, Novel, UiStateStore, init, open, scene, slug, start};

fn board_novel(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    start(cx, &[("untitled-scene", "Cold rain over the jetty."), ("harbour", "Lanterns sway.")])
}

#[gpui::test]
fn inline_title_editing_tabs_into_synopsis_and_saves(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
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
fn chapter_button_inserts_scene_and_multi_select_bar_handles_escape(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
    let ch1 = novel.workspace.read_with(novel.cx, |ws, _| ws.project.structure.sections[0].id.clone());
    let selector: &'static str = format!("add-in-{ch1}").leak();
    assert!(novel.drawn(selector), "expanded chapter offers to add a scene");
    novel.click(selector);
    novel.click("menu-item-New scene…");
    novel.type_text("Sunset");
    novel.keys("enter escape");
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
    novel.click("board-level-scenes");
    let medium_h = novel.cx.debug_bounds("card-harbour").unwrap().size.height;
    novel.keys("=");
    let large_h = novel.cx.debug_bounds("card-harbour").unwrap().size.height;
    assert!(large_h > medium_h, "Large cards have more space around short text ({large_h:?}, {medium_h:?})");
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
    novel.click("board-level-scenes");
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

fn long_board_novel(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("long"), "Long Novel").unwrap();
    let ch1 = project.structure.sections[0].id.clone();
    for s in 2..=4 {
        project.create_scene(&ch1, &format!("Ch1 Scene {s}")).unwrap();
    }
    for ch in 2..=8 {
        let sec = project.create_section(&slug("chapter"), &format!("Chapter {ch}"), None).unwrap();
        for s in 1..=4 {
            project.create_scene(&sec, &format!("Ch{ch} Scene {s}")).unwrap();
        }
    }
    let root = project.root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_resize(size(px(1400.), px(600.)));
    cx.run_until_parked();
    Novel { _dir: dir, workspace, cx }
}

fn scroll_board(novel: &mut Novel<'_>, dy: f32) {
    let pos = novel.cx.debug_bounds("corkboard").unwrap().center();
    novel.cx.simulate_event(ScrollEvent {
        position: pos,
        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
        ..Default::default()
    });
    novel.cx.run_until_parked();
}

#[gpui::test]
fn collapsing_and_expanding_sections_keeps_viewport_anchored(cx: &mut TestAppContext) {
    let mut novel = long_board_novel(cx);
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");

    // 1. Default selection is the first scene inside Chapter 1.
    // Collapsing Chapter 1 moves selection onto Chapter 1's heading, and expanding
    // Chapter 1 must keep Chapter 1 pinned at the exact same y without jumping to Chapter 2.
    let ch1_before = novel.cx.debug_bounds("board-heading-Chapter 1").unwrap().top();
    novel.click("board-toggle-chapter-1");
    assert_eq!(novel.selected(), Some(BinderRef::Section(slug("chapter-1"))));
    let ch1_collapsed = novel.cx.debug_bounds("board-heading-Chapter 1").unwrap().top();
    assert_eq!(ch1_collapsed, ch1_before, "collapsing Chapter 1 keeps its heading in place");

    novel.click("board-toggle-chapter-1");
    let ch1_expanded = novel.cx.debug_bounds("board-heading-Chapter 1").unwrap().top();
    assert_eq!(ch1_expanded, ch1_before, "expanding Chapter 1 keeps its heading in place (no jump)");
    assert!(novel.drawn("card-ch1-scene-2"));

    // 2. Select a scene far down the board (Chapter 8), scroll back to the top,
    // and collapse/expand Chapter 1: viewport must stay at Chapter 1, never jump to Chapter 8.
    novel.keys("end");
    assert_eq!(novel.selected(), Some(scene("ch8-scene-4")));
    assert!(novel.drawn("card-ch8-scene-4"));
    for _ in 0..20 {
        scroll_board(&mut novel, 400.);
    }
    let ch1_top = novel.cx.debug_bounds("board-heading-Chapter 1").unwrap().top();
    novel.click("board-toggle-chapter-1");
    assert_eq!(
        novel.cx.debug_bounds("board-heading-Chapter 1").map(|b| b.top()),
        Some(ch1_top),
        "collapsing Chapter 1 with Chapter 8 selected stays at Chapter 1"
    );
    novel.click("board-toggle-chapter-1");
    assert_eq!(
        novel.cx.debug_bounds("board-heading-Chapter 1").map(|b| b.top()),
        Some(ch1_top),
        "expanding Chapter 1 with Chapter 8 selected stays at Chapter 1"
    );

    // 3. Scroll partway down so Chapter 4 is visible mid-screen; collapsing and
    // expanding Chapter 4 keeps Chapter 4 pinned at the exact same y.
    for _ in 0..20 {
        if novel.cx.debug_bounds("board-heading-Chapter 4").is_some_and(|b| b.top() < px(350.)) {
            break;
        }
        scroll_board(&mut novel, -200.);
    }
    let ch4_before = novel.cx.debug_bounds("board-heading-Chapter 4").unwrap().top();
    novel.click("board-toggle-chapter-4");
    assert_eq!(
        novel.cx.debug_bounds("board-heading-Chapter 4").map(|b| b.top()),
        Some(ch4_before),
        "collapsing mid-screen Chapter 4 keeps its heading in place"
    );
    novel.click("board-toggle-chapter-4");
    assert_eq!(
        novel.cx.debug_bounds("board-heading-Chapter 4").map(|b| b.top()),
        Some(ch4_before),
        "expanding mid-screen Chapter 4 keeps its heading in place"
    );

    // 4. With a short viewport (same width, so column count does not change),
    // collapse all while viewing Chapter 4, then expand all with Chapter 4 at
    // the top: Chapter 4 stays anchored instead of jumping to another chapter.
    novel.cx.simulate_resize(size(px(1400.), px(240.)));
    novel.cx.run_until_parked();
    novel.click("collapse-all");
    for _ in 0..20 {
        if !novel.drawn("board-heading-Chapter 3") && novel.drawn("board-heading-Chapter 4") {
            break;
        }
        let dy = if novel.drawn("board-heading-Chapter 3") { -20. } else { 20. };
        scroll_board(&mut novel, dy);
    }
    assert!(!novel.drawn("board-heading-Chapter 3"));
    let ch4_top = novel.cx.debug_bounds("board-heading-Chapter 4").unwrap().top();
    novel.click("expand-all");
    let ch4_after = novel.cx.debug_bounds("board-heading-Chapter 4").map(|b| b.top());
    assert_eq!(ch4_after, Some(ch4_top), "Expand all preserves the anchored chapter at the viewport top");
}

#[gpui::test]
fn collapsed_sections_show_hint_of_hidden_items_and_click_to_reveal(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let levels = longhand_core::levels::ProjectPreset::ActChapter.levels();
    let mut project = Project::create_with_levels(dir.path().join("folded"), "Folded Novel", levels).unwrap();
    let ch1 = project.structure.sections[0].id.clone();
    let s1 = project.structure.scenes().next().cloned().unwrap();
    let part1 = project.create_section(&slug("act"), "Act 1", None).unwrap();
    project.move_section(&ch1, Some(&part1)).unwrap();
    let s2 = project.create_scene(&ch1, "Lanterns").unwrap();
    for n in 3..=10 {
        project.create_scene(&ch1, &format!("Scene {n}")).unwrap();
    }
    let ch_empty = project.create_section(&slug("chapter"), "Empty Chapter", Some(&part1)).unwrap();
    let root = project.root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.run_until_parked();
    let mut novel = Novel { _dir: dir, workspace, cx };
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");

    // 1. Folding a chapter with many scenes shows a preview strip aligned with
    // the expanded cards and local collapse toggle, capped cleanly with "+N more".
    let ch1_toggle: &'static str = format!("board-toggle-{ch1}").leak();
    let ch1_hint: &'static str = format!("board-folded-hint-{ch1}").leak();
    let ch1_more: &'static str = format!("board-folded-hint-more-{ch1}").leak();
    let s1_chip: &'static str = format!("board-hint-scene-{s1}").leak();
    let s2_chip: &'static str = format!("board-hint-scene-{s2}").leak();
    let card_left = novel.cx.debug_bounds(format!("card-{s1}").leak()).unwrap().left();
    let toggle_left = novel.cx.debug_bounds(ch1_toggle).unwrap().left();
    assert_eq!(toggle_left, card_left, "local collapse toggle aligns with cards inside the bubble");
    novel.click(ch1_toggle);
    assert!(novel.drawn(ch1_hint), "collapsed chapter shows folded hint tray");
    assert_eq!(
        novel.cx.debug_bounds(ch1_hint).unwrap().left(),
        card_left,
        "collapsed preview aligns with expanded cards"
    );
    assert!(novel.drawn(s1_chip), "folded hint shows first hidden scene");
    assert!(novel.drawn(s2_chip), "folded hint shows second hidden scene");
    assert!(novel.drawn(ch1_more), "many hidden scenes cap cleanly with +N more");
    assert!(!novel.drawn(format!("card-{s2}").leak()), "full scene cards remain hidden");

    // 2. Clicking a specific scene chip expands the chapter and selects that scene.
    novel.click(s2_chip);
    assert!(!novel.drawn(ch1_hint), "folded hint disappears once expanded");
    assert!(novel.drawn(format!("card-{s2}").leak()), "scene cards reappear");
    assert_eq!(novel.selected(), Some(BinderRef::Scene(s2.clone())));

    // 3. Clicking the folded tray background itself expands the chapter too.
    novel.click(ch1_toggle);
    assert!(novel.drawn(ch1_hint));
    let tray = novel.cx.debug_bounds(ch1_hint).unwrap();
    let right_edge = point(tray.right() - px(8.), tray.center().y);
    novel.cx.simulate_mouse_down(right_edge, MouseButton::Left, Modifiers::none());
    novel.cx.simulate_mouse_up(right_edge, MouseButton::Left, Modifiers::none());
    novel.cx.run_until_parked();
    assert!(!novel.drawn(ch1_hint), "clicking the folded tray expands the section");

    // 4. Collapse ch1 again so Empty Chapter sits in view; folding an empty chapter shows no hint.
    novel.click(ch1_toggle);
    let empty_toggle: &'static str = format!("board-toggle-{ch_empty}").leak();
    let empty_hint: &'static str = format!("board-folded-hint-{ch_empty}").leak();
    novel.click(empty_toggle);
    assert!(!novel.drawn(empty_hint), "empty collapsed chapter shows no hint tray");

    // 5. Folding a Part shows its hidden child chapters; clicking a chapter chip expands the Part and selects it.
    let part_toggle: &'static str = format!("board-toggle-{part1}").leak();
    let part_hint: &'static str = format!("board-folded-hint-{part1}").leak();
    let ch1_chip: &'static str = format!("board-hint-section-{ch1}").leak();
    let ch_empty_chip: &'static str = format!("board-hint-section-{ch_empty}").leak();
    novel.click(part_toggle);
    assert!(novel.drawn(part_hint), "collapsed Part shows folded hint tray");
    assert!(novel.drawn(ch1_chip), "Part hint shows hidden chapter chip");
    assert!(novel.drawn(ch_empty_chip), "Part hint shows second hidden chapter chip");
    novel.click(ch1_chip);
    assert!(!novel.drawn(part_hint), "clicking chapter chip expands Part");
    assert_eq!(novel.selected(), Some(BinderRef::Section(ch1)));
}

#[gpui::test]
fn display_and_columns_menus_host_thread_legend_and_card_details(cx: &mut TestAppContext) {
    let mut novel = board_novel(cx);
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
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
