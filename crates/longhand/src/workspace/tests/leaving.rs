//! Edits that can't be saved are never dropped without asking: leaving a
//! document in conflict, saving again after a failed write, and what the
//! inspector's unsaved edits do meanwhile.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::{Project, Slug};

use super::{SCENE, editor_text, init, open_with_root};
use crate::binder::{BinderRef, StoryView};
use crate::inspector::InspectorEvent;
use crate::story::StoryEvent;
use crate::ui_state::UiStateStore;
use crate::workspace::{AUTOSAVE_DELAY, SaveState, Workspace};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with two scenes, the first ("untitled-scene") open.
fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    project.append_document(&chapter, "Harbour").unwrap();
    let root = project.root().to_path_buf();
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn go_to(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.open_item(item, true, window, cx));
    cx.run_until_parked();
}

fn open_document(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, _| ws.open_document_id().map(|id| id.to_string()).unwrap_or_default())
}

fn asking(cx: &mut VisualTestContext) -> bool {
    cx.update(gpui_kit::component::WindowExt::has_active_dialog)
}

fn press(keys: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn pause(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
}

fn saved(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    workspace.read_with(cx, |ws, _| matches!(ws.pane.save_state, SaveState::Saved))
}

fn in_conflict(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    workspace.read_with(cx, |ws, _| matches!(ws.pane.save_state, SaveState::Conflict))
}

fn read(root: &Path) -> String {
    fs::read_to_string(root.join(SCENE)).unwrap()
}

/// Another program gives the scene a new title and prose.
fn change_outside(root: &Path) {
    fs::write(root.join(SCENE), "<html><head><template id='longhand'>id: untitled-scene\ntitle: Theirs\n</template></head><body><p>Theirs.\n</p></body></html>").unwrap();
}

/// Type a synopsis for `id` in the inspector.
fn edit_synopsis(workspace: &Entity<Workspace>, id: &str, synopsis: &str, cx: &mut VisualTestContext) {
    workspace.update(cx, |ws, cx| {
        let mut meta = ws.project.document(&slug(id)).unwrap().meta().clone();
        meta.synopsis = synopsis.into();
        ws.inspector.update(cx, |_, cx| cx.emit(InspectorEvent::DocumentMetaChanged(meta)));
    });
    cx.run_until_parked();
}

#[gpui::test]
fn leaving_a_document_in_conflict_asks_first(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_input("Mine.");
    change_outside(&root);
    go_to(&workspace, BinderRef::Document(slug("harbour")), cx);

    assert!(asking(cx), "asks before dropping the edits");
    assert_eq!(open_document(&workspace, cx), "untitled-scene");
    press("escape", cx);
    assert!(!asking(cx));
    assert_eq!(editor_text(&workspace, cx), "Mine.", "still there");
    assert!(in_conflict(&workspace, cx));

    // Keep mine settles it, and then nothing is asked.
    workspace.update(cx, |ws, cx| ws.keep_open(cx));
    assert!(read(&root).contains("Mine.</p>"));
    go_to(&workspace, BinderRef::Document(slug("harbour")), cx);
    assert!(!asking(cx));
    assert_eq!(open_document(&workspace, cx), "harbour");
}

#[gpui::test]
fn discarding_the_edits_opens_what_was_asked_for(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_input("Mine.");
    change_outside(&root);
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    go_to(&workspace, BinderRef::Document(slug("harbour")), cx);
    assert!(asking(cx));
    press("enter", cx);
    assert!(!asking(cx));
    assert_eq!(open_document(&workspace, cx), "harbour");
    assert!(saved(&workspace, cx));
    assert!(read(&root).contains("Theirs.\n</p>"), "their version is left alone");
}

#[cfg(unix)]
#[gpui::test]
fn a_failed_write_is_tried_again(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let (_dir, root, workspace, cx) = setup(cx);
    let scenes = root.join("manuscript/scenes");
    cx.simulate_input("Mine.");
    fs::set_permissions(&scenes, fs::Permissions::from_mode(0o555)).unwrap();
    press("ctrl-s", cx);
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, SaveState::Failed(_))));
    go_to(&workspace, BinderRef::View(StoryView::Timeline), cx);
    assert!(asking(cx), "still not written");
    press("escape", cx);

    fs::set_permissions(&scenes, fs::Permissions::from_mode(0o755)).unwrap();
    press("ctrl-s", cx);
    assert!(saved(&workspace, cx));
    assert!(read(&root).contains("Mine.</p>"), "{}", read(&root));
}

#[gpui::test]
fn keep_mine_writes_the_inspectors_edits(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    change_outside(&root);
    edit_synopsis(&workspace, "untitled-scene", "Mara arrives.", cx);
    pause(cx);
    assert!(in_conflict(&workspace, cx));
    assert!(!read(&root).contains("Mara arrives."));

    workspace.update(cx, |ws, cx| ws.keep_open(cx));
    assert!(saved(&workspace, cx));
    assert!(read(&root).contains("synopsis: Mara arrives."), "{}", read(&root));
}

#[gpui::test]
fn reload_drops_the_inspectors_edits(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    edit_synopsis(&workspace, "untitled-scene", "Mara arrives.", cx);
    change_outside(&root);
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    assert!(in_conflict(&workspace, cx));

    workspace.update_in(cx, |ws, window, cx| ws.reload_open(window, cx));
    cx.run_until_parked();
    cx.simulate_input("More. ");
    pause(cx);
    let text = read(&root);
    assert!(text.contains("title: Theirs") && text.contains("More. "), "{text}");
    assert!(!text.contains("Mara arrives."), "{text}");
}

/// In a story view the inspector edits a scene that isn't the open document.
#[gpui::test]
fn scenes_edited_from_a_story_view_conflict_too(cx: &mut TestAppContext) {
    for keep in [true, false] {
        let (_dir, root, workspace, cx) = setup(cx);
        go_to(&workspace, BinderRef::View(StoryView::Timeline), cx);
        workspace.update_in(cx, |ws, window, cx| {
            let view = ws.pane.open.as_ref().unwrap().doc.entity_id();
            let scene = BinderRef::Document(slug("untitled-scene"));
            ws.on_story_event(view, &StoryEvent::Selected(Some(scene)), window, cx);
        });
        edit_synopsis(&workspace, "untitled-scene", "Mara arrives.", cx);
        change_outside(&root);
        workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
        assert!(in_conflict(&workspace, cx));

        workspace.update_in(cx, |ws, window, cx| if keep { ws.keep_open(cx) } else { ws.reload_open(window, cx) });
        pause(cx);
        assert!(saved(&workspace, cx));
        let text = read(&root);
        let reopened = Project::open(&root).unwrap();
        assert_eq!(reopened.document(&slug("untitled-scene")).unwrap().prose(), "Theirs.\n");
        assert_eq!(text.contains("Mara arrives."), keep, "{text}");
    }
}
