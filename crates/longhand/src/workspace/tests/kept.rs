//! Going back to a document: its undo history, selection and cursor are as
//! the writer left them, unless the document changed meanwhile.

use std::fs;
use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use longhand_core::note::NotePath;
use longhand_core::{Project, Slug};

use super::super::kept::MAX_KEPT;
use super::{init, open_with_root as open, select};
use crate::binder::BinderRef;
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

const PROSE: &str = "Mara walked to Dockside.";

#[gpui::test]
fn web_pages_in_both_panes_and_on_reuse(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    let page = |name| BinderRef::Note(NotePath::page_path(name).unwrap());
    let note = page("notes/Ideas.md");
    let research = page("research/port.txt");
    fs::create_dir_all(root.join("research")).unwrap();
    let mut literal_text = String::from("`https://a.test`\n");
    literal_text.push_str(&"Harbour notes.\n".repeat(69905));
    literal_text.truncate(1024 * 1024);
    fs::write(root.join("research/port.txt"), &literal_text).unwrap();
    fs::write(root.join("notes/Ideas.md"), "---\ntemplate: character\naliases: [https://field.test]\n---\n\nhttps://b.test").unwrap();
    ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    let body = |cx: &mut VisualTestContext| ws.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    assert_eq!(body(cx).read_with(cx, |e, _| e.web_stats()), (0, 0));
    go(&ws, note.clone(), cx);
    let sheet = body(cx);
    assert_eq!(sheet.read_with(cx, |e, _| e.web_stats()), (1, 1));
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(research, window, cx));
    cx.run_until_parked();
    let literal = body(cx);
    assert_eq!(literal.read_with(cx, |e, _| e.web_stats()), (1, 1));
    assert_eq!(literal.read_with(cx, |e, _| e.text_str().to_owned()), literal_text);
    ws.update_in(cx, |ws, window, cx| ws.switch_pane(window, cx));
    cx.run_until_parked();
    assert_eq!(sheet.read_with(cx, |e, _| e.web_stats()), (1, 1));
    assert_eq!(literal.read_with(cx, |e, _| e.web_stats()), (1, 1));
    go(&ws, scene("harbour"), cx);
    assert_eq!(sheet.read_with(cx, |e, _| e.web_stats()), (1, 0));
    go(&ws, note.clone(), cx);
    assert_eq!(body(cx), sheet);
    assert_eq!(sheet.read_with(cx, |e, _| e.web_stats()), (2, 1));
    fs::write(root.join("notes/Ideas.md"), "No address").unwrap();
    ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert_eq!(body(cx).read_with(cx, |e, _| e.web_stats()), (1, 0));
}

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn scene(id: &str) -> BinderRef {
    BinderRef::Scene(slug(id))
}

/// A project with two scenes ("untitled-scene", empty and open, and
/// "harbour"), a character and a note.
fn project(dir: &tempfile::TempDir) -> PathBuf {
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    project.create_scene(&chapter, "Harbour").unwrap();
    project.create_entity(&slug("character"), "Mara").unwrap();
    project.create_note(None, "Ideas", None).unwrap();
    project.root().to_path_buf()
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn go(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.open_item(item.clone(), true, window, cx));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.pane.open.as_ref().map(|open| &open.target), Some(&item)));
}

