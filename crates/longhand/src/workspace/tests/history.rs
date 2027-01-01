//! The History tab: listing commits, restoring a version, undoing an agent
//! task.

use std::fs;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::vcs::{Author, Vcs};

use super::{SCENE, editor_text, head_summary, setup};
use crate::binder::BinderRef;
use crate::history_view::HistoryScope;
use crate::workspace::{ShowHistory, Workspace};

fn type_and_commit(text: &str, workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    cx.simulate_input(text);
    cx.run_until_parked();
    workspace.update(cx, |ws, cx| ws.commit_blocking(None, cx));
    cx.run_until_parked();
}

fn summaries(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    workspace.read_with(cx, |ws, cx| ws.history_view.read(cx).history_commits().iter().map(|c| c.summary.clone()).collect())
}

fn select(index: usize, workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    workspace.update(cx, |ws, cx| ws.history_view.update(cx, |view, cx| view.select(index, cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn narrow_history_shows_a_full_width_comparison(cx: &mut TestAppContext) {
    use gpui::{Modifiers, px, size};

    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_keystrokes("ctrl-alt-i");
    cx.run_until_parked();
    type_and_commit("Harbour.", &workspace, cx);
    cx.simulate_resize(size(px(800.), px(690.)));
    cx.dispatch_action(ShowHistory);
    cx.run_until_parked();
    let comparison = cx.debug_bounds("comparison").unwrap();
    let controls = cx.debug_bounds("history-compare").unwrap();
    assert!(controls.size.width >= px(295.) && controls.right() <= comparison.right());
    let back = cx.debug_bounds("back-to-list").unwrap().center();
    cx.simulate_click(back, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("history-row-0").is_some());
    let first = cx.debug_bounds("history-row-0").unwrap().center();
    cx.simulate_click(first, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("history-compare").is_some());
}

#[gpui::test]
fn history_lists_the_open_scene_and_the_whole_project(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| ws.commit_blocking(None, cx));
    type_and_commit("The ship came in.", &workspace, cx);
    fs::write(root.join("notes/idea.md"), "An idea.").unwrap();
    workspace.update(cx, |ws, cx| ws.commit_blocking(Some("Noted an idea".into()), cx));

    cx.dispatch_action(ShowHistory);
    cx.run_until_parked();
    let scene = summaries(&workspace, cx);
    assert_eq!(scene.len(), 2, "the note's commit didn't change the scene: {scene:?}");
    assert_eq!(scene.last().map(String::as_str), Some("Created project"));

    cx.simulate_keystrokes("s");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| assert_eq!(ws.history_view.read(cx).scope(), HistoryScope::Project));
    let all = summaries(&workspace, cx);
    assert_eq!(all.len(), 3);
    assert_eq!(all.first().map(String::as_str), Some("Noted an idea"));
}

#[gpui::test]
fn restoring_an_earlier_version(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    type_and_commit("The ship came in.", &workspace, cx);
    type_and_commit(" Then it sank.", &workspace, cx);
    assert!(editor_text(&workspace, cx).ends_with("Then it sank."));

    cx.dispatch_action(ShowHistory);
    cx.run_until_parked();
    select(1, &workspace, cx);
    let (commit, doc) = workspace.read_with(cx, |ws, cx| ws.history_view.read(cx).selected_history()).unwrap();
    let doc = doc.expect("This document lists the scene");
    assert_eq!(doc.path, SCENE);
    workspace.update_in(cx, |ws, window, cx| ws.restore_version(&commit.id, &doc, "then", window, cx));
    cx.run_until_parked();

    assert!(fs::read_to_string(root.join(SCENE)).unwrap().contains("The ship came in.</p>"));
    assert_eq!(head_summary(&root), "Restored scene Untitled scene to then");
    // The version restored over is kept: it's the commit before.
    assert_eq!(summaries(&workspace, cx).len(), 4, "{:?}", summaries(&workspace, cx));
    workspace.update_in(cx, |ws, window, cx| {
        ws.open_item(BinderRef::Document(longhand_core::Slug::new("untitled-scene").unwrap()), true, window, cx);
    });
    cx.run_until_parked();
    let text = editor_text(&workspace, cx);
    assert!(text.ends_with("The ship came in."), "the editor shows the restored version: {text}");
}

#[gpui::test]
fn undoing_an_agent_task(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| ws.commit_blocking(None, cx));
    // An agent adds a character, in a commit of its own (as the MCP server makes them).
    let sheet = root.join("codex/characters/ivo.md");
    fs::create_dir_all(sheet.parent().unwrap()).unwrap();
    fs::write(&sheet, "---\nid: ivo\ntype: character\nname: Ivo\nprovenance: agent\n---\n").unwrap();
    let mut vcs = Vcs::open_or_init(&root).unwrap();
    let limits = longhand_core::manifest::Versioning::default();
    vcs.commit_paths(&["codex/characters/ivo.md"], "Build the Codex", &Author::agent("claude-code"), None, &limits).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));

    cx.dispatch_action(ShowHistory);
    workspace.update(cx, |ws, cx| ws.history_view.update(cx, |v, cx| v.set_scope(HistoryScope::Project, cx)));
    cx.run_until_parked();
    let (commit, _) = workspace.read_with(cx, |ws, cx| ws.history_view.read(cx).selected_history()).unwrap();
    assert_eq!(commit.agent.as_deref(), Some("claude-code"));

    let plan = longhand_core::vcs::undo::plan(&root, &commit.id).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.undo_agent_task(&plan, window, cx));
    cx.run_until_parked();
    assert!(!sheet.exists());
    assert!(workspace.read_with(cx, |ws, _| ws.project.entity(&longhand_core::Slug::new("ivo").unwrap()).is_none()));
    assert_eq!(head_summary(&root), "Undid agent task: Build the Codex");
}

