//! Settings, the scene inspector and section details use the saved definitions.

use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, px, size};
use longhand_core::fields::{Field, FieldKind};
use longhand_core::{Project, Slug};

use super::setup_with_root;

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let center = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}")).center();
    cx.simulate_mouse_down(center, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(center, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn cancel_keeps_format_then_save_defines_a_scene_field(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1400.), px(920.)));
    ws.update_in(cx, |ws, w, cx| ws.open_novel_settings(Some("Fields"), None, w, cx));
    cx.run_until_parked();
    click(cx, "add-field-scene");
    cx.simulate_input("Discard me");
    cx.run_until_parked();
    click(cx, "cancel-field");
    assert_eq!(Project::open(&root).unwrap().manifest.format, 4);
    click(cx, "add-field-scene");
    cx.simulate_input("Turning point");
    cx.run_until_parked();
    click(cx, "save-field");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.manifest.format, 8);
    assert_eq!(p.manifest.manuscript.fields[0].key, "turning_point");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    click(cx, "field-turning_point");
    cx.simulate_input("Arrival");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let p = Project::open(&root).unwrap();
    assert_eq!(p.scene(&Slug::new("untitled-scene").unwrap()).unwrap().meta().custom["turning_point"], "Arrival");
}

#[gpui::test]
fn a_chapter_answer_belongs_to_the_section(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let chapter = Slug::new("chapter-1").unwrap();
    ws.update_in(cx, |ws, w, cx| {
        ws.project.set_fields(vec![Field::new("level:chapter", "clue", "Clue", FieldKind::Bool)]).unwrap();
        ws.open_section(chapter.clone(), true, w, cx);
    });
    cx.run_until_parked();
    click(cx, "field-clue");
    cx.simulate_input("No");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let p = Project::open(&root).unwrap();
    assert_eq!(p.structure.section(&chapter).unwrap().custom["clue"], false);
    assert!(p.scenes().all(|(_, scene)| scene.meta().custom.is_empty()));
}
