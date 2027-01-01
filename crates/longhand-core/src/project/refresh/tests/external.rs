//! What `refresh` picks up from outside: scenes, annotations, entities,
//! types, structure and manifest edited, added, removed or broken.

use super::*;

#[test]
fn a_scene_edited_outside_is_reloaded_and_its_annotations_follow() {
    let (_dir, mut project, scene, mara) = project_with_content();
    replace_in(&project.document_path(&scene), "Mara Voss came", "At dusk, Mara Voss came");

    let changes = project.refresh();
    assert_eq!(changes.documents, [scene.clone()].into());
    assert!(changes.annotations.is_empty(), "the annotations file didn't change: {changes:?}");
    let prose = project.document(&scene).unwrap().prose().to_owned();
    assert!(prose.starts_with("At dusk, Mara"));
    assert_eq!(project.document_word_count(&scene), 19);
    let set = project.annotations(&scene);
    let range = set.iter().next().unwrap().1.unwrap().clone();
    assert_eq!(&prose[range], "evening tide", "re-attached to the new prose");
    assert_eq!(project.mentions().documents_mentioning(&mara), [(scene.clone(), 1)]);

    // Saving from here is no conflict: the project holds what's on disk.
    project.save_document_prose(&scene, &format!("{prose} The end.")).unwrap();
    assert!(project.refresh().is_empty());
}

#[test]
fn scenes_added_and_removed_outside() {
    let (_dir, mut project, scene, _) = project_with_content();
    let root = project.root().to_path_buf();
    fs::write(root.join(SCENES_DIR).join("harbour.html"), "<html><head><template id='longhand'>id: harbour\ntitle: Harbour\n</template></head><body><p>The Gull.</p></body></html>").unwrap();
    let notes = "{\"id\":\"x1\",\"kind\":\"comment\",\"anchor\":{\"quote\":\"Gull\"},\"body\":\"Which ship?\"}\n";
    fs::write(project.annotations_path(&slug("harbour")), notes).unwrap();

    let changes = project.refresh();
    assert_eq!(changes.documents, [slug("harbour")].into());
    assert_eq!(changes.annotations, [slug("harbour")].into());
    assert_eq!(project.document(&slug("harbour")).unwrap().meta().title, "Harbour");
    assert_eq!(project.annotations(&slug("harbour")).range("x1"), Some(4..8));
    assert_eq!(project.unplaced_documents(), [&slug("harbour")]);

    fs::remove_file(project.document_path(&scene)).unwrap();
    let changes = project.refresh();
    assert_eq!(changes.documents, [scene.clone()].into());
    assert_eq!(changes.annotations, [scene.clone()].into());
    assert!(project.document(&scene).is_none());
    assert!(!project.annotations(&scene).is_empty());
    assert!(project.annotations(&scene).iter().all(|(_, range)| range.is_none()));
    assert_eq!(problems_for(&project, &project.document_path(&scene)).len(), 1, "structure.toml still lists it");
    let notes = project.annotations_path(&scene);
    assert_eq!(problems_for(&project, &notes).len(), 1, "{:?}", project.problems);
}

#[test]
fn entities_added_changed_and_removed_outside() {
    let (_dir, mut project, scene, mara) = project_with_content();
    let root = project.root().to_path_buf();
    let reyes_path = root.join("codex/characters/reyes.md");
    fs::write(&reyes_path, "---\nid: reyes\ntype: character\nname: Reyes\naliases: [The captain]\n---\n\nOld.").unwrap();

    let changes = project.refresh();
    assert_eq!(changes.entities, [slug("reyes")].into());
    assert_eq!(project.entity(&slug("reyes")).unwrap().meta().name, "Reyes");
    assert_eq!(project.mentions().documents_mentioning(&slug("reyes")), [(scene.clone(), 1)], "the linker knows the name");

    // Prose only.
    replace_in(&reyes_path, "Old.", "Older.");
    assert_eq!(project.refresh().entities, [slug("reyes")].into());
    assert_eq!(project.entity(&slug("reyes")).unwrap().prose(), "Older.");

    // A name (and structured surname).
    replace_in(&project.entity_path(&mara).unwrap(), "name: Mara Voss", "name: Mara");
    replace_in(&project.entity_path(&mara).unwrap(), "last_name: Voss\n", "");
    assert_eq!(project.refresh().entities, [mara.clone()].into());
    assert_eq!(project.linker().find("Mara Voss").len(), 1);
    assert_eq!(project.linker().find("Mara Voss")[0].range, 0..4);

    fs::remove_file(&reyes_path).unwrap();
    assert_eq!(project.refresh().entities, [slug("reyes")].into());
    assert!(project.entity(&slug("reyes")).is_none());
    assert!(project.mentions().documents_mentioning(&slug("reyes")).is_empty());
}

