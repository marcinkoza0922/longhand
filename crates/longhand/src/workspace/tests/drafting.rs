//! The same writing actions in a standalone file, inline and beside another pane.

use gpui::TestAppContext;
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
