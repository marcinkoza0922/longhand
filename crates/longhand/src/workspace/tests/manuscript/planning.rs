//! Planning in a window, including changes that make a scene stop matching.

use gpui::{Modifiers, MouseButton, TestAppContext, point, px};
use longhand_core::Project;
use longhand_core::scene::DocumentStatus;
use longhand_core::story::{Event, Thread};

use super::{BinderRef, ManuscriptView, Novel, UiStateStore, init, open, scene, slug, start};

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
        let mut smuggling = project.record::<Thread>(&thread).unwrap().clone();
        smuggling.events = vec![event];
        project.save_record(smuggling).unwrap();
        for id in ["untitled-scene", "storm"] {
            let mut meta = project.document(&slug(id)).unwrap().meta().clone();
            meta.pov = Some(pov.clone());
            if id == "storm" {
                meta.threads = vec![thread.clone()];
                meta.status = DocumentStatus::Revised;
            }
            project.set_document_meta(meta).unwrap();
        }
        ws.story_changed(cx);
    });
    book.cx.run_until_parked();
    book
}

impl Novel<'_> {
    pub(super) fn open_first_filter(&mut self) {
        self.keys("f");
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
        self.keys("enter");
        self.cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
        self.cx.run_until_parked();
    }

    pub(super) fn filter_cards(&mut self, field: &'static str, label: &str) {
        self.click(field);
        self.type_text(label);
        self.keys("enter");
        assert!(!self.drawn("planning-dropdown"));
    }

    pub(super) fn pick(&mut self, key: &str, label: &str) {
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
    book.keys("ctrl-alt-v c backspace");
    book.filter_cards("filter-pov", "Mara");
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
    book.keys("s s home down");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    book.filter_cards("filter-thread", "Smuggling");
    assert!(book.drawn("planning-matches-2"), "the event counts too");
    book.filter_cards("filter-status", "Revised");
    assert_eq!(book.selected(), Some(scene("storm")));
    assert!(!book.drawn("outline-heading-Chapter 1"));
    book.keys("ctrl-alt-v c");
    assert!(book.drawn("planning-matches-1"));
    assert!(!book.drawn("card-untitled-scene"));
    book.filter_cards("filter-status", "Revised");
    assert!(book.drawn("planning-matches-1"), "reselecting a status keeps it active");
    book.filter_cards("filter-status", "Any Status");
    assert!(book.drawn("planning-matches-2"), "clearing status keeps POV and thread");
    book.filter_cards("filter-status", "Final");
    assert!(book.drawn("planning-matches-0"));
    assert_eq!(book.at().1, None);
    book.keys("home end right enter");
    assert_eq!(book.at().0, Some(BinderRef::Manuscript(ManuscriptView::Corkboard)));
    book.click("clear-filters");
    assert!(book.drawn("card-section-chapter-1"));
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("chapter-1"))));
    assert!(!book.drawn("card-harbour"));
    book.filter_cards("filter-pov", "Mara");
    book.keys("ctrl-alt-v r");
    assert!(book.drawn("reading-scene-harbour"));
    book.keys("ctrl-alt-v o shift-f alt-z");
    assert!(book.drawn("outline-harbour"));
    assert_eq!(book.order(), order);
}

#[gpui::test]
fn missing_synopses_stay_while_typing_even_over_a_save(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.keys("ctrl-alt-v c backspace c");
    book.click("filter-missing");
    book.keys("home right space");
    book.type_text("She comes");
    assert_eq!(book.meta("untitled-scene").synopsis, "She comes");
    assert!(book.drawn("card-untitled-scene"));
    book.type_text(" home.");
    book.keys("escape");
    assert_eq!(book.meta("untitled-scene").synopsis, "She comes home.");
    assert!(!book.drawn("card-untitled-scene"));
    assert_eq!(book.selected(), Some(scene("harbour")));
    book.keys("ctrl-alt-v o");
    book.pick("c", "Show all columns");
    book.keys("right right right space");
    book.type_text("A ship");
    assert_eq!(book.meta("harbour").synopsis, "", "the draft is local until accepted");
    book.type_text(" sails.");
    book.keys("enter");
    assert_eq!(book.meta("harbour").synopsis, "A ship sails.");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("chapter-2"))));
    assert!(!book.drawn("outline-harbour"));
    book.keys("down space");
    book.type_text("Rain.");
    book.keys("escape");
    assert_eq!(book.meta("storm").synopsis, "");
    book.keys("space");
    book.type_text("Rain.");
    book.keys("enter");
    assert!(book.drawn("planning-matches-2"));
    book.keys("shift-f alt-z");
    assert!(book.drawn("outline-storm"));
}

