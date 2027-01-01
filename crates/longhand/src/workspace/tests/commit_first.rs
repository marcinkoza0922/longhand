//! Deleting, replacing all, restoring and undoing commit the project as it
//! is first, and do nothing if that commit fails.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext, VisualTestContext};
use gpui_kit::component::WindowExt as _;
use longhand_core::Slug;
use longhand_core::vcs::{Author, Vcs};

use super::{SCENE, init, open_with_root as open};
use crate::history_view::HistoryScope;
use crate::ui_state::UiStateStore;
use crate::workspace::{ShowHistory, UndoAgentTask, Workspace};

const TOBIN: &str = "codex/characters/tobin.md";
const WEDDING: &str = "codex/events/the-wedding.md";
const CALDER: &str = "codex/calendars/calder.toml";
const SUBTYPE: &str = "codex/types/location-city.toml";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with one of everything that can be deleted, committed, and
/// then a saved edit to the scene that isn't.
fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    for (path, text) in [
        (TOBIN, "---\nid: tobin\ntype: character\nname: Tobin\n---\n\nA boatman.\n"),
        (WEDDING, "---\nid: the-wedding\ntype: event\nname: The wedding\n---\n"),
        (CALDER, "name = \"Calder\"\n\n[[month]]\nname = \"Thaw\"\ndays = 365\n"),
        (SUBTYPE, "name = \"City\"\nplural = \"cities\"\nparent = \"location\"\n"),
    ] {
        fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
        fs::write(root.join(path), text).unwrap();
    }
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    workspace.update(cx, |ws, cx| assert!(ws.commit_blocking(None, cx)));
    cx.simulate_input("Calder waited.");
    workspace.update(cx, |ws, cx| ws.save_now(cx));
    cx.run_until_parked();
    (dir, root, workspace, cx)
}

/// Run `action` while another program holds git's locks, so commits fail but
/// the history can be read, confirming the dialog it asks in, if any;
/// returns what the status bar says then.
fn while_locked(
    root: &Path,
    workspace: &Entity<Workspace>,
    cx: &mut VisualTestContext,
    action: impl FnOnce(&mut Workspace, &mut gpui::Window, &mut gpui::Context<Workspace>),
) -> String {
    let head = fs::read_to_string(root.join(".git/HEAD")).unwrap();
    let branch = head.trim().strip_prefix("ref: ").unwrap();
    let locks = [root.join(".git/HEAD.lock"), root.join(format!(".git/{branch}.lock"))];
    for lock in &locks {
        fs::write(lock, "").unwrap();
    }
    workspace.update_in(cx, |ws, window, cx| {
        ws.notice = None;
        action(ws, window, cx);
    });
    cx.run_until_parked();
    if cx.update(|window, cx| window.has_active_dialog(cx)) {
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    }
    for lock in &locks {
        fs::remove_file(lock).unwrap();
    }
    workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string())).unwrap_or_default()
}

#[gpui::test]
fn nothing_is_deleted_if_the_commit_before_fails(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    type Delete = fn(&mut Workspace, &mut gpui::Window, &mut gpui::Context<Workspace>);
    let deletes: [(&str, Delete); 5] = [
        (SCENE, |ws, _, cx| ws.delete_document(&slug("untitled-scene"), cx)),
        (TOBIN, |ws, window, cx| ws.delete_entity(slug("tobin"), window, cx)),
        (SUBTYPE, |ws, window, cx| ws.delete_entity_type(slug("location-city"), window, cx)),
        (WEDDING, |ws, window, cx| ws.delete_entity(slug("the-wedding"), window, cx)),
        (CALDER, |ws, window, cx| ws.delete_calendar(slug("calder"), window, cx)),
    ];
    for (path, delete) in deletes {
        let notice = while_locked(&root, &workspace, cx, delete);
        assert!(root.join(path).is_file(), "{path} was deleted");
        assert!(notice.contains("wasn't deleted"), "{path}: {notice:?}");
    }
    workspace.read_with(cx, |ws, _| assert!(ws.open_document_id().is_some(), "the scene stays open"));

    // Once it can be committed again, deleting works, and the history has it.
    workspace.update(cx, |ws, cx| ws.delete_document(&slug("untitled-scene"), cx));
    assert!(!root.join(SCENE).exists());
    let head = longhand_core::vcs::history::head_id(&root).unwrap();
    let kept = longhand_core::vcs::history::file_at(&root, &head, SCENE).unwrap().unwrap();
    assert!(String::from_utf8(kept).unwrap().contains("Calder waited.</p>"));
}

#[gpui::test]
fn nothing_is_replaced_if_the_commit_before_fails(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let panel = workspace.read_with(cx, |ws, _| ws.search.panel.clone());
    cx.update(|window, cx| {
        panel.update(cx, |p, cx| {
            p.set_query("calder", window, cx);
            p.set_replacement("Kaderly", window, cx);
        });
    });
    let notice = while_locked(&root, &workspace, cx, |ws, window, cx| ws.replace_all(window, cx));
    assert!(notice.contains("Nothing was replaced"), "{notice:?}");
    workspace.update(cx, |ws, cx| ws.save_now(cx));
    assert!(fs::read_to_string(root.join(SCENE)).unwrap().contains("Calder waited.</p>"));
}

#[gpui::test]
fn nothing_is_restored_if_the_commit_before_fails(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.dispatch_action(ShowHistory);
    cx.run_until_parked();
    let (commit, doc) = workspace.read_with(cx, |ws, cx| ws.history_view.read(cx).selected_history()).unwrap();
    let doc = doc.expect("This document lists the scene");
    let notice = while_locked(&root, &workspace, cx, |ws, window, cx| {
        ws.restore_version(&commit.id, &doc, "then", window, cx);
    });
    assert!(notice.contains("wasn't restored"), "{notice:?}");
    assert!(fs::read_to_string(root.join(SCENE)).unwrap().contains("Calder waited.</p>"));
}

#[gpui::test]
fn an_agents_task_isnt_undone_if_the_commit_before_fails(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let sheet = root.join("codex/characters/ivo.md");
    fs::write(&sheet, "---\nid: ivo\ntype: character\nname: Ivo\nprovenance: agent\n---\n").unwrap();
    let mut vcs = Vcs::open_or_init(&root).unwrap();
    let limits = longhand_core::manifest::Versioning::default();
    let agent = Author::agent("claude-code");
    vcs.commit_paths(&["codex/characters/ivo.md"], "Build the Codex", &agent, None, &limits).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.dispatch_action(ShowHistory);
    workspace.update(cx, |ws, cx| ws.history_view.update(cx, |p, cx| p.set_scope(HistoryScope::Project, cx)));
    cx.run_until_parked();

    let notice = while_locked(&root, &workspace, cx, |ws, window, cx| ws.on_undo_agent_task(&UndoAgentTask, window, cx));
    assert!(notice.contains("Nothing was undone"), "{notice:?}");
    assert!(sheet.is_file());
}
