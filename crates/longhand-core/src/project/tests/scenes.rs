//! Creating and opening a project, and its scenes and chapters.

use super::*;

#[test]
fn create_then_open() {
    let (_dir, project) = temp_project();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    let chapter = project.chapters().next().unwrap().id.clone();
    let scene = project.structure.documents().next().unwrap().clone();
    assert_eq!(project.chapters().count(), 1);
    assert_eq!(scene.as_str(), "untitled-scene");
    assert_eq!(project.document_parent(&scene).unwrap().id, chapter);

    let reopened = Project::open(project.root().join(MANIFEST_FILE)).unwrap();
    assert_eq!(reopened.manifest.id, project.manifest.id);
    assert_eq!(reopened.structure, project.structure);
    assert_eq!(reopened.entity_types().count(), entity::DEFAULT_TYPES.len());
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
}

#[test]
fn refuses_non_empty_dir() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("x"), "").unwrap();
    assert!(matches!(Project::create(dir.path(), "X"), Err(Error::AlreadyExists(_))));
}

#[test]
fn save_prose_round_trips() {
    let (_dir, mut project) = temp_project();
    let id = project.structure.documents().next().unwrap().clone();
    project.save_document_prose(&id, "The ship came in on the *evening* tide.\n").unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.document(&id).unwrap().prose(), "The ship came in on the *evening* tide.\n");
    assert_eq!(reopened.manuscript_word_count(), 8);
}

#[test]
fn unique_scene_ids() {
    let (_dir, mut project) = temp_project();
    let ch = project.structure.sections[0].id.clone();
    let id = project.append_document(&ch, "Untitled scene").unwrap();
    assert_eq!(id.as_str(), "untitled-scene-2");
}

#[test]
fn broken_files_are_reported_not_fatal() {
    let (_dir, project) = temp_project();
    let root = project.root().to_path_buf();
    fs::write(root.join(SCENES_DIR).join("broken.html"), "---\nid: [unclosed\n---\nText").unwrap();
    fs::write(root.join(SCENES_DIR).join("Bad Name.html"), "x").unwrap();
    fs::write(root.join(SCENES_DIR).join("loose.html"), "<article><p>No details here.</p></article>").unwrap();
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.problems.len(), 2, "{:?}", reopened.problems);
    let loose = Slug::new("loose").unwrap();
    assert_eq!(reopened.unplaced_documents(), vec![&loose]);
    // Nothing was rewritten.
    let broken = fs::read_to_string(root.join(SCENES_DIR).join("broken.html")).unwrap();
    assert_eq!(broken, "---\nid: [unclosed\n---\nText");
}

#[test]
fn create_commits_the_new_project() {
    let (_dir, project) = temp_project();
    let repo = gix::open(project.root()).unwrap();
    let head = repo.head_commit().unwrap();
    assert_eq!(head.message().unwrap().summary().to_string(), "Created project");
}

#[test]
fn refuses_to_overwrite_changes_made_on_disk() {
    let (_dir, mut project) = temp_project();
    let id = project.structure.documents().next().unwrap().clone();
    let path = project.document_path(&id);
    fs::write(&path, "<html><head><template id='longhand'>id: untitled-scene\ntitle: Untitled scene\n</template></head><body><p>Written elsewhere.\n</p></body></html>").unwrap();

    let err = project.save_document_prose(&id, "Mine.").unwrap_err();
    assert!(matches!(err, Error::ChangedOnDisk(_)), "{err}");
    assert!(fs::read_to_string(&path).unwrap().contains("Written elsewhere."));

    project.reload_document(&id).unwrap();
    assert_eq!(project.document(&id).unwrap().prose(), "Written elsewhere.\n");
    assert_eq!(project.document_word_count(&id), 2);
    project.save_document_prose(&id, "Mine now.").unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("Mine now.</p>"));
}

