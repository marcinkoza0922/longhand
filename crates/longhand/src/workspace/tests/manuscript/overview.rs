//! Planning at one level at a time, with real list measurement and selection.

use gpui::{TestAppContext, px};
use longhand_core::fields::{Field, FieldKind};

use super::{BinderRef, Novel, init, scene, slug, start};

fn planned(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let book = start(cx, &[("harbour", "Three words here.")]);
    book.workspace.update(book.cx, |ws, cx| {
        let project = &mut ws.project;
        project
            .set_fields(vec![
                Field::new("level:chapter", "curtain", "Closing beat", FieldKind::Longtext),
                Field::new("scene", "payoff", "Payoff", FieldKind::Scene),
            ])
            .unwrap();
        project.set_section_synopsis(&slug("chapter-1"), &"A storm at sea. ".repeat(45)).unwrap();
        project.set_section_synopsis(&slug("chapter-2"), "They make landfall.").unwrap();
        project.set_section_field(&slug("chapter-2"), "curtain", Some("A letter arrives.".into())).unwrap();
        project.set_scene_field(&slug("untitled-scene"), "payoff", Some("storm".into())).unwrap();
        let mut meta = project.scene(&slug("untitled-scene")).unwrap().meta().clone();
        meta.synopsis = "The ship sails. ".repeat(48);
        project.set_scene_meta(meta).unwrap();
        ws.story_changed(cx);
    });
    book.cx.run_until_parked();
    book
}

#[gpui::test]
fn the_level_text_and_selection_follow_the_writer(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.keys("ctrl-alt-v o");
    assert!(!book.drawn("outline-storm"), "open at the highest level with a synopsis");
    assert!(book.drawn("outline-section-chapter-2-synopsis"));
    assert!(!book.drawn("outline-sort-title"));
    book.keys("down v");
    book.type_text("Closing beat");
    book.keys("enter");
    assert!(book.drawn("overview-chapter-2-curtain"));
    assert!(!book.drawn("outline-section-chapter-2-synopsis"));
    book.keys("ctrl-alt-v c");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("chapter-2"))));
    assert!(book.drawn("overview-chapter-2-curtain"));
    assert!(!book.drawn("card-storm"));
    book.click("board-level-scenes");
    assert_eq!(book.selected(), Some(scene("storm")));
    assert!(book.drawn("card-synopsis-storm"));
    book.keys("ctrl-alt-v o");
    assert_eq!(book.selected(), Some(scene("storm")));
    book.click("outline-level-chapter");
    assert!(book.drawn("overview-chapter-2-curtain"));
    book.keys("enter");
    assert!(book.drawn("outline-storm"));
    book.keys("backspace");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("chapter-2"))));
    assert!(book.drawn("overview-chapter-2-curtain"));
}

#[gpui::test]
fn full_text_drives_card_and_outline_height_even_in_compact_size(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.keys("ctrl-alt-v c c");
    book.click("board-level-chapter");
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
    book.click("board-level-scenes");
    let text = book.cx.debug_bounds("card-synopsis-untitled-scene").unwrap();
    let card = book.cx.debug_bounds("card-untitled-scene").unwrap();
    assert!(text.size.height > px(120.) && text.bottom() < card.bottom());
}

#[gpui::test]
fn follow_a_reference_and_return_across_layouts(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.keys("ctrl-alt-v o");
    book.click("outline-level-scenes");
    book.keys("v");
    book.type_text("Payoff");
    book.keys("enter");
    book.click("linked-scene-untitled-scene");
    assert_eq!(book.selected(), Some(scene("storm")));
    book.keys("ctrl-alt-v c");
    book.click("linked-scene-storm");
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    assert!(book.drawn("linked-scene-untitled-scene"));
}

#[gpui::test]
fn planning_has_its_own_inspector_preference(cx: &mut TestAppContext) {
    let mut book = planned(cx);
    book.keys("ctrl-alt-v c");
    assert!(book.drawn("inspector-rail"));
    book.keys("ctrl-alt-i ctrl-alt-v o");
    assert!(!book.drawn("inspector-rail"));
    book.keys("ctrl-alt-i ctrl-alt-v c");
    assert!(book.drawn("inspector-rail"));
}
