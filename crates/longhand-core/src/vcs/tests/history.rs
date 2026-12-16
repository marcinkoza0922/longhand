//! Reading history and undoing an agent's commit.

use super::*;
use crate::vcs::history::{self, ChangeKind};
use crate::vcs::undo::{self, UndoAction};

fn commit(vcs: &mut Vcs, who: &Author) -> String {
    vcs.commit_all(None, who, &Versioning::default()).unwrap().commit.unwrap()
}

#[test]
fn log_of_the_project_and_of_a_file() {
    let (_dir, root, mut vcs) = setup();
    let first = commit(&mut vcs, &author());
    fs::write(root.join("notes.md"), "a note").unwrap();
    let second = commit(&mut vcs, &author());
    fs::write(root.join(SCENES_DIR).join("dockside.html"), "The ship came in late.").unwrap();
    let third = commit(&mut vcs, &Author::agent("claude-code"));

    let all = history::log(&root, None, 100).unwrap();
    let ids: Vec<&str> = all.commits.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, [third.as_str(), second.as_str(), first.as_str()]);
    assert!(!all.truncated);
    assert_eq!(all.commits[0].agent.as_deref(), Some("claude-code"));
    assert_eq!(all.commits[1].agent, None);
    assert_eq!(all.commits[2].summary, "Created project");

    let scene = history::log(&root, Some("manuscript/scenes/dockside.html"), 100).unwrap();
    let ids: Vec<&str> = scene.commits.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, [third.as_str(), first.as_str()], "the commit adding notes.md didn't touch the scene");

    let limited = history::log(&root, None, 2).unwrap();
    assert_eq!(limited.commits.len(), 2);
    assert!(limited.truncated);
}

#[test]
fn an_empty_repository_has_no_history() {
    let (_dir, root, _vcs) = setup();
    assert_eq!(history::log(&root, None, 10).unwrap(), history::Log::default());
}

#[test]
fn files_at_a_commit_and_its_changes() {
    let (_dir, root, mut vcs) = setup();
    let scene = "manuscript/scenes/dockside.html";
    let first = commit(&mut vcs, &author());
    fs::write(root.join(scene), "Changed.").unwrap();
    fs::write(root.join("notes.md"), "new").unwrap();
    fs::remove_file(root.join(".gitignore")).unwrap();
    let second = commit(&mut vcs, &author());

    assert_eq!(history::file_at(&root, &first, scene).unwrap().as_deref(), Some(&b"The ship came in."[..]));
    assert_eq!(history::file_at(&root, &second, scene).unwrap().as_deref(), Some(&b"Changed."[..]));
    assert_eq!(history::file_before(&root, &second, scene).unwrap().as_deref(), Some(&b"The ship came in."[..]));
    assert_eq!(history::file_before(&root, &first, scene).unwrap(), None, "a root commit has no parent");
    assert_eq!(history::file_at(&root, &first, "notes.md").unwrap(), None);

    let changes = history::changes(&root, &second).unwrap();
    let summary: Vec<(&str, ChangeKind)> = changes.iter().map(|c| (c.path.as_str(), c.kind)).collect();
    assert_eq!(
        summary,
        [(".gitignore", ChangeKind::Deleted), (scene, ChangeKind::Modified), ("notes.md", ChangeKind::Added)]
    );
    assert!(history::file_at(&root, "not-a-commit", scene).is_err());
}

#[test]
fn undoing_an_agent_task() {
    let (_dir, root, mut vcs) = setup();
    let scene_path = root.join(SCENES_DIR).join("dockside.html");
    fs::write(&scene_path, "<body><p>The ship came in on the evening tide.</p></body>").unwrap();
    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::write(root.join("codex/characters/mara.md"), "Mara, as the writer wrote her.").unwrap();
    fs::write(root.join("codex/characters/tom.md"), "Tom.").unwrap();
    commit(&mut vcs, &author());

    // The agent's task: adds a sheet, changes two, adds an annotation.
    fs::write(root.join("codex/characters/ivo.md"), "Ivo, added by the agent.").unwrap();
    fs::write(root.join("codex/characters/mara.md"), "Mara, rewritten by the agent.").unwrap();
    fs::write(root.join("codex/characters/tom.md"), "Tom, by the agent.").unwrap();
    fs::create_dir_all(root.join("annotations")).unwrap();
    let agent_note = r#"{"id":"a1","kind":"comment","author":"agent:claude-code","anchor":{"quote":"evening tide","type":"TextQuoteSelector"},"body":"Which tide?"}"#;
    fs::write(root.join("annotations/dockside.jsonl"), format!("{agent_note}\n")).unwrap();
    let task = commit(&mut vcs, &Author::agent("claude-code"));

    // Since then the writer edited Tom and replied with a comment of their own.
    fs::write(root.join("codex/characters/tom.md"), "Tom, edited by the writer since.").unwrap();
    let writer_note = r#"{"id":"w1","kind":"comment","author":"human","anchor":{"quote":"The ship","type":"TextQuoteSelector"},"body":"Name the ship."}"#;
    fs::write(root.join("annotations/dockside.jsonl"), format!("{agent_note}\n{writer_note}\n")).unwrap();

    let plan = undo::plan(&root, &task).unwrap();
    let action = |path: &str| plan.steps.iter().find(|s| s.path == path).map(|s| s.action.clone()).unwrap();
    assert_eq!(action("codex/characters/ivo.md"), UndoAction::Delete);
    assert_eq!(action("codex/characters/mara.md"), UndoAction::Restore(b"Mara, as the writer wrote her.".to_vec()));
    assert_eq!(action("codex/characters/tom.md"), UndoAction::Kept);
    let UndoAction::Merge(Some(merged)) = action("annotations/dockside.jsonl") else { panic!("merged") };
    let merged = String::from_utf8(merged).unwrap();
    assert!(merged.contains("\"w1\"") && !merged.contains("\"a1\""), "{merged}");
    assert_eq!(plan.kept().count(), 1);

    let written = plan.apply(&root).unwrap();
    assert_eq!(written.len(), 3);
    assert!(!root.join("codex/characters/ivo.md").exists());
    assert_eq!(fs::read_to_string(root.join("codex/characters/mara.md")).unwrap(), "Mara, as the writer wrote her.");
    assert_eq!(fs::read_to_string(root.join("codex/characters/tom.md")).unwrap(), "Tom, edited by the writer since.");

    // Planned again, everything is undone or kept.
    let again = undo::plan(&root, &task).unwrap();
    assert_eq!(again.writes().count(), 0);
}

