//! Reading history and undoing an agent's commit.

use super::*;
use crate::vcs::history::{self, ChangeKind};
use crate::vcs::undo::{self, UndoAction};

#[test]
fn bookmark_restore_follows_parent_move_and_keeps_current_attachments() {
    use crate::items::{ItemPath, Section};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Novel");
    let mut project = crate::Project::create(&root, "Novel").unwrap();
    let folder = project.create_note_folder(None, "Maps").unwrap();
    let page = project.create_note(Some(&folder), "Port", None).unwrap();
    let mut vcs = Vcs::open_or_init(&root).unwrap();
    let a = "```longhand-web-v1\n{\"url\":\"https://example.test/a\"}\n```\nFirst";
    let b = concat!(
        "```longhand-web-v1\n{\"url\":\"https://example.test/b\"}\n",
        r#"{"id":"3dc30c85-d183-4a70-b778-4d8a877c99c6","text":"Tide","url":"https://example.test/a"}"#,
        "\n```\nSecond"
    );
    fs::write(project.note_file(&page), a).unwrap();
    let first = commit(&mut vcs, &author());
    fs::write(root.join("research/map.bin"), [1]).unwrap();
    project.refresh();
    project.attach_files(&page, &[ItemPath::parse("research/map.bin").unwrap()]).unwrap();
    fs::write(project.note_file(&page), b).unwrap();
    project.refresh();
    let second = commit(&mut vcs, &author());
    let moved = project.move_item(&folder, None, Section::Research).unwrap();
    commit(&mut vcs, &author());
    let page = page.moved(&folder, &moved).unwrap();
    let page = project.rename_note(&page, "Chart").unwrap();
    commit(&mut vcs, &author());
    let attached = project.attachments(&page).unwrap();
    project.detach_file(&page, *attached.first().unwrap()).unwrap();
    commit(&mut vcs, &author());
    for (revision, expected) in [(first, a), (second, b)] {
        assert_eq!(history::restore_document(&root, &revision, &page.to_project()).unwrap(), history::Restoration::Restored);
        let reopened = crate::Project::open(&root).unwrap();
        assert_eq!(reopened.note(&page).unwrap().to_text(), expected);
        assert!(reopened.attachments(&page).unwrap().is_empty());
        commit(&mut vcs, &author());
    }
}