#[test]
fn structure_editing() {
    let (_dir, mut project) = temp_project();
    let one = project.chapters().next().unwrap().id.clone();
    let a = project.structure.documents().next().unwrap().clone();
    let two = project.create_chapter("Chapter 2").unwrap();
    let b = project.append_document(&two, "Second").unwrap();
    let c = project.insert_document_at(&two, 0, "First of two").unwrap();
    let documents_of = |p: &Project, ch: &Slug| p.structure.documents_in(ch).cloned().collect::<Vec<_>>();
    assert_eq!(documents_of(&project, &two), vec![c.clone(), b.clone()]);

    project.rename_section(&one, "  The Arrival ").unwrap();
    project.rename_document(&a, "Dockside").unwrap();
    assert!(project.step_document(&c, true).unwrap());
    assert!(project.step_section(&two, true).unwrap());

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    let chs: Vec<_> = reopened.chapters().collect();
    assert_eq!(chs[0].id, two);
    assert_eq!(chs[1].title, "The Arrival");
    assert_eq!(documents_of(&reopened, &one), vec![a.clone(), c.clone()]);
    assert_eq!(reopened.document(&a).unwrap().meta().title, "Dockside");
    assert_eq!(reopened.document(&a).unwrap().meta().id, a, "renaming keeps the id");

    // Deleting a container chapter keeps its child scenes in reading order.
    project.delete_section(&two).unwrap();
    assert!(project.structure.section(&two).is_none());
    project.place_document(&b, Some((&one, 0))).unwrap();
    assert_eq!(documents_of(&project, &one), vec![b.clone(), a.clone(), c.clone()]);

    project.delete_document(&c).unwrap();
    assert!(!project.document_path(&c).exists());
    assert!(project.structure.position(&c).is_none());
}

#[test]
fn changing_ids_updates_references() {
    let (_dir, mut project) = temp_project();
    let chapter = project.chapters().next().unwrap().id.clone();
    let old = project.structure.documents().next().unwrap().clone();
    let new = Slug::new("dockside").unwrap();
    let notes = project.root().join(ANNOTATIONS_DIR);
    fs::write(notes.join(format!("{old}.jsonl")), "{\"id\":\"a1\",\"kind\":\"comment\",\"body\":\"Note\"}\n").unwrap();
    project.save_document_prose(&old, "Some prose here.").unwrap();

    assert!(project.change_document_id(&old, &new).is_err());
    project.refresh();
    project.change_document_id(&old, &new).unwrap();
    assert!(!project.document_path(&old).exists());
    assert!(notes.join("dockside.jsonl").is_file());
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.structure.documents_in(&chapter).cloned().collect::<Vec<_>>(), vec![new.clone()]);
    assert_eq!(reopened.document(&new).unwrap().meta().id, new);
    assert!(reopened.annotations(&new).get("a1").is_some());
    assert_eq!(reopened.document(&new).unwrap().prose(), "Some prose here.");
    assert_eq!(reopened.section_word_count(&chapter), 3);

    let taken = project.append_document(&chapter, "Other").unwrap();
    assert!(project.change_document_id(&taken, &new).is_err());

    let arrival = Slug::new("arrival").unwrap();
    project.change_section_id(&chapter, &arrival).unwrap();
    assert_eq!(Project::open(project.root()).unwrap().structure.sections[0].id, arrival);
}

#[test]
fn set_scene_meta_keeps_prose() {
    let (_dir, mut project) = temp_project();
    let id = first_scene(&project);
    project.save_document_prose(&id, "The ship came in.").unwrap();
    let mut meta = project.document(&id).unwrap().meta().clone();
    meta.pov = Some(slug("mara"));
    meta.status = crate::scene::DocumentStatus::Revised;
    meta.synopsis = "Arrival.".into();
    project.set_document_meta(meta.clone()).unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.document(&id).unwrap().meta(), &meta);
    assert_eq!(reopened.document(&id).unwrap().prose(), "The ship came in.");

    let mut untitled = meta.clone();
    untitled.title = " ".into();
    assert!(project.set_document_meta(untitled).is_err());
    let mut missing = meta.clone();
    missing.id = slug("missing");
    assert!(project.set_document_meta(missing).is_err());

    let path = project.document_path(&id);
    fs::write(&path, fs::read_to_string(&path).unwrap() + " More.").unwrap();
    meta.synopsis = "Changed.".into();
    assert!(matches!(project.set_document_meta(meta), Err(Error::ChangedOnDisk(_))));
}

/// Run `change` while nothing can be written in `dir`.
#[cfg(unix)]
fn while_read_only<T>(dir: &Path, change: impl FnOnce() -> T) -> T {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o555)).unwrap();
    let result = change();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).unwrap();
    result
}

#[cfg(unix)]
#[test]
fn an_ordinary_save_does_not_recreate_a_deleted_scene() {
    let (_dir, mut project) = temp_project();
    let id = first_scene(&project);
    let path = project.document_path(&id);
    fs::remove_file(&path).unwrap();
    assert!(matches!(project.save_document_prose(&id, "Mine"), Err(Error::ChangedOnDisk(_))));
    assert!(!path.exists());
}

