//! Planning across views, with real list measurement and selection.

use gpui::{TestAppContext, px};

use super::{BinderRef, Novel, init, scene, slug, start};

fn planned(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let book = start(cx, &[("harbour", "Three words here.")]);
    book.workspace.update(book.cx, |ws, cx| {
        let project = &mut ws.project;
        project.set_section_synopsis(&slug("chapter-1"), &"A storm at sea. ".repeat(45)).unwrap();
        project.set_section_synopsis(&slug("chapter-2"), "They make landfall.").unwrap();
        let mut meta = project.document(&slug("untitled-scene")).unwrap().meta().clone();
        meta.synopsis = "The ship sails. ".repeat(48);
        project.set_document_meta(meta).unwrap();
        ws.story_changed(cx);
    });
    book.cx.run_until_parked();
    book
}

#[gpui::test]
fn the_text_and_selection_follow_the_writer(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.keys("ctrl-alt-v o backspace");
    assert!(!book.drawn("outline-storm"), "start with direct children");
    assert!(book.drawn("outline-section-chapter-2-synopsis"));
    assert!(!book.drawn("outline-sort-title"));
    book.keys("ctrl-alt-v c");
    assert!(!book.drawn("board-level-contents"));
    assert!(book.drawn("card-section-chapter-1"));
    assert!(!book.drawn("board-heading-Chapter 1"));
    book.click("drill-chapter-1");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    assert!(book.drawn("card-synopsis-harbour"));
    book.keys("ctrl-alt-v o");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    book.keys("backspace down enter");
    assert!(book.drawn("outline-storm"));
    book.keys("backspace");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("chapter-2"))));
}

#[gpui::test]
fn contents_maps_descendants_and_returns_to_the_folder_card(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.keys("ctrl-alt-v c backspace");
    book.keys("end");
    book.keys("v");
    assert!(!book.drawn("planning-dropdown"));
    assert!(!book.drawn("card-synopsis-section-chapter-1"));
    book.keys("v");
    assert!(book.drawn("card-synopsis-section-chapter-1"));
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("chapter-2"))));
    book.keys("z shift-z alt-z");
    assert!(book.drawn("card-section-chapter-2"));
    assert!(!book.drawn("collapse-all"));
    book.keys("enter");
    assert_eq!(book.selected(), Some(scene("storm")));
    book.keys("backspace");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("chapter-2"))));
    book.double_click("card-section-chapter-1");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    book.keys("right enter");
    assert_eq!(book.at().0, Some(scene("harbour")));
}

#[gpui::test]
fn contents_uses_one_text_choice_and_restores_it_after_columns(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.workspace.update(book.cx, |ws, cx| {
        ws.project.new_document("Prologue", None, Some(0), None, "A cold dawn.", |_| {}).unwrap();
        ws.structure_changed(cx);
    });
    book.keys("ctrl-alt-v c backspace");
    assert!(book.drawn("card-synopsis-prologue"));
    assert!(book.drawn("card-synopsis-section-chapter-1"));
    book.keys("v");
    assert!(!book.drawn("planning-dropdown"));
    assert!(!book.drawn("card-synopsis-prologue"));
    assert!(!book.drawn("card-synopsis-section-chapter-1"));
    book.keys("m");
    assert!(book.drawn("corkboard-columns"));
    assert!(!book.drawn("card-synopsis-untitled-scene"));
    book.keys("m");
    assert!(book.drawn("card-section-chapter-1"));
    assert!(!book.drawn("card-synopsis-prologue"));
    book.click("corkboard-display");
    assert!(!book.drawn("planning-choice-Show Scenes"));
    book.keys("escape");
    book.click("drill-chapter-1");
    book.keys("ctrl-a");
    assert!(book.drawn("corkboard-selection-bar"));
    book.keys("backspace");
    book.click("card-section-chapter-2");
    assert!(!book.drawn("corkboard-selection-bar"));
}

#[gpui::test]
fn creating_inside_a_card_changes_scope_only_after_success(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.keys("ctrl-alt-v c backspace");
    book.click("add-in-chapter-1");
    book.click("menu-item-New folder…");
    book.keys("escape");
    assert!(book.drawn("card-section-chapter-2"));
    book.click("add-in-chapter-1");
    book.click("menu-item-New folder…");
    book.type_text("Letters");
    book.keys("enter");
    assert_eq!(book.at().0, Some(BinderRef::Section(slug("chapter-1"))));
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("letters"))));
    book.keys("enter");
    assert_eq!(book.at().1, None);
    book.click("planning-add");
    book.click("menu-item-New document…");
    book.type_text("Invitation");
    book.keys("enter escape");
    assert_eq!(book.selected(), Some(scene("invitation")));
    book.keys("backspace");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("letters"))));
}

