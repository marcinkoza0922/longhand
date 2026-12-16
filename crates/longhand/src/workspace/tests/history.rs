//! The History tab: listing commits, restoring a version, undoing an agent
//! task.

use std::fs;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::vcs::{Author, Vcs};

use super::{SCENE, editor_text, head_summary, setup};
use crate::bottom_panel::HistoryScope;
use crate::workspace::{ShowHistory, Workspace};

fn type_and_commit(text: &str, workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    cx.simulate_input(text);
    cx.run_until_parked();
    workspace.update(cx, |ws, cx| ws.commit_blocking(None, cx));
    cx.run_until_parked();
}

fn summaries(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    workspace.read_with(cx, |ws, cx| ws.bottom_panel.read(cx).history_commits().iter().map(|c| c.summary.clone()).collect())
}

fn select(index: usize, workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    workspace.update(cx, |ws, cx| ws.bottom_panel.update(cx, |panel, cx| panel.select_history(index, cx)));
    cx.run_until_parked();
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

    workspace.update(cx, |ws, cx| ws.bottom_panel.update(cx, |p, cx| p.set_history_scope(HistoryScope::Project, cx)));
    cx.run_until_parked();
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
    let (commit, doc) = workspace.read_with(cx, |ws, cx| ws.bottom_panel.read(cx).selected_history()).unwrap();
    let doc = doc.expect("This document lists the scene");
    assert_eq!(doc.path, SCENE);
    workspace.update_in(cx, |ws, window, cx| ws.restore_version(&commit.id, &doc, "then", window, cx));
    cx.run_until_parked();

    let text = editor_text(&workspace, cx);
    assert!(text.ends_with("The ship came in."), "the editor shows the restored version: {text}");
    assert!(fs::read_to_string(root.join(SCENE)).unwrap().contains("The ship came in.</p>"));
    assert_eq!(head_summary(&root), "Restored scene Untitled scene to then");
    // The version restored over is kept: it's the commit before.
    assert_eq!(summaries(&workspace, cx).len(), 4, "{:?}", summaries(&workspace, cx));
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
    workspace.update(cx, |ws, cx| ws.bottom_panel.update(cx, |p, cx| p.set_history_scope(HistoryScope::Project, cx)));
    cx.run_until_parked();
    let (commit, _) = workspace.read_with(cx, |ws, cx| ws.bottom_panel.read(cx).selected_history()).unwrap();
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