#[gpui::test]
fn the_inspector_can_finish_a_missing_synopsis_before_the_selection_moves(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.keys("ctrl-alt-v o backspace");
    book.click("filter-missing");
    book.keys("home down ctrl-3");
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
            let id = ws.project.append_document(&chapter, &format!("Scene {i}")).unwrap();
            if i % 20 == 0 {
                let mut meta = ws.project.document(&id).unwrap().meta().clone();
                meta.status = DocumentStatus::Revised;
                ws.project.set_document_meta(meta).unwrap();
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
    book.keys("ctrl-alt-v c backspace end enter end");
    visible(&mut book, "corkboard", "card-scene-120");
    book.filter_cards("filter-status", "Revised");
    visible(&mut book, "corkboard", "card-scene-120");
    book.keys("ctrl-alt-v o shift-f");
    visible(&mut book, "outline", "outline-scene-120");
    book.filter_cards("filter-status", "Revised");
    book.keys("ctrl-alt-v c shift-f c");
    book.keys("end");
    visible(&mut book, "corkboard", "card-scene-120");
}

#[gpui::test]
fn the_legend_toggles_a_thread_in_both_panes_and_new_reveals_its_card(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.keys("ctrl-alt-v c backspace");
    book.workspace.update_in(book.cx, |ws, window, cx| {
        ws.open_to_side(BinderRef::Manuscript(ManuscriptView::Outline), window, cx);
    });
    book.keys("alt-z t");
    assert!(book.drawn("thread-legend"));
    book.click("legend-smuggling");
    assert!(!book.drawn("card-harbour"));
    assert!(!book.drawn("outline-harbour"));
    book.click("legend-smuggling");
    assert!(book.drawn("card-section-chapter-1"));
    assert!(book.drawn("outline-harbour"));
    book.click("legend-smuggling");
    book.keys("f6 ctrl-n enter");
    book.type_text("An interlude.");
    book.keys("escape");
    assert_eq!(book.meta("untitled-scene-2").synopsis, "An interlude.");
    assert!(book.drawn("card-untitled-scene-2"));
    assert!(book.drawn("outline-harbour"));
}

#[gpui::test]
fn a_gap_is_not_a_drop_target(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.workspace.update(book.cx, |ws, cx| {
        ws.project.place_document(&slug("storm"), Some((&slug("chapter-1"), 2))).unwrap();
        ws.structure_changed(cx);
    });
    book.cx.run_until_parked();
    let before = book.order();
    book.keys("ctrl-alt-v c");
    book.filter_cards("filter-pov", "Mara");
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
        let mut meta = ws.project.document(&slug("untitled-scene")).unwrap().meta().clone();
        meta.pov = None;
        ws.project.set_document_meta(meta).unwrap();
        let mut meta = ws.project.document(&slug("harbour")).unwrap().meta().clone();
        meta.pov = Some(slug("mara"));
        ws.project.set_document_meta(meta).unwrap();
        let last = ws.project.append_document(&chapter, "Last").unwrap();
        let mut meta = ws.project.document(&last).unwrap().meta().clone();
        meta.pov = Some(slug("mara"));
        ws.project.set_document_meta(meta).unwrap();
        ws.structure_changed(cx);
    });
    book.keys("ctrl-alt-v c");
    book.filter_cards("filter-pov", "Mara");
    let from = book.cx.debug_bounds("card-last").unwrap().center();
    let over = book.cx.debug_bounds("card-harbour").unwrap();
    let to = point(over.left() + px(10.), over.center().y);
    book.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(from + point(px(6.), px(0.)), MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    book.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    assert_eq!(book.order(), ["untitled-scene", "last", "harbour", "storm"]);
    assert_eq!(book.selected(), Some(scene("last")));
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
    let dir = {
        let (workspace, cx) = open(cx, &root, store.clone());
        let mut book = Novel { _dir: dir, workspace, cx };
        book.keys("ctrl-alt-v c");
        book.click("corkboard-display");
        book.click("planning-choice-Compact cards");
        book.keys("escape");
        let state = book.workspace.read_with(book.cx, |ws, cx| ws.current_view_states(cx)["corkboard"].clone());
        assert_eq!(state["compact"].as_bool(), Some(true));
        book.keys("ctrl-alt-v o c escape right s");
        book.pick("c", "Status");
        assert!(!book.drawn("outline-sort-status"));
        assert!(!book.drawn("restore-order"), "hiding the sorted column clears the sort");
        book.keys("right s");
        let state = book.workspace.read_with(book.cx, |ws, cx| ws.current_view_states(cx)["outline"].clone());
        assert_eq!(state["sort"].as_str(), Some("pov"), "arrows skip hidden columns");
        book.filter_cards("filter-status", "Final");
        assert!(book.drawn("planning-matches-0"));
        book._dir
    };
    let (workspace, cx) = open(cx, &root, store);
    let mut book = Novel { _dir: dir, workspace, cx };
    book.keys("ctrl-alt-v o alt-z");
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
    if !book.drawn("card-untitled-scene") { book.keys("home enter"); }
    let state = book.workspace.read_with(book.cx, |ws, cx| ws.current_view_states(cx)["corkboard"].clone());
    assert_eq!(state["compact"].as_bool(), Some(true));
}