#[gpui::test]
fn show_in_folder_clears_the_filter_and_selects_the_actual_document(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.keys("ctrl-alt-v c backspace backspace");
    book.click("filter-missing");
    book.keys("end");
    assert_eq!(book.selected(), Some(scene("storm")));
    assert!(!book.drawn("arrival-highlight"));
    book.cx.dispatch_action(crate::manuscript::ShowInFolder);
    book.cx.run_until_parked();
    assert_eq!(book.at().0, Some(BinderRef::Section(slug("chapter-2"))));
    assert!(!book.drawn("planning-matches-1"));
    assert_eq!(book.selected(), Some(scene("storm")));
    assert!(!book.drawn("board-heading-Chapter 2"));
    let cue = book.cx.debug_bounds("arrival-highlight").unwrap();
    assert!(book.cx.debug_bounds("card-storm").unwrap().contains(&cue.center()));
    book.cx.simulate_click(
        cue.center(),
        gpui::Modifiers { control: true, ..Default::default() },
    );
    book.cx.run_until_parked();
    assert!(!book.drawn("arrival-highlight"));
    book.click("filter-missing");
    book.keys("end");
    book.cx.dispatch_action(crate::manuscript::ShowInFolder);
    book.cx.run_until_parked();
    assert!(book.drawn("arrival-highlight"));
    book.keys("ctrl-a");
    assert!(!book.drawn("arrival-highlight"));
}

#[gpui::test]
fn outline_marks_the_revealed_row_and_clears_the_cue_when_editing(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.keys("ctrl-alt-v o backspace backspace");
    book.click("filter-missing");
    book.keys("end");
    assert_eq!(book.selected(), Some(scene("storm")));
    assert!(!book.drawn("arrival-highlight"));
    book.cx.dispatch_action(crate::manuscript::ShowInFolder);
    book.cx.run_until_parked();
    let cue = book.cx.debug_bounds("arrival-highlight").unwrap();
    assert!(book.cx.debug_bounds("outline-storm").unwrap().contains(&cue.center()));
    book.keys("space");
    assert!(!book.drawn("arrival-highlight"));
}

#[gpui::test]
fn full_text_drives_card_and_outline_height_even_in_compact_size(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.keys("ctrl-alt-v c backspace c");
    let long = book.cx.debug_bounds("card-synopsis-section-chapter-1").unwrap();
    let card = book.cx.debug_bounds("card-section-chapter-1").unwrap();
    let peer = book.cx.debug_bounds("card-section-chapter-2").unwrap();
    assert!(long.size.height > px(200.) && long.bottom() < card.bottom());
    assert_eq!(card.size.height, peer.size.height);
    book.keys("ctrl-alt-v o");
    let long = book.cx.debug_bounds("outline-section-chapter-1-synopsis").unwrap();
    let row = book.cx.debug_bounds("outline-section-chapter-1").unwrap();
    assert!(long.size.height > px(100.) && long.bottom() <= row.bottom());
    book.keys("v");
    book.type_text("Titles only");
    book.keys("enter");
    assert!(!book.drawn("outline-section-chapter-1-synopsis"));
    assert!(book.cx.debug_bounds("outline-section-chapter-1").unwrap().size.height < px(50.));
    book.keys("ctrl-alt-v c");
    assert!(!book.drawn("card-synopsis-section-chapter-1"));
    book.click("planning-content");
    book.click("drill-chapter-1");
    let text = book.cx.debug_bounds("card-synopsis-untitled-scene").unwrap();
    let card = book.cx.debug_bounds("card-untitled-scene").unwrap();
    assert!(text.size.height > px(120.) && text.bottom() < card.bottom());
}

#[gpui::test]
fn returning_to_draft_shows_scene_fields_before_a_click(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.cx.update(|window, _| window.activate_window());
    book.keys("ctrl-alt-i");
    for view in ["c right", "o down", "g"] {
        book.keys(&format!("ctrl-alt-v {view}"));
        let expected = book.selected().unwrap();
        book.keys("ctrl-alt-v r");
        assert!(book.drawn("inspector-location"), "{view}");
        assert!(book.drawn("inspector-time"), "{view}");
        let inspected = book.workspace.read_with(book.cx, |ws, cx| {
            ws.inspector.read(cx).document_meta().map(|meta| BinderRef::Document(meta.id.clone()))
        });
        assert_eq!(inspected, Some(expected), "{view}");
    }
    book.keys("ctrl-alt-v c backspace");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("chapter-1"))));
    book.click("pane-view-reading");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    assert!(book.drawn("inspector-location"));
    book.click("reading-scene-harbour");
    assert_eq!(book.selected(), Some(scene("harbour")));
    assert_eq!(book.workspace.read_with(book.cx, |ws, _| ws.inspected_document()), Some(slug("harbour")));
}

#[gpui::test]
fn manuscript_views_keep_the_writers_inspector_choice(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    for shown in [true, false] {
        book.keys("ctrl-alt-i");
        for view in ["c", "o", "g", "r"] {
            book.keys(&format!("ctrl-alt-v {view}"));
            assert_eq!(book.drawn("inspector-hide"), shown, "{view}");
            assert_eq!(book.drawn("inspector-rail"), !shown, "{view}");
        }
    }
}

#[gpui::test]
fn double_click_through_a_selected_folder_synopsis_opens_its_children(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.keys("ctrl-alt-v c backspace");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("chapter-1"))));
    book.double_click("card-synopsis-section-chapter-1");
    assert_eq!(book.at().0, Some(BinderRef::Section(slug("chapter-1"))));
    assert!(book.drawn("card-harbour"));
}