#[test]
fn broken_files_are_reported_and_the_old_version_kept() {
    let (_dir, mut project, scene, mara) = project_with_content();
    let path = project.entity_path(&mara).unwrap();
    let good = fs::read_to_string(&path).unwrap();
    fs::write(&path, "---\nid: [unclosed\n---\nText").unwrap();

    let changes = project.refresh();
    assert!(changes.is_empty(), "{changes:?}");
    assert_eq!(problems_for(&project, &path).len(), 1);
    assert_eq!(project.entity(&mara).unwrap().meta().name, "Mara Voss");
    // Reported once, not once per refresh.
    project.refresh();
    assert_eq!(problems_for(&project, &path).len(), 1);

    // An id that no longer matches the file name: skipped, reported.
    fs::write(&path, good.replace("id: mara-voss", "id: someone-else")).unwrap();
    assert!(project.refresh().is_empty());
    assert!(problems_for(&project, &path)[0].contains("doesn't match the file name"));

    // Fixed: the problem goes.
    fs::write(&path, good.replace("Mara Voss", "Mara")).unwrap();
    assert_eq!(project.refresh().entities, [mara.clone()].into());
    assert!(problems_for(&project, &path).is_empty());

    // A bad line in an annotations file replaces that file's problems.
    let notes = project.annotations_path(&scene);
    let text = fs::read_to_string(&notes).unwrap();
    fs::write(&notes, format!("{text}{{oops\n{{oops\n")).unwrap();
    assert_eq!(project.refresh().annotations, [scene.clone()].into());
    assert_eq!(problems_for(&project, &notes).len(), 2);
    fs::write(&notes, format!("{text}{{oops\n")).unwrap();
    project.refresh();
    assert_eq!(problems_for(&project, &notes).len(), 1);
    assert_eq!(project.annotations(&scene).iter().count(), 1, "the good line still loads");
}

#[test]
fn types_structure_and_manifest() {
    let (_dir, mut project) = temp_project();
    project.refresh();
    let root = project.root().to_path_buf();

    fs::write(
        root.join("codex/types/vehicle-ship.toml"),
        "name = \"Ship\"\nplural = \"ships\"\nparent = \"vehicle\"\n",
    )
    .unwrap();
    replace_in(&project.entity_type_path(&slug("item")), "icon = \"box\"", "icon = \"package\"");
    // Built-in top-level types are never evicted when their overlay file is deleted;
    // instead they revert to their hardcoded defaults.
    let mut concept_ty = project.entity_type(&slug("concept")).unwrap().clone();
    concept_ty.hidden_fields.push("summary".into());
    project.save_entity_type(&slug("concept"), concept_ty).unwrap();
    fs::remove_file(project.entity_type_path(&slug("concept"))).unwrap();
    let changes = project.refresh();
    assert_eq!(changes.entity_types, [slug("concept"), slug("item"), slug("vehicle-ship")].into());
    assert_eq!(project.entity_type(&slug("item")).unwrap().icon.as_deref(), Some("package"));
    assert!(project.entity_type(&slug("concept")).is_some());
    assert!(project.entity_type(&slug("concept")).unwrap().hidden_fields.is_empty());
    // Sheets of a new subtype are found.
    fs::create_dir_all(root.join("codex/ships")).unwrap();
    fs::write(
        root.join("codex/ships/gull.md"),
        "---\nid: gull\ntype: vehicle-ship\nname: The Gull\n---\n",
    )
    .unwrap();
    assert_eq!(project.refresh().entities, [slug("gull")].into());

    let structure = root.join(STRUCTURE_FILE);
    replace_in(&structure, "title = \"Chapter 1\"", "title = \"Arrivals\"");
    let changes = project.refresh();
    assert!(changes.structure && changes.entities.is_empty(), "{changes:?}");
    assert_eq!(project.structure.sections[0].title, "Arrivals");
    fs::write(&structure, "[[chapters]\nid = ").unwrap();
    assert!(!project.refresh().structure);
    assert_eq!(problems_for(&project, &structure).len(), 1);
    assert_eq!(project.structure.sections[0].title, "Arrivals", "kept");
    fs::remove_file(&structure).unwrap();
    assert!(!project.refresh().structure, "a missing structure.toml is left alone");
    assert_eq!(project.chapters().count(), 1);

    let manifest = root.join(MANIFEST_FILE);
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, format!("{text}\n[language]\ndictionary = [\"Voss\"]\n")).unwrap();
    assert!(project.refresh().manifest);
    assert_eq!(project.manifest.language.dictionary, ["Voss"]);
}