#[gpui::test]
fn hint_filters_match_items_and_keep_only_context_in_outline(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = crate::manuscript::model::tests::mixed_tree(&dir.path().join("novel"));
    let mut meta = project.document(&slug("q")).unwrap().meta().clone();
    meta.pov = Some(project.create_entity(&slug("character"), "Mara").unwrap());
    project.set_document_meta(meta).unwrap();
    let (workspace, cx) = open(cx, project.root(), UiStateStore::none());
    let mut book = Novel { _dir: dir, workspace, cx };
    book.keys("ctrl-alt-v o home down z");
    assert!(book.drawn("outline-a"));
    assert!(!book.drawn("filter-scenes"));
    book.click("filter-status");
    assert!(book.drawn("planning-choice-Any Status"));
    assert!(!book.drawn("planning-choice-Scene"));
    book.keys("escape");
    book.open_first_filter();
    assert!(book.drawn("planning-choice-Any Hint"));
    assert!(!book.drawn("planning-choice-Draft"));
    assert!(!book.drawn("planning-choice-Prologue"));
    book.click("planning-choice-Scene");
    book.click("planning-choice-Chapter");
    assert!(book.drawn("planning-matches-3"));
    assert!(book.drawn("outline-p"));
    book.click("planning-choice-Chapter");
    book.keys("escape");
    assert!(!book.drawn("planning-dropdown"));
    let filters = book.workspace.read_with(book.cx, |ws, _| ws.planning.filters.clone());
    assert_eq!(filters.hints.len(), 1);
    assert!(book.drawn("planning-matches-2"));
    assert!(book.drawn("outline-section-a"));
    assert!(book.drawn("outline-section-b"));
    assert!(book.drawn("outline-q"));
    assert!(!book.drawn("outline-b"));
    book.keys("ctrl-alt-v c");
    assert!(book.drawn("card-section-b"));
    assert!(book.drawn("card-q"));
    assert!(!book.drawn("card-section-a"));
    book.keys("m");
    assert!(book.drawn("card-section-b"));
    book.keys("m ctrl-alt-v o shift-f");
    assert!(book.drawn("outline-a"));
    assert!(!book.drawn("outline-b"));
    book.click("filter-hint");
    book.click("planning-choice-No hint");
    book.keys("escape");
    assert!(book.drawn("planning-matches-10"));
    book.keys("shift-f ctrl-alt-v c");
    assert!(!book.drawn("card-untitled-scene"));
    assert!(!book.drawn("planning-unplaced"));
    book.cx.dispatch_action(crate::manuscript::ToggleUnplaced);
    book.cx.run_until_parked();
    assert!(book.drawn("card-untitled-scene"));
    assert!(!book.drawn("card-section-a"));
    for field in ["filter-hint", "filter-pov"] {
        book.click(field);
        assert!(!book.drawn("planning-dropdown"));
    }
    book.open_first_filter();
    assert!(book.drawn("planning-choice-Any Status"));
    book.keys("escape");
    book.keys("alt-up alt-down");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    assert!(!book.drawn("planning-unplaced"));
    book.cx.dispatch_action(crate::manuscript::ToggleUnplaced);
    book.cx.run_until_parked();
    assert!(book.drawn("card-section-a"));
    book.keys("ctrl-alt-v o");
    assert!(!book.drawn("planning-unplaced"));
    book.cx.dispatch_action(crate::manuscript::ToggleUnplaced);
    book.cx.run_until_parked();
    assert!(book.drawn("outline-untitled-scene"));
    assert!(!book.drawn("outline-section-a"));
    for field in ["filter-hint", "filter-pov"] {
        book.click(field);
        assert!(!book.drawn("planning-dropdown"));
    }
    book.open_first_filter();
    assert!(book.drawn("planning-choice-Any Status"));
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
    book.click("planning-choice-Title");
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
    // The Columns menu can cover the center of the title cell.
    let title = book.cx.debug_bounds("outline-untitled-scene-title").unwrap();
    let menu = book.cx.debug_bounds("planning-dropdown").unwrap();
    let outside = point((title.left() + title.right().min(menu.left())) / 2., title.center().y);
    assert!(title.contains(&outside) && !menu.contains(&outside));
    book.cx.simulate_click(outside, Modifiers::none());
    book.cx.run_until_parked();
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
    book.keys("ctrl-alt-v o");
    book.pick("c", "Show all columns");
    let title = book.cx.debug_bounds("outline-untitled-scene-title").unwrap();
    book.keys("right right right right right right right s");
    let viewport = book.cx.debug_bounds("outline").unwrap();
    for key in ["outline-untitled-scene-threads", "outline-sort-threads", "outline-untitled-scene-title"] {
        let cell = book.cx.debug_bounds(key).unwrap();
        assert!(viewport.contains(&cell.center()), "{key} at {cell:?}, viewport {viewport:?}");
    }
    let pinned = book.cx.debug_bounds("outline-untitled-scene-title").unwrap();
    assert_eq!(pinned.left(), title.left());
    assert!(book.drawn("outline-untitled-scene"));
    book.click("restore-order");
    assert!(book.drawn("outline-untitled-scene"));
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