#[test]
fn bookmark_restore_requires_compatible_valid_pages() {
    let (_dir, root, mut vcs) = setup();
    let path = "notes/Port.md";
    fs::create_dir_all(root.join("notes")).unwrap();
    let valid = "```longhand-web-v1\n{\"url\":\"https://example.test\"}\n```\nBody";
    let invalid = valid.replace("https:", "file:");
    for (before, after) in [("Body", valid), (valid, "Body"), (&invalid, valid), (valid, &invalid)] {
        fs::write(root.join(path), before).unwrap();
        vcs.commit_all(None, &author(), &Default::default()).unwrap();
        let revision = history::head_id(&root).unwrap();
        fs::write(root.join(path), after).unwrap();
        commit(&mut vcs, &author());
        assert_eq!(history::restore_document(&root, &revision, path).unwrap(), history::Restoration::InspectCopy);
        assert_eq!(fs::read_to_string(root.join(path)).unwrap(), after);
    }
}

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
fn undo_entry_feedback_keeps_later_comments_and_decisions() {
    use crate::review::Target;
    let dir = tempfile::tempdir().unwrap();
    let mut p = crate::Project::create(dir.path(), "Harbour").unwrap();
    let id = p.create_entity(&crate::Slug::new("character").unwrap(), "Mara").unwrap();
    let mut vcs = Vcs::open_or_init(dir.path()).unwrap();
    commit(&mut vcs, &author());
    let target = Target::Entry(id.clone());
    let key = p.comment(&target, "agent:jo", "Check").unwrap();
    p.comment(&target, "agent:jo", "Another").unwrap();
    let task = commit(&mut vcs, &Author::agent("jo"));
    p.resolve_thread(&key, true).unwrap();
    p.comment(&target, "human", "Later").unwrap();
    undo::plan(dir.path(), &task).unwrap().apply(dir.path()).unwrap();
    let reopened = crate::Project::open(dir.path()).unwrap();
    let notes = reopened.entry_annotations(&id).unwrap();
    assert_eq!(notes.iter().count(), 2);
    assert!(notes.iter().any(|(a, _)| a.body == "Later"));
    assert!(notes.iter().any(|(a, _)| a.status == crate::annotation::Status::Resolved));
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

#[test]
fn a_reused_path_does_not_revive_history_even_with_identical_content() {
    let (_dir, root, mut vcs) = setup();
    fs::create_dir(root.join("research")).unwrap();
    let path = "research/map.bin";
    let file = root.join(path);
    fs::write(&file, [0, 1, 2]).unwrap();
    let first = commit(&mut vcs, &author());
    fs::remove_file(&file).unwrap();
    commit(&mut vcs, &author());
    fs::write(&file, [0, 1, 2]).unwrap();
    assert!(history::log(&root, Some(path), 10).unwrap().commits.is_empty());
    let latest = commit(&mut vcs, &author());
    let log = history::log(&root, Some(path), 10).unwrap();
    assert_eq!(log.commits.len(), 1);
    assert_eq!(log.commits[0].id, latest);
    assert_eq!(history::restore_document(&root, &first, path).unwrap(), history::Restoration::InspectCopy);
}

#[test]
fn identical_files_stop_inference_in_both_directions_but_a_recorded_folder_move_wins() {
    for (old, new, known) in [(2, 1, false), (1, 2, false), (2, 2, true)] {
        let (_dir, root, mut vcs) = setup();
        for i in 0..old {
            let folder = root.join(format!("notes/old{i}"));
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("Plan.md"), "Same text").unwrap();
        }
        let initial = commit(&mut vcs, &author());
        for i in 0..old {
            fs::remove_file(root.join(format!("notes/old{i}/Plan.md"))).unwrap();
        }
        for i in 0..new {
            let folder = root.join(format!("notes/new{i}"));
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("Plan.md"), "Same text").unwrap();
        }
        let message = known.then(|| history::move_message("Moved notes", "notes/old1", "notes/new0"));
        vcs.commit_all(message.as_deref(), &author(), &Default::default()).unwrap();
        let log = history::log(&root, Some("notes/new0/Plan.md"), 10).unwrap();
        let version = log.commits[0].version.as_ref().unwrap();
        assert_eq!(version.ambiguous, !known);
        if known {
            assert_eq!(version.moved_from.as_deref(), Some("notes/old1/Plan.md"));
            assert_eq!(log.commits[1].id, initial);
        } else {
            assert_eq!(log.commits.len(), 1);
        }
    }
}

#[test]
fn a_binary_move_and_restore_keep_the_current_research_path() {
    let (_dir, root, mut vcs) = setup();
    fs::create_dir_all(root.join("research/maps")).unwrap();
    let old = "research/map";
    let new = "research/maps/chart.bin";
    fs::write(root.join(old), [0, 255, 100]).unwrap();
    let first = commit(&mut vcs, &author());
    fs::rename(root.join(old), root.join(new)).unwrap();
    commit(&mut vcs, &author());
    fs::write(root.join(new), [1, 2]).unwrap();
    commit(&mut vcs, &author());
    let log = history::log(&root, Some(new), 10).unwrap();
    assert_eq!(log.commits[1].version.as_ref().unwrap().moved_from.as_deref(), Some(old));
    assert_eq!(history::restore_document(&root, &first, new).unwrap(), history::Restoration::Restored);
    assert_eq!(fs::read(root.join(new)).unwrap(), [0, 255, 100]);
    assert!(!root.join(old).exists());
}