/// The open document's prose, and what is selected in it.
fn prose(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> (String, std::ops::Range<usize>) {
    workspace.read_with(cx, |ws, cx| {
        let editor = ws.prose_editor(cx).unwrap();
        let editor = editor.read(cx);
        (editor.text(cx), editor.selection(cx))
    })
}

#[gpui::test]
fn a_scene_keeps_its_undo_history_and_selection(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_input(PROSE);
    cx.run_until_parked();
    select(&workspace, 5..11, cx);

    go(&workspace, scene("harbour"), cx);
    assert_eq!(prose(&workspace, cx), (String::new(), 0..0));
    go(&workspace, scene("untitled-scene"), cx);
    assert_eq!(prose(&workspace, cx), (PROSE.to_owned(), 5..11));

    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(prose(&workspace, cx).0, "", "undo goes back past the change of scene");

    // The kept editor is the open document's again: its edits are saved.
    workspace.update(cx, |ws, cx| ws.save_now(cx));
    let file = fs::read_to_string(root.join("manuscript/scenes/untitled-scene.html")).unwrap();
    assert!(!file.contains("Mara"), "{file}");
}

#[gpui::test]
fn sheets_and_notes_keep_theirs_too(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    for item in [BinderRef::Entity(slug("mara")), BinderRef::Note(NotePath::new("Ideas.md").unwrap())] {
        go(&workspace, item.clone(), cx);
        if matches!(item, BinderRef::Entity(_)) {
            cx.simulate_keystrokes("ctrl-alt-p");
            cx.run_until_parked();
        }
        cx.simulate_input(PROSE);
        cx.run_until_parked();
        cx.simulate_keystrokes("left left");
        let left = prose(&workspace, cx);
        if matches!(item, BinderRef::Entity(_)) {
            workspace.update(cx, |ws, cx| ws.save_now(cx));
        }
        go(&workspace, scene("harbour"), cx);
        go(&workspace, item.clone(), cx);
        assert_eq!(prose(&workspace, cx), left, "{item:?}");
        if matches!(item, BinderRef::Entity(_)) {
            cx.simulate_keystrokes("ctrl-alt-p");
            cx.run_until_parked();
        }
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert_eq!(prose(&workspace, cx).0, "", "{item:?}");
        if matches!(item, BinderRef::Entity(_)) {
            workspace.update(cx, |ws, cx| ws.save_now(cx));
        }
    }
}

#[gpui::test]
fn a_document_changed_meanwhile_opens_anew_at_its_cursor(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input(PROSE);
    cx.run_until_parked();
    select(&workspace, 5..5, cx);
    go(&workspace, scene("harbour"), cx);

    let changed = "Mara ran to Dockside.";
    workspace.update(cx, |ws, _| ws.project.save_scene_prose(&slug("untitled-scene"), changed).unwrap());
    go(&workspace, scene("untitled-scene"), cx);
    assert_eq!(prose(&workspace, cx), (changed.to_owned(), 5..5));
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(prose(&workspace, cx).0, changed, "undo can't bring back text from before the change");
}

#[gpui::test]
fn saved_name_only_entry_stays_read_only_after_reopening(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let mara = BinderRef::Entity(slug("mara"));
    let is_view = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| {
            let super::super::Doc::Entity(sheet) = &ws.pane.open.as_ref().unwrap().doc else { panic!() };
            sheet.read(cx).is_view_mode()
        })
    };
    go(&workspace, mara.clone(), cx);
    cx.simulate_keystrokes("ctrl-e");
    cx.run_until_parked();
    assert!(!is_view(cx));
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert!(is_view(cx));
    go(&workspace, scene("harbour"), cx);
    go(&workspace, mara.clone(), cx);
    assert!(is_view(cx));
    go(&workspace, scene("harbour"), cx);
    // Force a fresh sheet, as after cache eviction or restarting Longhand.
    workspace.update(cx, |ws, _| drop(ws.kept.take(&mara)));
    go(&workspace, mara, cx);
    assert!(is_view(cx));
}

#[gpui::test]
fn a_sheet_with_a_field_changed_meanwhile_opens_anew(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let mara = BinderRef::Entity(slug("mara"));
    go(&workspace, mara.clone(), cx);
    go(&workspace, scene("harbour"), cx);
    workspace.update(cx, |ws, _| {
        let entity = ws.project.entity(&slug("mara")).unwrap();
        let (mut meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
        meta.name = "Mara Voss".into();
        ws.project.save_entity(meta, &prose).unwrap();
    });
    go(&workspace, mara, cx);
    workspace.update(cx, |ws, cx| ws.save_now(cx));
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.project.entity(&slug("mara")).unwrap().meta().name, "Mara Voss", "not written back");
    });
}

#[gpui::test]
fn a_comment_added_meanwhile_shows(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input(PROSE);
    cx.run_until_parked();
    go(&workspace, scene("harbour"), cx);
    workspace.update(cx, |ws, _| {
        let id = slug("untitled-scene");
        let mut annotations = ws.project.annotations(&id);
        annotations.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(0..4), PROSE);
        ws.project.set_annotations(&id, annotations).unwrap();
    });
    go(&workspace, scene("untitled-scene"), cx);
    workspace.read_with(cx, |ws, cx| {
        let editor = ws.scene_editor().unwrap().read(cx);
        assert_eq!(editor.annotations().iter().count(), 1);
    });
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(prose(&workspace, cx).0, "", "the text didn't change, so its history is kept");
}