#[test]
fn undo_removes_an_annotations_file_left_empty() {
    let (_dir, root, mut vcs) = setup();
    fs::write(root.join(SCENES_DIR).join("dockside.html"), "<body><p>The ship came in on the evening tide.</p></body>").unwrap();
    commit(&mut vcs, &author());
    fs::create_dir_all(root.join("annotations")).unwrap();
    let note = r#"{"id":"a1","kind":"comment","anchor":{"quote":"evening tide","type":"TextQuoteSelector"},"body":"Which tide?"}"#;
    fs::write(root.join("annotations/dockside.jsonl"), format!("{note}\n")).unwrap();
    let task = commit(&mut vcs, &Author::agent("claude-code"));
    // The writer resolved it since, so the file differs from the agent's.
    let resolved = note.replace("\"body\"", "\"status\":\"resolved\",\"body\"");
    fs::write(root.join("annotations/dockside.jsonl"), format!("{resolved}\n")).unwrap();

    let plan = undo::plan(&root, &task).unwrap();
    // Changed by the writer (resolved) and deleted by the undo: the writer's change wins.
    assert!(matches!(plan.steps[0].action, UndoAction::Merge(Some(_)) | UndoAction::Kept), "{plan:?}");

    // Unchanged since: restored to nothing, which deletes it.
    fs::write(root.join("annotations/dockside.jsonl"), format!("{note}\n")).unwrap();
    let plan = undo::plan(&root, &task).unwrap();
    assert_eq!(plan.steps[0].action, UndoAction::Delete);
}

#[test]
fn undo_anchors_annotations_to_the_restored_scene() {
    let (_dir, root, mut vcs) = setup();
    let scene = root.join(SCENES_DIR).join("dockside.html");
    fs::write(&scene, "<body><p>The ship came in on the evening tide.</p></body>").unwrap();
    commit(&mut vcs, &author());
    // The agent rewrites the scene and comments on its new words.
    fs::write(&scene, "<body><p>The ship came in on the morning fog.</p></body>").unwrap();
    fs::create_dir_all(root.join("annotations")).unwrap();
    let agent_note = r#"{"id":"a1","kind":"comment","anchor":{"quote":"morning fog","type":"TextQuoteSelector"},"body":"Why fog?"}"#;
    fs::write(root.join("annotations/dockside.jsonl"), format!("{agent_note}\n")).unwrap();
    let task = commit(&mut vcs, &Author::agent("claude-code"));
    // The writer comments since, so the annotations are merged, not restored.
    let writer_note = r#"{"id":"w1","kind":"comment","anchor":{"quote":"The ship","type":"TextQuoteSelector"},"body":"Name it."}"#;
    fs::write(root.join("annotations/dockside.jsonl"), format!("{agent_note}\n{writer_note}\n")).unwrap();

    let plan = undo::plan(&root, &task).unwrap();
    let action = |path: &str| plan.steps.iter().find(|s| s.path == path).map(|s| s.action.clone()).unwrap();
    let restored = b"<body><p>The ship came in on the evening tide.</p></body>".to_vec();
    assert_eq!(action("manuscript/scenes/dockside.html"), UndoAction::Restore(restored));
    let UndoAction::Merge(Some(merged)) = action("annotations/dockside.jsonl") else { panic!("merged: {plan:?}") };
    let merged = String::from_utf8(merged).unwrap();
    assert!(!merged.contains("\"a1\""), "{merged}");
    // The writer's comment is anchored to the prose as it will be: its
    // context is the evening tide, not the agent's fog.
    assert!(merged.contains("evening") && !merged.contains("morning"), "{merged}");
}
