//! The same writing actions in a standalone file, inline and beside another pane.

use gpui::{MenuItem, TestAppContext};
use longhand_core::Slug;
use longhand_core::structure::{CollationHint as Hint, Opening};

use super::{init, manuscript::{Novel, start}};
use crate::binder::BinderRef;
use crate::workspace::drafting::{AssignHints, RevealAfterTurn};
use crate::workspace::{SplitScene, binder_undo::UndoBinder};

fn novel(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    start(cx, &[("untitled-scene", "One. Two."), ("harbour", "Three."), ("storm", "Four.")])
}

fn open(novel: &mut Novel<'_>, item: BinderRef) {
    novel.workspace.update_in(novel.cx, |ws, window, cx| ws.open_item(item, true, window, cx));
    novel.cx.run_until_parked();
}

fn first() -> Slug {
    Slug::new("untitled-scene").unwrap()
}

fn check_choices(novel: &mut Novel<'_>, cut: bool, end: bool) {
    novel.workspace.read_with(novel.cx, |ws, cx| {
        let (_, editor) = ws.annotated_document(cx).unwrap();
        let context = editor.read(cx).context_items(cx);
        let submenus: Vec<_> = context.items.iter().filter_map(|item| {
            if let MenuItem::Submenu(menu) = item { Some(menu) } else { None }
        }).collect();
        let [new, split] = submenus.as_slice() else { panic!("expected New and Split") };
        assert_eq!(new.name, "New");
        assert!(!new.disabled);
        assert_eq!(split.name, "Split");
        assert_eq!(split.disabled, !cut);
        let labels = |menu: &gpui::Menu| menu.items.iter().filter_map(|item| {
            if let MenuItem::Action { name, .. } = item { Some(name.to_string()) } else { None }
        }).collect::<Vec<_>>();
        assert_eq!(labels(new).iter().any(|label| label == "Reveal after page turn"), end);
        let menus = crate::menus::build(crate::menus::Options { project: true, mnemonics: false }, cx);
        let edit = menus.iter().find(|menu| menu.name == "Edit").unwrap();
        let edit_split = edit.items.iter().find_map(|item| {
            if let MenuItem::Submenu(menu) = item && menu.name == "Split" { Some(menu) } else { None }
        }).unwrap();
        assert_eq!(edit_split.disabled, split.disabled);
        assert_eq!(labels(edit_split), labels(split));
        if cut {
            assert_eq!(labels(split), ["Split into two scenes", "Split into sections", "Split into…", "Reveal after page turn"]);
        }
    });
    novel.cx.update(|window, _| {
        let controls = gpui_base::test_support::snapshots(window);
        for (name, disabled) in [("New options", false), ("Split options", !cut), ("Split into two scenes", !cut)] {
            let control = controls.iter().find(|control| control.label() == Some(name)).unwrap();
            assert_eq!(control.disabled() == Some(true), disabled, "{name}");
        }
    });
}

#[gpui::test]
fn a_single_document_manuscript_splits_into_children(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    let id = novel.workspace.update(novel.cx, |ws, cx| {
        let id = ws.project.create_document(
            longhand_core::structure::SectionRole::Manuscript, "Book", None, None, "One. Two.", |_| {},
        ).unwrap();
        ws.structure_changed(cx);
        id
    });
    open(&mut novel, BinderRef::Document(id.clone()));
    novel.keys("ctrl-home right right right right right");
    novel.workspace.read_with(novel.cx, |ws, cx| {
        let menu = ws.split_menu(cx);
        assert!(menu.enabled);
        assert!(!menu.peer);
        let choices = menu.choices();
        assert_eq!(choices.iter().map(|(name, _)| name.as_ref()).collect::<Vec<_>>(),
            ["Split into…", "Reveal after page turn"]);
    });
    novel.cx.dispatch_action(SplitScene);
    novel.cx.run_until_parked();
    assert_eq!(novel.order().len(), 4);
    novel.click("reading-header-split");
    novel.keys("enter");
    novel.workspace.read_with(novel.cx, |ws, _| {
        let parent = ws.project.document_parent(&id).unwrap();
        assert!(parent.is_manuscript(ws.project.levels()));
        let texts: Vec<_> = ws.project.structure.documents_in(&parent.id)
            .map(|id| ws.project.document(id).unwrap().prose()).collect();
        assert_eq!(texts, ["One.", "Two."]);
    });
}