#[gpui::test]
fn undo_keeps_a_file_changed_while_the_dialog_was_open(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| ws.commit_blocking(None, cx));
    let sheet = root.join("codex/characters/ivo.md");
    fs::create_dir_all(sheet.parent().unwrap()).unwrap();
    fs::write(&sheet, "---\nid: ivo\ntype: character\nname: Ivo\nprovenance: agent\n---\n").unwrap();
    let mut vcs = Vcs::open_or_init(&root).unwrap();
    let limits = longhand_core::manifest::Versioning::default();
    let agent = Author::agent("claude-code");
    let out = vcs.commit_paths(&["codex/characters/ivo.md"], "Build the Codex", &agent, None, &limits).unwrap();
    let task = out.commit.unwrap();

    // The plan shown deletes the sheet; then the agent writes it again.
    let shown = longhand_core::vcs::undo::plan(&root, &task).unwrap();
    assert_eq!(shown.writes().count(), 1);
    let rewritten = "---\nid: ivo\ntype: character\nname: Ivo Brand\nprovenance: agent\n---\n";
    fs::write(&sheet, rewritten).unwrap();

    workspace.update_in(cx, |ws, window, cx| ws.undo_agent_task(&shown, window, cx));
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(&sheet).unwrap(), rewritten, "the newer edit is kept");
}

#[gpui::test]
fn note_history_follows_moves_through_three_folders(cx: &mut TestAppContext) {
    use longhand_core::note::NotePath;
    use crate::binder::BinderRef;
    let (_dir, root, workspace, cx) = setup(cx);
    let mut note = workspace.update(cx, |ws, cx| {
        let note = ws.project.create_note(None, "Tide", None).unwrap();
        ws.project.save_note(&note, None, "Before").unwrap();
        ws.commit_blocking(Some("Original note".into()), cx);
        note
    });
    workspace.update_in(cx, |ws, window, cx| ws.open_item(BinderRef::Note(note.clone()), true, window, cx));
    for name in ["Quay", "Wharf", "Docks"] {
        workspace.update(cx, |ws, cx| {
            let folder = ws.project.create_note_folder(None, name).unwrap();
            ws.move_note_into(&note, Some(&folder), cx);
        });
        note = NotePath::new(format!("{name}/Tide.md")).unwrap();
    }
    cx.run_until_parked();
    cx.dispatch_action(ShowHistory);
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let rows = ws.history_view.read(cx).history_commits();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows.last().unwrap().summary, "Original note");
        assert!(rows[0].message.contains("Longhand-Move:"));
        let paths: Vec<_> = rows.iter().map(|row| row.version.as_ref().unwrap().path.as_str()).collect();
        assert_eq!(paths, ["notes/Docks/Tide.md", "notes/Wharf/Tide.md", "notes/Quay/Tide.md", "notes/Tide.md"]);
    });
    assert_eq!(fs::read_to_string(root.join(note.to_project())).unwrap(), "Before");
}

#[gpui::test]
fn restore_across_id_changes_reloads_the_open_scene(cx: &mut TestAppContext) {
    use longhand_core::Slug;
    let (_dir, root, workspace, cx) = setup(cx);
    type_and_commit("The original.", &workspace, cx);
    let slug = |id: &str| Slug::new(id).unwrap();
    workspace.update(cx, |ws, cx| {
        ws.change_document_id(&slug("untitled-scene"), &slug("port"), cx).unwrap();
        ws.change_document_id(&slug("port"), &slug("quay"), cx).unwrap();
    });
    type_and_commit(" More text.", &workspace, cx);
    cx.dispatch_action(ShowHistory);
    cx.run_until_parked();
    select(3, &workspace, cx);
    let (row, doc) = workspace.read_with(cx, |ws, cx| ws.history_view.read(cx).selected_history()).unwrap();
    assert_eq!(row.version.unwrap().path, SCENE);
    let doc = doc.unwrap();
    assert_eq!(doc.path, "manuscript/scenes/quay.html");
    workspace.update_in(cx, |ws, window, cx| ws.restore_version(&row.id, &doc, "then", window, cx));
    cx.run_until_parked();
    assert!(!root.join(SCENE).exists());
    assert!(fs::read_to_string(root.join(&doc.path)).unwrap().contains("id: quay"));
    workspace.update_in(cx, |ws, window, cx| ws.open_item(BinderRef::Document(slug("quay")), true, window, cx));
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "The original.");
}
