//! Inline renaming in the binder: clicking the project title or an already
//! selected and open document, Codex entry, section, or note folder title.

use std::path::PathBuf;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px};
use longhand_core::{Project, Slug};

use super::{init, open_with_root as open};
use crate::binder::BinderRef;
use crate::ui_state::{BinderTab, UiStateStore};
use crate::workspace::Workspace;

fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Harbour").unwrap().root().to_path_buf();
    let mut project = Project::open(&root).unwrap();
    let chapter = project.structure.sections[0].id.clone();
    project.append_document(&chapter, "Dockside").unwrap();
    project.create_entity(&slug("character"), "Mara").unwrap();
    let folder = project.create_note_folder(None, "Act two").unwrap();
    project.create_note(Some(&folder), "Flood", None).unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_resize(gpui::size(px(1280.), px(900.)));
    cx.run_until_parked();
    (dir, root, workspace, cx)
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let at = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}")).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn clicking_project_title_renames_inline_and_escape_cancels(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    click("binder-title", cx);
    assert!(cx.debug_bounds("binder-title-input").is_some());
    cx.simulate_input("Temp Name");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("binder-title-input").is_none());
    ws.read_with(cx, |ws, _| assert_eq!(ws.project.title(), "Harbour"));

    click("binder-title", cx);
    cx.simulate_input("Tidewater");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("binder-title-input").is_none());
    ws.read_with(cx, |ws, _| assert_eq!(ws.project.title(), "Tidewater"));
    let manifest = std::fs::read_to_string(root.join("longhand.toml")).unwrap();
    assert!(manifest.contains("title = \"Tidewater\""), "{manifest}");

    // The gear button beside the title still opens Project settings.
    click("binder-novel-settings", cx);
    assert!(ws.read_with(cx, |ws, _| ws.novel_settings_view().is_some()));
}

#[gpui::test]
fn clicking_selected_scene_title_renames_inline(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    // First click selects and opens Dockside instead of renaming.
    click("binder-scene:dockside", cx);
    assert!(cx.debug_bounds("binder-rename-input").is_none());
    ws.read_with(cx, |ws, _| assert_eq!(ws.open_document_id(), Some(&slug("dockside"))));

    // Second click on the already-selected & open scene starts inline rename.
    click("binder-scene:dockside", cx);
    assert!(cx.debug_bounds("binder-rename-input").is_some());
    cx.simulate_input("Night Pier");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("binder-rename-input").is_none());
    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.project.document(&slug("dockside")).unwrap().meta().title, "Night Pier");
    });
}

#[gpui::test]
fn clicking_selected_codex_entry_renames_inline_and_updates_sheet(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    ws.update(cx, |ws, cx| {
        ws.set_binder_tab(BinderTab::Codex, cx);
        ws.binder.update(cx, |tree, cx| tree.expand(&"type:character".into(), cx));
    });
    cx.run_until_parked();

    click("binder-entity:mara", cx);
    assert!(cx.debug_bounds("binder-rename-input").is_none());
    ws.read_with(cx, |ws, _| assert_eq!(ws.pane.target(), Some(&BinderRef::Entity(slug("mara")))));

    click("binder-entity:mara", cx);
    assert!(cx.debug_bounds("binder-rename-input").is_some());
    cx.simulate_input("Maren");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("binder-rename-input").is_none());
    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.project.entity(&slug("mara")).unwrap().meta().name, "Maren");
    });
}

#[gpui::test]
fn clicking_selected_section_title_renames_inline(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    let chapter = ws.read_with(cx, |ws, _| ws.project.structure.sections[0].id.clone());
    let selector: &'static str = format!("binder-section:{chapter}").leak();

    click(selector, cx);
    assert!(cx.debug_bounds("binder-rename-input").is_none());
    ws.read_with(cx, |ws, _| assert_eq!(ws.pane.target(), Some(&BinderRef::Section(chapter.clone()))));

    click(selector, cx);
    assert!(cx.debug_bounds("binder-rename-input").is_some());
    cx.simulate_input("Arrival");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("binder-rename-input").is_none());
    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.project.structure.section(&chapter).unwrap().title, "Arrival");
    });
}

#[gpui::test]
fn clicking_selected_note_folder_renames_inline(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    ws.update(cx, |ws, cx| ws.set_binder_tab(BinderTab::Notes, cx));
    cx.run_until_parked();

    click("binder-note-folder:Act two", cx);
    assert!(cx.debug_bounds("binder-rename-input").is_none());
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.binder.read(cx).selected_item().map(|i| i.id.as_ref()), Some("note-folder:Act two"));
    });

    click("binder-note-folder:Act two", cx);
    assert!(cx.debug_bounds("binder-rename-input").is_some());
    cx.simulate_input("Act three");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("binder-rename-input").is_none());
    assert!(root.join("notes/Act three/Flood.md").is_file());
    assert!(!root.join("notes/Act two").exists());
}