#[test]
fn saving_again_after_a_failed_write_writes() {
    let (_dir, mut project) = temp_project();
    let root = project.root().to_path_buf();
    let id = first_scene(&project);
    let scenes = root.join(SCENES_DIR);
    let on_disk = || Project::open(&root).unwrap();

    while_read_only(&scenes, || project.save_document_prose(&id, "The ship came in.").unwrap_err());
    assert_eq!(project.document(&id).unwrap().prose(), "", "memory is still what's on disk");
    project.save_document_prose(&id, "The ship came in.").unwrap();
    assert_eq!(on_disk().document(&id).unwrap().prose(), "The ship came in.");

    while_read_only(&scenes, || project.rename_document(&id, "Dockside").unwrap_err());
    // Not taken for a change made by someone else.
    project.rename_document(&id, "Dockside").unwrap();
    assert_eq!(on_disk().document(&id).unwrap().meta().title, "Dockside");

    let goals = crate::manifest::Goals { words: Some(90_000), ..project.manifest.goals.clone() };
    while_read_only(&root, || project.set_goals(goals.clone()).unwrap_err());
    project.set_goals(goals.clone()).unwrap();
    assert_eq!(on_disk().manifest.goals, goals);
}

#[test]
fn scene_location_and_author_inheritance_and_rename_cascade() {
    use crate::entity::Reference;
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path().join("book"), "Book").unwrap();
    p.manifest.author = "Project Author".into();
    let chapter = p.structure.sections[0].id.clone();
    let scene = p.structure.documents().next().unwrap().clone();

    // Inherit from project author when nothing else is set.
    assert_eq!(p.inherited_author_for_section(&chapter), "Project Author");
    assert_eq!(p.effective_author_for_document(&scene, None), "Project Author");

    // Export byline overrides project author.
    p.manifest.export.byline = "Pen Name".into();
    assert_eq!(p.effective_author_for_document(&scene, None), "Pen Name");

    // Folder author overrides export byline.
    p.set_section_author(&chapter, Some("Chapter Author".into())).unwrap();
    assert_eq!(p.inherited_author_for_document(&scene), "Chapter Author");
    assert_eq!(p.effective_author_for_document(&scene, None), "Chapter Author");

    // Scene author overrides folder author.
    let loc = p.create_entity(&slug("location"), "Harbour").unwrap();
    let mut meta = p.document(&scene).unwrap().meta().clone();
    meta.author = Some("Scene Author".into());
    meta.location = Some(loc.clone());
    p.set_document_meta(meta).unwrap();
    assert_eq!(p.effective_author_for_document(&scene, None), "Scene Author");
    assert!(p.references_to(&loc).contains(&Reference::SceneLocation(scene.clone())));

    // Split copies location and author to the second scene.
    p.save_document_prose(&scene, "First half.\n\nSecond half.").unwrap();
    let second = p.split_document(&scene, "First half.\n\n".len(), "Part two").unwrap();
    assert_eq!(p.document(&second).unwrap().meta().location, Some(loc.clone()));
    assert_eq!(p.document(&second).unwrap().meta().author.as_deref(), Some("Scene Author"));

    // Renaming the location cascades to both scenes.
    let new_loc = slug("old-harbour");
    p.change_entity_id(&loc, &new_loc).unwrap();
    assert_eq!(p.document(&scene).unwrap().meta().location, Some(new_loc.clone()));
    assert_eq!(p.document(&second).unwrap().meta().location, Some(new_loc.clone()));

    // Reopening preserves location and author from disk.
    let reopened = Project::open(p.root()).unwrap();
    assert_eq!(reopened.document(&scene).unwrap().meta().location, Some(new_loc));
    assert_eq!(reopened.document(&scene).unwrap().meta().author.as_deref(), Some("Scene Author"));
    assert_eq!(reopened.structure.section(&chapter).unwrap().author.as_deref(), Some("Chapter Author"));
}

#[test]
fn invalid_external_markup_survives_save_rename_and_repair() {
    let (_dir, mut project) = temp_project();
    let id = first_scene(&project);
    project.save_document_prose(&id, "Mara.").unwrap();
    let path = project.document_path(&id);
    for invalid in [
        "<body><canvas></canvas></body>",
        "<body><p style='transition:all 1s'>Bad.</p></body>",
        "<body><p class='lh-unknown'>Bad.</p></body>",
    ] {
        fs::write(&path, invalid).unwrap();
        project.refresh();
        assert!(project.problems.iter().any(|p| p.path == path));
        assert!(project.save_document_prose(&id, "Eve.").is_err());
        assert!(project.overwrite_document_prose(&id, "Eve.").is_err());
        assert!(project.rename_document(&id, "Later").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
        assert_eq!(project.document(&id).unwrap().prose(), "Mara.");
        fs::write(&path, "<body><p>Repaired.</p></body>").unwrap();
        project.reload_document(&id).unwrap();
        assert!(!project.problems.iter().any(|p| p.path == path));
        assert_eq!(project.document(&id).unwrap().prose(), "Repaired.");
        project.save_document_prose(&id, "Mara.").unwrap();
    }
}
