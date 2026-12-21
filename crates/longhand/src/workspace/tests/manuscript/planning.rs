//! Planning in a window, including changes that make a scene stop matching.

use gpui::{Modifiers, MouseButton, TestAppContext, point, px};
use longhand_core::Project;
use longhand_core::scene::SceneStatus;
use longhand_core::story::{Event, Thread};

use super::{BinderRef, ManuscriptView, Novel, UiStateStore, init, open, scene, slug, start};
use crate::picker::testing::rows;

/// The first scene and Storm share a POV and a thread (one through an
/// event). Harbour, the three words between them, has neither.
fn novel(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let book = start(cx, &[("harbour", "The ship sails.")]);
    book.workspace.update(book.cx, |ws, cx| {
        let project = &mut ws.project;
        let pov = project.create_entity(&slug("character"), "Mara").unwrap();
        let thread = project.create_record::<Thread>("Smuggling").unwrap();
        let event = project.create_record::<Event>("Arrival").unwrap();
        let mut arrival = project.record::<Event>(&event).unwrap().clone();
        arrival.depicted_in = vec![slug("untitled-scene")];
        arrival.threads = vec![thread.clone()];
        project.save_record(arrival).unwrap();
        for id in ["untitled-scene", "storm"] {
            let mut meta = project.scene(&slug(id)).unwrap().meta().clone();
            meta.pov = Some(pov.clone());
            if id == "storm" {
                meta.threads = vec![thread.clone()];
                meta.status = SceneStatus::Revised;
            }
            project.set_scene_meta(meta).unwrap();
        }
        ws.story_changed(cx);
    });
    book.cx.run_until_parked();
    book
}

impl Novel<'_> {
    fn pick(&mut self, key: &str, label: &str) {
        self.keys(key);
        self.type_text(label);
        assert!(self.drawn("planning-dropdown"), "{key} opens a dropdown for {label}");
        self.keys("enter");
        if self.drawn("planning-dropdown") {
            self.keys("escape");
        }
    }
}

#[gpui::test]
fn filters_combine_follow_the_view_and_leave_read_and_the_book_alone(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    let order = book.order();
    book.keys("ctrl-alt-v c");
    book.pick("f", "Mara");
    assert!(book.drawn("planning-matches-2"));
    assert!(book.drawn("planning-gap-1-3"));
    assert!(!book.drawn("card-harbour"));
    book.keys("right");
    assert_eq!(book.selected(), Some(scene("storm")));
    book.keys("ctrl-alt-v o");
    assert_eq!(book.selected(), Some(scene("storm")));
    assert!(!book.drawn("outline-harbour"));
    assert!(book.drawn("planning-gap-1-3"));
    book.keys("s");
    assert!(!book.drawn("planning-gap-1-3"), "no distance in a sorted table");
    assert!(!book.drawn("outline-harbour"));
    book.keys("s s up up");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    book.pick("f", "Smuggling");
    assert!(book.drawn("planning-matches-2"), "the event counts too");
    book.pick("f", "Revised");
    assert_eq!(book.selected(), Some(scene("storm")));
    assert!(!book.drawn("outline-heading-Chapter 1"));
    book.keys("ctrl-alt-v c");
    assert!(book.drawn("planning-matches-1"));
    assert!(!book.drawn("card-untitled-scene"));
    book.pick("f", "Final");
    assert!(book.drawn("planning-matches-0"));
    assert_eq!(book.at().1, None);
    book.keys("home end right enter");
    assert_eq!(book.at().0, Some(BinderRef::Manuscript(ManuscriptView::Corkboard)));
    book.click("clear-filters");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    assert!(book.drawn("card-harbour"));
    book.pick("f", "Mara");
    book.keys("ctrl-alt-v r");
    assert!(book.drawn("reading-scene-harbour"));
    book.keys("ctrl-alt-v o shift-f");
    assert!(book.drawn("outline-harbour"));
    assert_eq!(book.order(), order);
}