#[gpui::test]
fn a_new_document_with_a_deleted_ones_id_starts_empty(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    go(&workspace, scene("harbour"), cx);
    cx.simulate_input(PROSE);
    cx.run_until_parked();
    go(&workspace, scene("untitled-scene"), cx);
    workspace.update(cx, |ws, cx| {
        ws.delete_scene(&slug("harbour"), cx);
        let chapter = ws.project.structure.sections[0].id.clone();
        assert_eq!(ws.project.create_scene(&chapter, "Harbour").unwrap(), slug("harbour"));
    });
    go(&workspace, scene("harbour"), cx);
    assert_eq!(prose(&workspace, cx), (String::new(), 0..0));
}

#[gpui::test]
fn the_cursor_follows_a_new_id(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input(PROSE);
    cx.run_until_parked();
    select(&workspace, 5..5, cx);
    go(&workspace, scene("harbour"), cx);
    workspace.update(cx, |ws, cx| ws.change_scene_id(&slug("untitled-scene"), &slug("dockside"), cx).unwrap());
    go(&workspace, scene("dockside"), cx);
    assert_eq!(prose(&workspace, cx), (PROSE.to_owned(), 5..5));
}

#[gpui::test]
fn cursors_are_kept_across_restarts(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    {
        let (workspace, cx) = open(cx, &root, store.clone());
        cx.simulate_input(PROSE);
        cx.run_until_parked();
        select(&workspace, 5..5, cx);
        go(&workspace, scene("harbour"), cx);
        cx.simulate_input("Gulls.");
        cx.run_until_parked();
        workspace.update(cx, |ws, cx| ws.shutdown(cx));
    }
    let (workspace, cx) = open(cx, &root, store);
    assert_eq!(prose(&workspace, cx), ("Gulls.".to_owned(), 6..6));
    go(&workspace, scene("untitled-scene"), cx);
    assert_eq!(prose(&workspace, cx), (PROSE.to_owned(), 5..5));
}

#[gpui::test]
fn only_so_many_editors_are_kept(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let ids: Vec<Slug> = workspace.update(cx, |ws, _| {
        let chapter = ws.project.structure.sections[0].id.clone();
        (0..MAX_KEPT + 3).map(|i| ws.project.create_scene(&chapter, &format!("Scene {i}")).unwrap()).collect()
    });
    for id in ids {
        go(&workspace, BinderRef::Scene(id), cx);
    }
    workspace.read_with(cx, |ws, _| assert_eq!(ws.kept.len(), MAX_KEPT));
}

#[gpui::test]
fn document_buttons_start_over_but_ordinary_visits_resume(cx: &mut TestAppContext) {
    let (_dir, _, workspace, cx) = setup(cx);
    let first = scene("untitled-scene");
    let second = scene("harbour");
    go(&workspace, second.clone(), cx);
    cx.simulate_input(PROSE);
    cx.run_until_parked();
    select(&workspace, 5..11, cx);
    go(&workspace, first.clone(), cx);
    let visit = |cx: &mut VisualTestContext| {
        workspace.update_in(cx, |ws, window, cx| ws.open_beginning(second.clone(), window, cx));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(prose(&workspace, cx), (PROSE.to_owned(), 0..0));
    };
    visit(cx);
    select(&workspace, 8..8, cx);
    go(&workspace, first.clone(), cx);
    cx.dispatch_action(crate::workspace::NextScene);
    cx.run_until_parked();
    assert_eq!(prose(&workspace, cx).1, 8..8);
    cx.dispatch_action(crate::workspace::Back);
    cx.run_until_parked();
    visit(cx);
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(prose(&workspace, cx).0, "");
}

#[gpui::test]
fn an_evicted_scene_starts_at_zero_on_a_document_visit(cx: &mut TestAppContext) {
    let (_dir, _, workspace, cx) = setup(cx);
    cx.simulate_input(PROSE);
    cx.run_until_parked();
    let ids: Vec<Slug> = workspace.update(cx, |ws, _| {
        let chapter = ws.project.structure.sections[0].id.clone();
        (0..=MAX_KEPT).map(|i| ws.project.create_scene(&chapter, &format!("Scene {i}")).unwrap()).collect()
    });
    for id in ids {
        go(&workspace, BinderRef::Scene(id), cx);
    }
    workspace.update_in(cx, |ws, window, cx| ws.open_beginning(scene("untitled-scene"), window, cx));
    cx.run_until_parked();
    assert_eq!(prose(&workspace, cx), (PROSE.to_owned(), 0..0));
}

