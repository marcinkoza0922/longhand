//! The actual keyboard and settings paths to shared templates.

use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};
use longhand_core::templates::{Heading, Kind, NumberStyle, Template};
use longhand_core::{Project, Slug};

use super::setup_with_root;
use crate::workspace::{ChangeTemplate, NewSection};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn both(p: &mut Project) {
    let scene =
        Template { id: slug("star"), name: "Starlight".into(), marker: Some("★".into()), ..Default::default() };
    let chapter = Template {
        id: slug("sky"),
        name: "Sky".into(),
        heading: Heading::Both,
        number_style: NumberStyle::Roman,
        first_scene: Some(scene.id.clone()),
        ..Default::default()
    };
    p.save_template(Kind::Chapter, Some(chapter), None, vec![]).unwrap();
    p.save_template(Kind::Scene, Some(scene), None, vec![]).unwrap();
}

#[gpui::test]
fn escape_cancels_both_commands_and_a_chapter_asks_only_once(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    ws.update(cx, |ws, _| both(&mut ws.project));
    let before = Project::open(&root).unwrap().structure;
    cx.simulate_keystrokes("ctrl-n escape");
    cx.run_until_parked();
    cx.dispatch_action(NewSection);
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(Project::open(&root).unwrap().structure, before);
    cx.dispatch_action(NewSection);
    cx.run_until_parked();
    cx.simulate_input("Sky");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let p = Project::open(&root).unwrap();
    let chapter = p.chapters().last().unwrap();
    let first_scene = p.structure.documents_in(&chapter.id).next().unwrap().clone();
    assert_eq!(chapter.template, Some(slug("sky")));
    assert_eq!(chapter.title, "Chapter II");
    assert_eq!(p.document(&first_scene).unwrap().meta().template, Some(slug("star")));
    cx.simulate_input("Visible.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    cx.dispatch_action(ChangeTemplate);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let saved = Project::open(&root).unwrap();
    let file = saved.document(&first_scene).unwrap();
    assert_eq!(file.prose(), "Visible.");
    assert_eq!(file.meta().template, None);
    cx.dispatch_action(crate::workspace::NewScene);
    cx.run_until_parked();
    cx.simulate_input("Starlight");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let saved = Project::open(&root).unwrap();
    let last = saved.structure.documents().last().unwrap();
    assert_eq!(saved.document(last).unwrap().meta().template, Some(slug("star")));
}

#[gpui::test]
fn a_single_scene_choice_skips_the_picker_even_with_several_chapters(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    ws.update(cx, |ws, _| {
        both(&mut ws.project);
        ws.project.save_template(Kind::Scene, None, None, vec![slug("star")]).unwrap();
        ws.project.save_template(Kind::Chapter, None, None, vec![slug("sky"), slug("default")]).unwrap();
        let id = ws.project.chapters().next().unwrap().id.clone();
        ws.project.delete_section(&id).unwrap();
    });
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let saved = Project::open(&root).unwrap();
    assert_eq!(saved.chapters().count(), 0, "a scene can stand on its own");
    let scene = saved.structure.documents().next().unwrap();
    let choice = saved.document(scene).unwrap().meta().template.as_ref();
    assert_eq!(saved.template(Kind::Scene, None, choice).id, slug("star"));
    assert!(saved.structure.section_of(scene).unwrap().parent.is_none());
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let point = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}")).center();
    cx.simulate_mouse_down(point, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn project_settings_adds_a_named_template(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    ws.update_in(cx, |ws, w, cx| ws.open_novel_settings(Some("Templates"), None, w, cx));
    cx.run_until_parked();
    click(cx, "add-chapter-template");
    cx.simulate_input("Letters");
    cx.run_until_parked();
    click(cx, "save-template");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.templates(Kind::Chapter, None).len(), 2);
    assert_eq!(p.templates(Kind::Chapter, None)[1].name, "Letters");
    assert_eq!(p.templates(Kind::Chapter, None)[1].number_style, NumberStyle::Decimal);
}

#[gpui::test]
fn roman_numbers_apply_to_headings_and_only_new_binder_titles(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    ws.update_in(cx, |ws, w, cx| ws.open_novel_settings(Some("Templates"), None, w, cx));
    cx.run_until_parked();
    click(cx, "add-chapter-template");
    cx.simulate_input("Roman");
    cx.run_until_parked();
    click(cx, "template-heading-Number");
    click(cx, "number-style-Roman");
    click(cx, "use-only-template");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.dispatch_action(NewSection);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let p = Project::open(&root).unwrap();
    let chapters = p.chapters().collect::<Vec<_>>();
    assert_eq!(chapters.len(), 2);
    assert_eq!(chapters[0].title, "Chapter 1");
    assert_eq!(chapters[1].title, "Chapter II");
    assert_eq!(p.chapter_opening(chapters[0], None, false).unwrap().text, "I");
    assert_eq!(p.chapter_opening(chapters[1], None, false).unwrap().text, "II");
}

#[gpui::test]
fn creating_and_editing_templates_open_modal_dialogs(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    ws.update_in(cx, |ws, w, cx| ws.open_novel_settings(Some("Templates"), None, w, cx));
    cx.run_until_parked();

    // Creating a template opens a modal; blank name stays open; Escape closes only the modal.
    click(cx, "add-chapter-template");
    assert!(cx.debug_bounds("template-editor-modal").is_some(), "add template opens in a modal");
    click(cx, "save-template");
    assert!(cx.debug_bounds("template-editor-modal").is_some(), "missing name keeps modal open");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("template-editor-modal").is_none(), "escape closes template modal");
    assert!(cx.debug_bounds("add-chapter-template").is_some(), "Project settings stay open underneath");

    // Editing an existing template opens the modal and saves cleanly.
    click(cx, "chapter-edit-default");
    assert!(cx.debug_bounds("template-editor-modal").is_some(), "edit template opens in a modal");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Standard");
    cx.run_until_parked();
    click(cx, "save-template");
    assert!(cx.debug_bounds("template-editor-modal").is_none(), "save closes template modal");
    assert!(cx.debug_bounds("add-chapter-template").is_some(), "Project settings stay open underneath");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.templates(Kind::Chapter, None)[0].name, "Standard");
}