#[gpui::test]
fn missing_synopses_stay_while_typing_even_over_a_save(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.keys("ctrl-alt-v c c");
    book.click("filter-scenes");
    book.type_text("missing");
    book.keys("enter escape space");
    book.type_text("She comes");
    assert_eq!(book.meta("untitled-scene").synopsis, "She comes");
    assert!(book.drawn("card-untitled-scene"));
    book.type_text(" home.");
    book.keys("escape");
    assert_eq!(book.meta("untitled-scene").synopsis, "She comes home.");
    assert!(!book.drawn("card-untitled-scene"));
    assert_eq!(book.selected(), Some(scene("harbour")));
    book.keys("ctrl-alt-v o c escape right right right space");
    book.type_text("A ship");
    assert_eq!(book.meta("harbour").synopsis, "", "the draft is local until accepted");
    book.type_text(" sails.");
    book.keys("enter");
    assert_eq!(book.meta("harbour").synopsis, "A ship sails.");
    assert_eq!(book.selected(), Some(scene("storm")));
    assert!(!book.drawn("outline-harbour"));
    book.keys("space");
    book.type_text("Rain.");
    book.keys("escape");
    assert_eq!(book.meta("storm").synopsis, "");
    book.keys("space");
    book.type_text("Rain.");
    book.keys("enter");
    assert!(book.drawn("planning-matches-0"));
    book.keys("shift-f");
    assert!(book.drawn("outline-storm"));
}

#[gpui::test]
fn the_inspector_can_finish_a_missing_synopsis_before_the_selection_moves(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.keys("ctrl-alt-v o");
    book.pick("f", "Missing synopsis");
    book.keys("ctrl-3");
    book.click("inspector-synopsis");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    book.type_text("Mara arrives");
    assert_eq!(book.meta("untitled-scene").synopsis, "Mara arrives");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    book.type_text(" late.");
    book.keys("ctrl-2");
    assert_eq!(book.meta("untitled-scene").synopsis, "Mara arrives late.");
    assert_eq!(book.selected(), Some(scene("harbour")));
    assert!(!book.drawn("outline-untitled-scene"));
}

#[gpui::test]
fn the_selection_stays_in_sight_in_a_long_book(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.workspace.update(book.cx, |ws, cx| {
        let chapter = ws.project.chapters().nth(1).unwrap().id.clone();
        for i in 4..=120 {
            let id = ws.project.create_scene(&chapter, &format!("Scene {i}")).unwrap();
            if i % 20 == 0 {
                let mut meta = ws.project.scene(&id).unwrap().meta().clone();
                meta.status = SceneStatus::Revised;
                ws.project.set_scene_meta(meta).unwrap();
            }
        }
        ws.structure_changed(cx);
    });
    let visible = |book: &mut Novel<'_>, list, item| {
        let viewport = book.cx.debug_bounds(list).unwrap();
        let bounds = book.cx.debug_bounds(item).unwrap_or_else(|| panic!("{item} should be in {list}"));
        assert!(viewport.contains(&bounds.center()), "{item} at {bounds:?}, viewport {viewport:?}");
        assert_eq!(book.selected(), Some(scene("scene-120")));
    };
    book.keys("ctrl-alt-v c end");
    visible(&mut book, "corkboard", "card-scene-120");
    book.pick("f", "Revised");
    visible(&mut book, "corkboard", "card-scene-120");
    book.keys("ctrl-alt-v o shift-f");
    visible(&mut book, "outline", "outline-scene-120");
    book.pick("f", "Revised");
    book.keys("ctrl-alt-v c shift-f c");
    visible(&mut book, "corkboard", "card-scene-120");
}

#[gpui::test]
fn the_legend_toggles_a_thread_in_both_panes_and_new_reveals_its_card(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.keys("ctrl-alt-v c");
    book.workspace.update_in(book.cx, |ws, window, cx| {
        ws.open_to_side(BinderRef::Manuscript(ManuscriptView::Outline), window, cx);
    });
    book.keys("t");
    assert!(book.drawn("thread-legend"));
    book.click("legend-smuggling");
    assert!(!book.drawn("card-harbour"));
    assert!(!book.drawn("outline-harbour"));
    book.click("legend-smuggling");
    assert!(book.drawn("card-harbour"));
    assert!(book.drawn("outline-harbour"));
    book.click("legend-smuggling");
    book.keys("f6 ctrl-n enter");
    book.type_text("An interlude.");
    book.keys("escape");
    assert_eq!(book.meta("untitled-scene-2").synopsis, "An interlude.");
    assert!(book.drawn("card-harbour"));
    assert!(book.drawn("outline-harbour"));
}