#[gpui::test]
fn a_document_visit_replaces_the_saved_position_across_restart(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    {
        let (workspace, cx) = open(cx, &root, store.clone());
        cx.simulate_input(PROSE);
        cx.run_until_parked();
        go(&workspace, scene("harbour"), cx);
        workspace.update_in(cx, |ws, window, cx| {
            ws.open_beginning(scene("untitled-scene"), window, cx);
            ws.open_beginning(scene("harbour"), window, cx);
            ws.open_beginning(scene("untitled-scene"), window, cx);
        });
        cx.run_until_parked();
        workspace.update(cx, |ws, cx| ws.shutdown(cx));
    }
    let (workspace, cx) = open(cx, &root, store);
    assert_eq!(prose(&workspace, cx), (PROSE.to_owned(), 0..0));
}

#[gpui::test]
fn note_navigation_crosses_collapsed_folders_in_binder_order(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let folder = root.join("notes/Plans/Nested");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("First.md"), PROSE).unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    let first = BinderRef::Note(NotePath::new("Plans/Nested/First.md").unwrap());
    let ideas = BinderRef::Note(NotePath::new("Ideas.md").unwrap());
    go(&workspace, first.clone(), cx);
    cx.simulate_keystrokes("end shift-left");
    cx.run_until_parked();
    assert!(!prose(&workspace, cx).1.is_empty());
    go(&workspace, ideas.clone(), cx);
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(820.)));
    super::toolbar::click("nav-previous", cx);
    assert_eq!(prose(&workspace, cx), (PROSE.to_owned(), 0..0));
    super::toolbar::click("nav-next", cx);
    workspace.read_with(cx, |ws, _| assert_eq!(ws.pane.target(), Some(&ideas)));
}

#[gpui::test]
fn web_copy_page_bodies_and_stale_targets(cx: &mut TestAppContext) {
    use crate::editor::web::CopyWebAddress;
    let (_dir, root, ws, cx) = setup(cx);
    let url = "HTTPS://Example.test:443/é?q=1";
    let text = format!("[port]({url} \"map\")");
    for folder in ["notes", "research"] {
        fs::create_dir_all(root.join(folder)).unwrap();
        for name in ["plain.md", "sheet.md", "literal.txt"] {
            let page = format!("{folder}/{name}");
            let header = if name == "sheet.md" { "---\ntemplate: character\n---\n\n" } else { "" };
            fs::write(root.join(&page), format!("{header}{text}")).unwrap();
            ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
            go(&ws, BinderRef::Note(NotePath::page_path(&page).unwrap()), cx);
            let editor = ws.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
            editor.update(cx, |e, cx| e.state().update(cx, |s, cx| s.set_selected_range(1..5, cx)));
            let target = editor.read_with(cx, |e, cx| e.web_target(None, cx).unwrap());
            for key in ["menu", "shift-f10"] {
                cx.simulate_keystrokes(key);
                cx.run_until_parked();
                assert!(cx.debug_bounds("menu-item-Copy web address").is_some());
                cx.simulate_keystrokes("escape");
                cx.run_until_parked();
            }
            let point = editor.read_with(cx, |e, cx| e.state().read(cx).range_to_bounds(&(2..3)).unwrap().center());
            cx.simulate_mouse_down(point, gpui::MouseButton::Right, gpui::Modifiers::none());
            cx.simulate_mouse_up(point, gpui::MouseButton::Right, gpui::Modifiers::none());
            cx.run_until_parked();
            let item = cx.debug_bounds("menu-item-Copy web address").unwrap();
            cx.simulate_click(item.center(), gpui::Modifiers::none());
            cx.run_until_parked();
            cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), url));
            cx.dispatch_action(CopyWebAddress);
            cx.update(|_, cx| assert_eq!(cx.read_from_clipboard(), Some(gpui::ClipboardItem::new_string(url.into()))));
            assert_eq!(prose(&ws, cx), (text.clone(), 1..5));
            cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("unchanged".into())));
            editor.update(cx, |e, cx| e.state().update(cx, |s, cx| s.set_selected_range(2..4, cx)));
            editor.update(cx, |e, cx| e.copy_web(&target, cx));
            editor.update(cx, |e, cx| e.state().update(cx, |s, cx| s.set_selected_range(1..5, cx)));
            fs::write(root.join(&page), "changed").unwrap();
            editor.update(cx, |e, cx| e.copy_web(&target, cx));
            cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "unchanged"));
        }
    }
}