#[test]
fn proposals_only_set_the_flag() {
    let (_dir, mut project) = temp_project();
    assert!(!project.refresh().record_suggestions);
    let dir = project.root().join(crate::record_suggestion::SUGGESTIONS_DIR);
    fs::write(dir.join(".p-1.toml.123.tmp"), "half written").unwrap();
    assert!(!project.refresh().record_suggestions, "temp files don't count");
    fs::write(dir.join("p-1.toml"), "id = \"p-1\"").unwrap();
    let changes = project.refresh();
    assert_eq!(changes, ExternalChanges { record_suggestions: true, ..Default::default() });
    assert!(!project.refresh().record_suggestions);
    fs::remove_file(dir.join("p-1.toml")).unwrap();
    assert!(project.refresh().record_suggestions);
}

#[test]
fn two_processes_writing_one_annotations_file_merge() {
    let (_dir, mut gui, scene, _) = project_with_content();
    let mut agent = Project::open(gui.root()).unwrap();
    let first = gui.annotations(&scene).iter().next().unwrap().0.id.clone();

    // Each adds a comment without having seen the other's.
    let mine = comment(&mut gui, &scene, 0..9, "Her full name?");
    let theirs = comment(&mut agent, &scene, 88..92, "Which ship?");
    let ids = |p: &Project| p.annotations(&scene).iter().map(|(a, _)| a.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&agent), [first.clone(), mine.clone(), theirs.clone()], "the agent merged the GUI's in");

    // The GUI resolves its first comment without refreshing: the agent's
    // comment survives, and the resolve goes through.
    let mut set = gui.annotations(&scene);
    set.set_status(&first, Status::Resolved);
    gui.set_annotations(&scene, set).unwrap();
    assert_eq!(ids(&gui), [first.clone(), mine.clone(), theirs.clone()]);
    assert_eq!(gui.annotations(&scene).get(&first).unwrap().status, Status::Resolved);

    // The agent picks the resolve up; nothing more to merge for the GUI.
    let changes = agent.refresh();
    assert_eq!(changes.annotations, [scene.clone()].into());
    assert_eq!(agent.annotations(&scene).get(&first).unwrap().status, Status::Resolved);
    assert!(gui.refresh().is_empty());
    let reopened = Project::open(gui.root()).unwrap();
    assert_eq!(reopened.annotations(&scene), gui.annotations(&scene));

    // Deleted by the agent, unchanged by the GUI: deleted.
    let mut set = agent.annotations(&scene);
    set.remove(&mine);
    agent.set_annotations(&scene, set).unwrap();
    let mut set = gui.annotations(&scene);
    set.update(&theirs, |a| a.body = "Which ship? The Gull?".into());
    gui.set_annotations(&scene, set).unwrap();
    assert_eq!(ids(&gui), [first, theirs.clone()]);
    assert_eq!(gui.annotations(&scene).get(&theirs).unwrap().body, "Which ship? The Gull?");
}