#[gpui::test]
fn a_gap_is_not_a_drop_target(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    let before = book.order();
    book.keys("ctrl-alt-v c");
    book.pick("f", "Mara");
    let from = book.cx.debug_bounds("card-storm").unwrap().center();
    let over = book.cx.debug_bounds("card-untitled-scene").unwrap();
    let gap = book.cx.debug_bounds("planning-gap-1-3").unwrap().center();
    book.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(from + point(px(6.), px(0.)), MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(over.center(), MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    assert!(book.drawn("board-drop-line"));
    book.cx.simulate_mouse_move(gap, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    assert!(!book.drawn("board-drop-line"));
    book.cx.simulate_mouse_up(gap, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    assert_eq!(book.order(), before);
}

#[gpui::test]
fn dragging_uses_the_real_position_among_hidden_scenes(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.workspace.update(book.cx, |ws, cx| {
        let chapter = ws.project.structure.sections[0].id.clone();
        let mut meta = ws.project.scene(&slug("untitled-scene")).unwrap().meta().clone();
        meta.pov = None;
        ws.project.set_scene_meta(meta).unwrap();
        let last = ws.project.create_scene(&chapter, "Last").unwrap();
        let mut meta = ws.project.scene(&last).unwrap().meta().clone();
        meta.pov = Some(slug("mara"));
        ws.project.set_scene_meta(meta).unwrap();
        ws.structure_changed(cx);
    });
    book.keys("ctrl-alt-v c");
    book.pick("f", "Mara");
    let from = book.cx.debug_bounds("card-storm").unwrap().center();
    let over = book.cx.debug_bounds("card-last").unwrap();
    let to = point(over.left() + px(10.), over.center().y);
    book.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(from + point(px(6.), px(0.)), MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    book.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    assert_eq!(book.order(), ["untitled-scene", "harbour", "storm", "last"]);
    assert_eq!(book.selected(), Some(scene("storm")));
    book.click("undo-binder");
    assert_eq!(book.order(), ["untitled-scene", "harbour", "last", "storm"]);
}

#[gpui::test]
fn layout_survives_reopening_but_filters_start_clear(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    Project::create(&root, "Novel").unwrap();
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    let (compact_height, dir) = {
        let (workspace, cx) = open(cx, &root, store.clone());
        let mut book = Novel { _dir: dir, workspace, cx };
        book.keys("ctrl-alt-v c");
        let full = book.cx.debug_bounds("card-untitled-scene").unwrap().size.height;
        book.click("corkboard-display");
        book.click("planning-choice-Compact cards");
        book.keys("escape");
        let small = book.cx.debug_bounds("card-untitled-scene").unwrap().size.height;
        assert!(small < full);
        book.keys("ctrl-alt-v o c escape right s");
        book.pick("c", "Status");
        assert!(!book.drawn("outline-sort-status"));
        assert!(book.drawn("outline-heading-Chapter 1"), "hiding the sorted column clears the sort");
        book.keys("right s");
        let state = book.workspace.read_with(book.cx, |ws, cx| ws.current_view_states(cx)["outline"].clone());
        assert_eq!(state["sort"].as_str(), Some("pov"), "arrows skip hidden columns");
        book.pick("f", "Final");
        assert!(book.drawn("planning-matches-0"));
        (small, book._dir)
    };
    let (workspace, cx) = open(cx, &root, store);
    let mut book = Novel { _dir: dir, workspace, cx };
    book.keys("ctrl-alt-v o");
    assert!(book.drawn("outline-untitled-scene"));
    assert!(!book.drawn("outline-sort-status"));
    book.pick("c", "Compact outline");
    assert!(book.drawn("outline-sort-status"));
    assert!(book.drawn("outline-sort-threads"));
    assert!(!book.drawn("outline-sort-goal"));
    assert!(!book.drawn("outline-sort-synopsis"));
    assert!(!book.drawn("outline-sort-time"));
    book.pick("c", "Show all columns");
    assert!(book.drawn("outline-sort-synopsis"));
    book.keys("ctrl-alt-v c");
    assert_eq!(book.cx.debug_bounds("card-untitled-scene").unwrap().size.height, compact_height);
}

fn with_fields(cx: &mut TestAppContext) -> Novel<'_> {
    use longhand_core::fields::{Field, FieldKind};
    let book = novel(cx);
    book.workspace.update(book.cx, |ws, cx| {
        let mut purpose = Field::new("scene", "purpose", "Purpose", FieldKind::Enum);
        purpose.options = vec!["Clue".into(), "Chase".into()];
        ws.project
            .set_fields(vec![
                purpose,
                Field::new("scene", "pressure", "Pressure", FieldKind::Number),
                Field::new("level:chapter", "arc", "Chapter synopsis", FieldKind::Longtext),
            ])
            .unwrap();
        for (id, pressure) in [("untitled-scene", 2), ("storm", 10)] {
            ws.project.set_scene_field(&slug(id), "purpose", Some("Clue".into())).unwrap();
            ws.project.set_scene_field(&slug(id), "pressure", Some(pressure.into())).unwrap();
        }
        ws.story_changed(cx);
    });
    book.cx.run_until_parked();
    book
}

#[gpui::test]
fn planning_answers_follow_cards_columns_and_combined_filters(cx: &mut TestAppContext) {
    let mut book = with_fields(cx);
    book.keys("ctrl-alt-v c");
    assert!(!book.drawn("card-storm-purpose"));
    book.pick("d", "Purpose");
    assert!(book.drawn("card-storm-purpose"));
    book.keys("c");
    assert!(!book.drawn("card-storm-purpose"), "compact has its own setting");
    book.keys("c");
    book.pick("f", "Mara");
    book.pick("f", "Clue");
    book.keys("f");
    book.type_text("missing chapter");
    book.keys("enter escape");
    assert!(book.drawn("planning-matches-2"));
    assert!(book.drawn("planning-gap-1-3"));
    book.click("card-storm-purpose");
    book.type_text("Chase");
    book.keys("enter");
    assert_eq!(book.meta("storm").custom["purpose"], "Chase");
    assert!(!book.drawn("card-storm"));
    book.keys("ctrl-alt-v o");
    assert!(book.drawn("planning-matches-1"));
    assert!(!book.drawn("outline-sort-scene.purpose"));
    book.pick("c", "Compact outline");
    book.pick("c", "Purpose");
    assert!(book.drawn("outline-sort-scene.purpose"));
    book.click("outline-untitled-scene-scene.purpose");
    book.keys("space");
    book.type_text("Chase");
    book.keys("enter");
    assert!(book.drawn("planning-matches-0"));
    book.keys("shift-f");
    assert!(book.drawn("outline-storm"));
}

#[gpui::test]
fn number_ranges_preview_the_count_and_columns_stay_visible_between_views(cx: &mut TestAppContext) {
    let mut book = with_fields(cx);
    book.keys("ctrl-alt-v o c escape");
    book.pick("c", "Pressure");
    book.keys("right right right right right right right right");
    book.pick("shift-c", "Move left");
    book.pick("shift-c", "Widen");
    book.pick("f", "Range…");
    book.type_text("2..9");
    book.keys("enter");
    assert_eq!(rows(book.cx).first().map(String::as_str), Some("Apply filter · 1 of 3 scenes"));
    book.keys("enter");
    assert!(book.drawn("planning-matches-1"));
    assert!(book.drawn("outline-untitled-scene"));
    book.keys("shift-f ctrl-alt-v c ctrl-alt-v o");
    assert!(book.drawn("outline-sort-scene.pressure"));
}

#[gpui::test]
fn column_menu_stays_under_its_button_and_preserves_order(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.keys("ctrl-alt-v o c escape");
    book.click("columns");
    let popup = book.cx.debug_bounds("planning-dropdown").unwrap();
    let button = book.cx.debug_bounds("columns").unwrap();
    assert!((popup.top() - button.bottom()).abs() < px(8.), "menu {popup:?}, button {button:?}");
    assert!((popup.left() - button.left()).abs() < px(8.));
    book.click("planning-choice-Scene");
    assert!(book.drawn("outline-sort-title"));
    book.click("planning-choice-Status");
    book.click("planning-choice-POV");
    assert!(!book.drawn("outline-sort-status"));
    assert!(!book.drawn("outline-sort-pov"));
    assert!(book.drawn("planning-dropdown"));
    book.click("planning-choice-Status");
    book.keys("escape right s");
    assert!(!book.drawn("planning-dropdown"));
    let state = book.workspace.read_with(book.cx, |ws, cx| ws.current_view_states(cx)["outline"].clone());
    assert_eq!(state["sort"].as_str(), Some("status"));
    book.keys("c down space");
    assert!(!book.drawn("outline-sort-status"));
    assert!(book.drawn("planning-dropdown"));
    book.click("outline-untitled-scene-title");
    assert!(!book.drawn("planning-dropdown"));
    book.click("columns");
    book.click("columns");
    assert!(!book.drawn("planning-dropdown"), "the trigger also closes the dropdown");
    book.keys("c");
    assert!(book.drawn("planning-dropdown"));
    book.keys("ctrl-alt-v c");
    assert!(book.drawn("corkboard"));
    book.keys("ctrl-alt-v o");
    assert!(!book.drawn("planning-dropdown"), "leaving the page dismisses a menu");
    assert!(book.drawn("outline"));
}

#[gpui::test]
fn moving_right_and_sorting_keeps_the_scene_and_active_column_in_view(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.keys("ctrl-alt-v o c escape");
    let title = book.cx.debug_bounds("outline-untitled-scene-title").unwrap();
    book.keys("right right right right right right right s");
    let viewport = book.cx.debug_bounds("outline").unwrap();
    for key in ["outline-untitled-scene-threads", "outline-sort-threads", "outline-untitled-scene-title"] {
        let cell = book.cx.debug_bounds(key).unwrap();
        assert!(viewport.contains(&cell.center()), "{key} at {cell:?}, viewport {viewport:?}");
    }
    let pinned = book.cx.debug_bounds("outline-untitled-scene-title").unwrap();
    assert_eq!(pinned.left(), title.left());
    let chapter = book.cx.debug_bounds("outline-chapter-untitled-scene").unwrap();
    assert!(chapter.top() > pinned.top());
    book.click("restore-order");
    assert!(book.drawn("outline-heading-Chapter 1"));
    assert!(!book.drawn("restore-order"));
    book.keys("left left left left left left");
    let status = book.cx.debug_bounds("outline-untitled-scene-status").unwrap();
    assert!(status.left() >= pinned.right());
    book.click("adjust-column-status");
    book.click("planning-choice-Widen");
    book.keys("escape");
    let after = book.cx.debug_bounds("outline-untitled-scene-status").unwrap();
    assert!(after.size.width > status.size.width);
    book.keys("c down space space escape");
    assert_eq!(book.cx.debug_bounds("outline-untitled-scene-status").unwrap(), after);
    assert!(!book.drawn("restore-order"), "changing the width must not sort");
}

#[gpui::test]
fn filters_and_card_details_allow_multiple_choices_before_dismissal(cx: &mut TestAppContext) {
    let mut book = with_fields(cx);
    book.keys("ctrl-alt-v c f");
    book.type_text("Mara");
    book.keys("enter");
    assert!(book.drawn("planning-matches-2"));
    assert!(book.drawn("planning-dropdown"));
    book.type_text("Revised");
    book.keys("enter escape");
    assert!(book.drawn("planning-matches-1"));
    book.click("remove-filter-Revised");
    assert!(book.drawn("planning-matches-2"));
    book.keys("d");
    book.click("planning-choice-Purpose");
    book.click("planning-choice-Pressure");
    assert!(book.drawn("planning-dropdown"));
    book.click("planning-choice-Move Pressure up");
    book.keys("escape");
    let a = book.cx.debug_bounds("card-storm-pressure").unwrap();
    let b = book.cx.debug_bounds("card-storm-purpose").unwrap();
    assert!(a.top() < b.top());
}

#[gpui::test]
fn long_column_lists_can_be_searched_and_navigated(cx: &mut TestAppContext) {
    use longhand_core::fields::{Field, FieldKind};
    let mut book = novel(cx);
    book.workspace.update(book.cx, |ws, cx| {
        let fields =
            (1..=26).map(|i| Field::new("scene", format!("clue{i}"), format!("Clue {i}"), FieldKind::Text)).collect();
        ws.project.set_fields(fields).unwrap();
        ws.story_changed(cx);
    });
    book.keys("ctrl-alt-v o c");
    let popup = book.cx.debug_bounds("planning-dropdown").unwrap();
    assert!(popup.size.height < px(410.));
    for _ in 0..33 {
        book.keys("down");
    }
    let clue = book.cx.debug_bounds("planning-choice-Clue 26").unwrap();
    assert!(popup.contains(&clue.center()), "last field {clue:?} in {popup:?}");
    book.keys("space");
    assert!(book.drawn("outline-sort-scene.clue26"));
    book.type_text("Clue 17");
    book.keys("enter escape");
    assert!(book.drawn("outline-sort-scene.clue17"));
}