#[gpui::test]
fn a_prologue_can_start_a_chapter_but_splits_as_a_prologue(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    let id = novel.workspace.update(novel.cx, |ws, cx| {
        let id = ws.project.new_document("Intro", None, None, Some(Hint::Prologue), "One. Two.", |_| {}).unwrap();
        ws.structure_changed(cx);
        id
    });
    open(&mut novel, BinderRef::Document(id.clone()));
    novel.keys("ctrl-home right");
    novel.workspace.read_with(novel.cx, |ws, cx| {
        let choices = ws.draft_choices(&id, cx);
        assert_eq!(choices.new.first().unwrap().0, "New chapter");
        assert!(choices.split.enabled);
        assert_eq!(choices.split.label(), "Split file at cursor");
    });
}

#[gpui::test]
fn drafting_menus_follow_the_live_cursor_and_selection(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    open(&mut novel, BinderRef::Document(first()));
    novel.keys("ctrl-home");
    check_choices(&mut novel, false, false);
    novel.keys("right");
    check_choices(&mut novel, true, false);
    novel.keys("shift-f10 escape");
    novel.keys("shift-right");
    check_choices(&mut novel, false, false);
    novel.keys("ctrl-end");
    check_choices(&mut novel, false, true);
    novel.click("reading-header-split");
    assert_eq!(novel.order().len(), 3);
    novel.keys("left");
    novel.click("reading-header-split");
    assert_eq!(novel.order().len(), 4);
}

#[gpui::test]
fn ctrl_enter_keeps_the_editor_inline_and_inserts_before_later_scenes(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    let chapter = novel.workspace.read_with(novel.cx, |ws, _| ws.project.document_parent(&first()).unwrap().id.clone());
    open(&mut novel, BinderRef::Section(chapter.clone()));
    novel.workspace.update_in(novel.cx, |ws, w, cx| {
        let crate::manuscript::ManuscriptDoc::Reading(view) = ws.manuscript().unwrap().clone() else { panic!() };
        ws.mount_inline_editor(&view, &first(), Some(5), w, cx);
    });
    novel.keys("ctrl-enter");
    novel.type_text("New prose.");
    novel.keys("ctrl-s");
    assert_eq!(novel.at().0, Some(BinderRef::Section(chapter)));
    novel.workspace.read_with(novel.cx, |ws, cx| {
        let (new, _) = ws.annotated_document(cx).unwrap();
        assert_eq!(ws.project.document(&new).unwrap().prose(), "New prose.");
        assert_eq!(ws.project.document(&first()).unwrap().prose(), "One. Two.");
        assert_eq!(ws.project.structure.section_of(&new).unwrap().hint, Some(Hint::Scene));
        assert_eq!(ws.project.structure.documents().nth(1), Some(&new));
    });
}

#[gpui::test]
fn split_at_the_inline_cursor_and_undo_the_whole_change(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    let chapter = novel.workspace.read_with(novel.cx, |ws, _| ws.project.document_parent(&first()).unwrap().id.clone());
    open(&mut novel, BinderRef::Section(chapter.clone()));
    novel.workspace.update_in(novel.cx, |ws, w, cx| {
        let crate::manuscript::ManuscriptDoc::Reading(view) = ws.manuscript().unwrap().clone() else { panic!() };
        ws.mount_inline_editor(&view, &first(), Some(5), w, cx);
    });
    novel.cx.run_until_parked();
    check_choices(&mut novel, true, false);
    novel.keys("ctrl-end");
    check_choices(&mut novel, false, true);
    novel.keys("ctrl-home right right right right right");
    check_choices(&mut novel, true, false);
    novel.cx.dispatch_action(SplitScene);
    novel.cx.run_until_parked();
    assert_eq!(novel.at().0, Some(BinderRef::Section(chapter)));
    novel.workspace.read_with(novel.cx, |ws, cx| {
        let (new, editor) = ws.annotated_document(cx).unwrap();
        assert_eq!(editor.read(cx).text_str(), "Two.");
        assert_eq!(ws.project.document(&first()).unwrap().prose(), "One.");
        assert_eq!(ws.project.structure.documents().nth(1), Some(&new));
    });
    novel.cx.dispatch_action(UndoBinder);
    novel.cx.run_until_parked();
    assert_eq!(novel.order().len(), 3);
    novel.workspace.read_with(novel.cx, |ws, _| assert_eq!(ws.project.document(&first()).unwrap().prose(), "One. Two."));
}

