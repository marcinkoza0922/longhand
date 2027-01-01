//! Deleting never drops edits that aren't in the history: a document whose
//! edits can't be saved asks about them before it asks about deleting.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext, VisualTestContext};
use gpui_kit::component::WindowExt as _;
use longhand_core::{Project, Slug};

use super::{SCENE, editor_text, init, open_with_root};
use crate::binder::{BinderRef, StoryView};
use crate::inspector::InspectorEvent;
use crate::story::StoryEvent;
use crate::ui_state::UiStateStore;
use crate::workspace::{SaveState, Workspace};

const TOBIN: &str = "codex/characters/tobin.md";
const WEDDING: &str = "codex/events/the-wedding.md";
const CALDER: &str = "codex/calendars/calder.toml";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    for (path, text) in [
        (TOBIN, "---\nid: tobin\ntype: character\nname: Tobin\n---\n\nA boatman.\n"),
        (WEDDING, "---\nid: the-wedding\ntype: event\nname: The wedding\n---\n"),
        (CALDER, "name = \"Calder\"\n\n[[month]]\nname = \"Thaw\"\ndays = 365\n"),
    ] {
        fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
        fs::write(root.join(path), text).unwrap();
    }
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn ask_to_delete(workspace: &Entity<Workspace>, item: &BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.ask_to_delete(item.clone(), window, cx));
    cx.run_until_parked();
}

fn asking(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.has_active_dialog(cx))
}

fn press(keys: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

/// What the last commit has of `path`.
fn committed(root: &Path, path: &str) -> String {
    let head = longhand_core::vcs::history::head_id(root).unwrap();
    String::from_utf8(longhand_core::vcs::history::file_at(root, &head, path).unwrap().unwrap()).unwrap()
}

#[gpui::test]
fn a_scene_in_conflict_asks_about_its_edits_first(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let scene = BinderRef::Document(slug("untitled-scene"));
    cx.simulate_input("Mine.");
    fs::write(root.join(SCENE), "<html><head><template id='longhand'>id: untitled-scene\ntitle: Theirs\n</template></head><body><p>Theirs.\n</p></body></html>").unwrap();

    ask_to_delete(&workspace, &scene, cx);
    press("escape", cx);
    assert!(!asking(cx), "cancelling asks nothing more");
    assert!(root.join(SCENE).exists());
    assert_eq!(editor_text(&workspace, cx), "Mine.", "still there");

    // Giving up the edits, then deleting.
    ask_to_delete(&workspace, &scene, cx);
    press("enter", cx);
    assert!(asking(cx), "now asks whether to delete");
    assert!(root.join(SCENE).exists());
    press("enter", cx);
    assert!(!asking(cx));
    assert!(!root.join(SCENE).exists());
    assert!(committed(&root, SCENE).contains("Theirs.\n</p>"));
}

#[gpui::test]
fn saved_edits_are_in_the_history(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_input("Mine.");
    ask_to_delete(&workspace, &BinderRef::Document(slug("untitled-scene")), cx);
    press("enter", cx);
    assert!(!asking(cx), "only asked once");
    assert!(!root.join(SCENE).exists());
    assert!(committed(&root, SCENE).contains("Mine.</p>"));
}

/// The file changes while the dialog is open.
#[gpui::test]
fn a_conflict_found_at_the_last_moment_stops_it(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_input("Mine.");
    ask_to_delete(&workspace, &BinderRef::Document(slug("untitled-scene")), cx);
    workspace.update(cx, |ws, _| ws.pane.save_state = SaveState::Conflict);
    press("enter", cx);
    assert!(root.join(SCENE).exists());
    let notice = workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string())).unwrap_or_default();
    assert!(notice.contains("wasn't deleted: it has edits that can't be saved"), "{notice:?}");
}

#[gpui::test]
fn deleting_a_type_asks_even_though_its_schema_is_a_setting(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let id = workspace.update(cx, |ws, cx| {
        let id = ws.project.create_entity_subtype(&slug("location"), "City").unwrap();
        ws.codex_changed(cx);
        id
    });
    let item = BinderRef::EntityType(id.clone());
    let path = root.join(format!("codex/types/{id}.toml"));
    ask_to_delete(&workspace, &item, cx);
    assert!(asking(cx));
    press("escape", cx);
    assert!(path.exists());
    ask_to_delete(&workspace, &item, cx);
    press("enter", cx);
    assert!(!path.exists());
}

#[gpui::test]
fn every_kind_of_document_asks(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    for (path, item) in [
        (TOBIN, BinderRef::Entity(slug("tobin"))),
        (WEDDING, BinderRef::Entity(slug("the-wedding"))),
        (CALDER, BinderRef::Calendar(slug("calder"))),
    ] {
        for state in [SaveState::Conflict, SaveState::Failed("disk full".into())] {
            workspace.update_in(cx, |ws, window, cx| ws.open_item(item.clone(), true, window, cx));
            cx.run_until_parked();
            let is_codex = matches!(item, BinderRef::Entity(_));
            let failed = matches!(state, SaveState::Failed(_));
            workspace.update(cx, |ws, _| ws.pane.save_state = state);
            ask_to_delete(&workspace, &item, cx);
            assert!(asking(cx));
            press("enter", cx);
            // Non-Codex saves that failed are retried; Codex entries are never
            // autosaved, so leaving/deleting prompts first.
            let should_still_ask = is_codex || !failed;
            assert_eq!(asking(cx), should_still_ask, "{path}");
            if !should_still_ask {
                assert!(!root.join(path).exists(), "{path}");
            } else {
                press("escape", cx);
                assert!(root.join(path).exists(), "{path}");
            }
        }
    }
}

/// The open document is in conflict; the one deleted is another.
#[gpui::test]
fn another_documents_edits_dont_matter(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, _| ws.pane.save_state = SaveState::Conflict);
    ask_to_delete(&workspace, &BinderRef::Entity(slug("tobin")), cx);
    press("enter", cx);
    assert!(!asking(cx), "only asked once");
    assert!(!root.join(TOBIN).exists());
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, SaveState::Conflict), "still in conflict"));
}

/// In a story view the inspector edits a scene that isn't the open document.
#[gpui::test]
fn a_scene_edited_from_a_story_view_asks(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let scene = BinderRef::Document(slug("untitled-scene"));
    workspace.update_in(cx, |ws, window, cx| {
        ws.open_item(BinderRef::View(StoryView::Timeline), true, window, cx);
        let view = ws.pane.open.as_ref().unwrap().doc.entity_id();
        ws.on_story_event(view, &StoryEvent::Selected(Some(scene.clone())), window, cx);
    });
    cx.run_until_parked();
    workspace.update(cx, |ws, cx| {
        let mut meta = ws.project.document(&slug("untitled-scene")).unwrap().meta().clone();
        meta.synopsis = "Mara arrives.".into();
        ws.inspector.update(cx, |_, cx| cx.emit(InspectorEvent::DocumentMetaChanged(meta)));
    });
    cx.run_until_parked();
    fs::write(root.join(SCENE), "<html><head><template id='longhand'>id: untitled-scene\ntitle: Theirs\n</template></head><body><p>Theirs.\n</p></body></html>").unwrap();

    ask_to_delete(&workspace, &scene, cx);
    press("enter", cx);
    assert!(asking(cx), "asked about the edits, now about deleting");
    press("enter", cx);
    assert!(!root.join(SCENE).exists());
}