#[gpui::test]
fn reveal_at_end_leaves_the_original_prose_and_undo_restores_the_file(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    open(&mut novel, BinderRef::Document(first()));
    novel.keys("ctrl-end");
    novel.cx.dispatch_action(RevealAfterTurn);
    novel.cx.run_until_parked();
    novel.workspace.read_with(novel.cx, |ws, _| {
        let new = ws.open_document_id().unwrap();
        assert_eq!(ws.project.document(new).unwrap().prose(), "");
        assert_eq!(ws.project.document(&first()).unwrap().prose(), "One. Two.");
        let section = ws.project.structure.section_of(new).unwrap();
        assert_eq!(section.hint, Some(Hint::Section));
        assert_eq!(section.opening, Opening::RevealAfterPageTurn);
        assert_eq!(ws.project.document_parent(new).unwrap().hint, Some(Hint::Scene));
    });
    novel.cx.dispatch_action(UndoBinder);
    novel.cx.run_until_parked();
    assert_eq!(novel.order().len(), 3);
}

#[gpui::test]
fn hint_review_cancels_or_applies_one_binder_change(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    let unlabelled = novel.workspace.update(novel.cx, |ws, cx| {
        let chapter = ws.project.document_parent(&first()).unwrap().id.clone();
        let id = ws.project.new_document("Last", Some(&chapter), None, None, "", |_| {}).unwrap();
        ws.structure_changed(cx);
        id
    });
    let before = novel.workspace.read_with(novel.cx, |ws, _| ws.project.structure.clone());
    novel.cx.dispatch_action(AssignHints);
    novel.cx.run_until_parked();
    novel.keys("escape");
    novel.workspace.read_with(novel.cx, |ws, _| assert_eq!(ws.project.structure, before));
    novel.cx.dispatch_action(AssignHints);
    novel.cx.run_until_parked();
    novel.click("apply-hints");
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert_eq!(ws.project.structure.section_of(&unlabelled).unwrap().hint, Some(Hint::Scene));
    });
    novel.cx.dispatch_action(UndoBinder);
    novel.cx.run_until_parked();
    novel.workspace.read_with(novel.cx, |ws, _| assert_eq!(ws.project.structure, before));
}

#[gpui::test]
fn single_file_chapters_continue_in_the_same_pane_without_a_template_picker(cx: &mut TestAppContext) {
    use longhand_core::templates::{Kind, Template};

    let mut novel = novel(cx);
    let chapter = novel.workspace.update(novel.cx, |ws, cx| {
        let other = Template { id: Slug::new("other").unwrap(), name: "Other".into(), ..Default::default() };
        ws.project.save_template(Kind::Scene, Some(other), None, vec![]).unwrap();
        let chapter = ws.project.new_document("Chapter 3", None, None, Some(Hint::Chapter), "End.", |_| {}).unwrap();
        ws.structure_changed(cx);
        chapter
    });
    open(&mut novel, BinderRef::Document(first()));
    novel.type_text("Other pane. ");
    novel.workspace.update_in(novel.cx, |ws, w, cx| ws.open_to_side(BinderRef::Document(chapter.clone()), w, cx));
    novel.cx.run_until_parked();
    novel.keys("ctrl-enter");
    novel.type_text("Beginning.");
    novel.keys("ctrl-s");
    novel.workspace.read_with(novel.cx, |ws, _| {
        let id = ws.open_document_id().unwrap();
        let file = ws.project.document(id).unwrap();
        assert_eq!(file.prose(), "Beginning.");
        assert_eq!(file.meta().title, "Chapter 4");
        assert_eq!(ws.project.structure.section_of(id).unwrap().hint, Some(Hint::Chapter));
        assert!(ws.is_beside(&BinderRef::Document(first())));
        assert!(ws.project.document(&first()).unwrap().prose().contains("Other pane."));
        assert_eq!(ws.project.document(&chapter).unwrap().prose(), "End.");
    });
}

#[gpui::test]
fn new_scene_in_a_chapter_converts_once_then_adds_a_peer(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    let chapter = novel.workspace.update(novel.cx, |ws, cx| {
        let id = ws.project.new_document("Chapter", None, None, Some(Hint::Chapter), "First.", |_| {}).unwrap();
        ws.structure_changed(cx);
        id
    });
    open(&mut novel, BinderRef::Document(chapter.clone()));
    novel.cx.dispatch_action(crate::workspace::drafting::DraftScene);
    novel.cx.run_until_parked();
    novel.type_text("Second.");
    novel.keys("ctrl-enter");
    novel.type_text("Third.");
    novel.keys("ctrl-s");
    novel.workspace.read_with(novel.cx, |ws, _| {
        let folder = ws.project.document_parent(&chapter).unwrap();
        assert_eq!(folder.hint, Some(Hint::Chapter));
        let files: Vec<_> = ws.project.structure.documents_in(&folder.id)
            .map(|id| ws.project.document(id).unwrap().prose()).collect();
        assert_eq!(files, ["First.", "Second.", "Third."]);
    });
}
