//! Tests of the sections of a project on disk: parts and chapters, and
//! changing the levels.

use std::fs;

use super::*;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project of `Part One [One (a), Two (b)]` after its first chapter.
fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("Novel"), "Novel").unwrap();
    project.create_section(&slug("part"), "Part One", None).unwrap();
    for (chapter, scene) in [("One", "A"), ("Two", "B")] {
        let chapter = project.create_chapter(chapter).unwrap();
        let scene = project.append_document(&chapter, scene).unwrap();
        project.save_document_prose(&scene, "Three more words.").unwrap();
    }
    (dir, project)
}

/// Titles of container sections (parts and chapters), each with the titles it is inside.
fn layout(project: &Project) -> Vec<String> {
    let path = |s: &Section| match project.section_path(&s.id) {
        path if path.is_empty() => s.title.clone(),
        path => format!("{path} › {}", s.title),
    };
    project
        .structure
        .sections
        .iter()
        .filter(|s| !project.levels().is_leaf(&s.level))
        .map(path)
        .collect()
}

fn manifest(project: &Project) -> String {
    fs::read_to_string(project.root().join(MANIFEST_FILE)).unwrap()
}

/// Refresh and the move's disk check must agree with a fresh open.
fn check_refresh_and_move(project: &mut Project, opened: &Project) {
    assert!(project.refresh().structure);
    assert_eq!(project.structure, opened.structure);
    let mut after = opened.structure.clone();
    after.move_section(&slug("existing"), Some(&slug("a")), project.levels()).unwrap();
    project.apply_move(&opened.structure, after).unwrap();
    assert_eq!(project.structure.section(&slug("existing")).unwrap().parent, Some(slug("a")));
}

#[test]
fn legacy_conversion_repairs_new_and_existing_document_titles_by_file_id() {
    let (_dir, mut project) = project();
    let path = project.root().join(STRUCTURE_FILE);
    // The chapter takes file a's preferred section ID. File b's ID is
    // already used by a document whose own file is missing.
    let text = r#"
[[section]]
id = "a"
level = "chapter"
title = "Arrival"
scenes = ["a"]
[[section]]
id = "existing"
level = "document"
title = "Old title"
scenes = ["b"]
[[section]]
id = "b"
level = "document"
title = "Keep this title"
scenes = ["missing"]
"#;
    fs::write(&path, text).unwrap();
    let opened = Project::open(project.root()).unwrap();
    let structure = &opened.structure;
    let child = structure.section_of(&slug("a")).unwrap();
    assert_eq!(child.parent, Some(slug("a")));
    assert_ne!(child.id, slug("a"));
    assert_eq!(child.title, "A");
    assert_eq!(structure.section(&slug("a")).unwrap().title, "Arrival");
    assert_eq!(structure.section(&slug("existing")).unwrap().title, "B");
    assert_eq!(structure.section(&slug("b")).unwrap().title, "Keep this title");
    assert!(opened.problems.iter().any(|p| p.path == opened.document_path(&slug("missing"))));
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    check_refresh_and_move(&mut project, &opened);
}

#[test]
fn modern_binder_keeps_its_own_document_title() {
    let (_dir, mut project) = project();
    let text = r#"
[[section]]
id = "a"
level = "folder"
title = "Arrival"
[[section]]
id = "existing"
level = "document"
title = "Binder title"
scenes = ["b"]
"#;
    fs::write(project.root().join(STRUCTURE_FILE), text).unwrap();
    let opened = Project::open(project.root()).unwrap();
    assert_eq!(opened.structure.section(&slug("existing")).unwrap().title, "Binder title");
    check_refresh_and_move(&mut project, &opened);
}

#[test]
fn parts_hold_chapters() {
    let (_dir, mut project) = project();
    assert_eq!(layout(&project), ["Chapter 1", "Part One", "Part One › One", "Part One › Two"]);
    assert_eq!(project.section_word_count(&slug("part-one")), 6);
    assert_eq!(project.section_word_count(&slug("two")), 3);
    let place = project.chapter_place(&slug("b")).unwrap();
    assert_eq!((place.section.title.as_str(), place.number, place.scene), ("Two", 3, 1));
    let direct = project.append_document(&slug("part-one"), "C").unwrap();
    assert!(project.chapter_place(&direct).is_none());
    project.place_document(&slug("a"), Some((&slug("part-one"), 0))).unwrap();
    assert!(project.chapter_place(&slug("a")).is_none());
    project.place_document(&slug("a"), Some((&slug("one"), 0))).unwrap();
    project.place_document(&direct, None).unwrap();

    project.change_section_id(&slug("part-one"), &slug("harbour")).unwrap();
    assert!(project.change_section_id(&slug("two"), &slug("harbour")).is_err(), "ids are unique across levels");
    project.move_section(&slug("one"), None).unwrap();
    assert!(project.step_section(&slug("chapter-1"), false).unwrap());
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.problems, []);
    assert_eq!(layout(&reopened), ["Part One", "Part One › Two", "Chapter 1", "One"]);
    assert_eq!(reopened.structure, project.structure);

    assert_eq!(project.delete_section(&slug("harbour")).unwrap(), [], "its chapters stay");
    assert_eq!(layout(&project), ["Two", "Chapter 1", "One"]);
}

#[test]
fn changing_the_levels_writes_both_files() {
    let (_dir, mut project) = project();
    let path = project.root().join(MANIFEST_FILE);
    fs::write(&path, manifest(&project) + "\n# Mine.\n[goals]\nwords = 90000 # or so\n").unwrap();
    project.refresh();

    // Mark Part as Manuscript: wraps Chapter 1 into Part 1.
    let mark = LevelChange::Manuscript { level: slug("part"), on: true };
    let planned = project.plan_levels(&mark).unwrap();
    assert!(planned.effects.iter().any(|e| e.contains("1 section outside any part is put in a new part.")));
    project.change_levels(&mark).unwrap();
    assert_eq!(layout(&project)[..2], ["Part 1", "Part 1 › Chapter 1"]);
    let text = manifest(&project);
    assert!(text.contains("role = \"manuscript\""), "{text}");
    assert!(!text.contains("required"), "required is removed: {text}");
    assert!(text.contains("# Mine.\n[goals]\nwords = 90000 # or so\n"), "{text}");

    // Add a non-manuscript parent above Part (Series › Part [Manuscript] › Chapter).
    project.change_levels(&LevelChange::Add { parent: None, name: "Series".into() }).unwrap();
    project
        .change_levels(&LevelChange::Move { level: slug("part"), parent: Some(slug("series")), at: None })
        .unwrap();
    project.change_levels(&LevelChange::Rename { level: slug("part"), name: "Book".into() }).unwrap();
    let names = |p: &Project| p.levels().tree_order().into_iter().map(|l| l.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&project), ["Series", "Book", "Chapter", "Scene"]);

    let reopened = Project::open(project.root()).unwrap();
    assert_eq!((reopened.problems.len(), names(&reopened)), (0, names(&project)));
    assert_eq!(reopened.structure, project.structure);

    // Deleting a level with child sublevels or sections is refused.
    assert!(project.change_levels(&LevelChange::Delete(slug("series"))).is_err());
    assert!(project.change_levels(&LevelChange::Delete(slug("chapter"))).is_err());
    assert!(project.change_levels(&LevelChange::Delete(slug("scene"))).is_err());

    // An empty leaf level can be deleted.
    project.change_levels(&LevelChange::Add { parent: None, name: "Appendix".into() }).unwrap();
    project.change_levels(&LevelChange::Delete(slug("appendix"))).unwrap();
    assert_eq!(names(&project), ["Series", "Book", "Chapter", "Scene"]);
}

/// The structure is written before the manifest: what the app would find if
/// it stopped between the two.
#[test]
fn stopping_halfway_marks_the_sections_and_loses_none() {
    let (_dir, mut project) = project();
    let before = manifest(&project);
    let scenes: Vec<Slug> = project.structure.documents().cloned().collect();
    project.change_levels(&LevelChange::Add { parent: Some(slug("scene")), name: "Beat".into() }).unwrap();
    fs::write(project.root().join(MANIFEST_FILE), before).unwrap();

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.structure.documents().eq(&scenes));
    assert!(!reopened.problems.is_empty());
    project.refresh();
    assert_eq!(project.problems, reopened.problems);
}

#[test]
fn a_manifest_that_cant_be_changed_leaves_the_structure() {
    let (_dir, mut project) = project();
    let before = project.structure.clone();
    let path = project.root().join(MANIFEST_FILE);
    fs::write(&path, manifest(&project) + "\n[broken").unwrap();
    assert!(project.change_levels(&LevelChange::Add { parent: Some(slug("chapter")), name: "Beat".into() }).is_err());
    assert_eq!(project.structure, before);
    let on_disk = fs::read_to_string(project.root().join(STRUCTURE_FILE)).unwrap();
    assert_eq!(toml::from_str::<Structure>(&on_disk).unwrap(), before);
}

#[test]
fn a_mistake_is_a_problem_until_it_is_put_right() {
    let (_dir, mut project) = project();
    let path = project.root().join(STRUCTURE_FILE);
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("in = \"part-one\"", "in = \"part-two\"")).unwrap();
    assert!(project.refresh().structure);
    assert_eq!(project.problems.len(), 2, "{:?}", project.problems);
    assert_eq!(project.problems[0].path, path);
    assert_eq!(Project::open(project.root()).unwrap().problems, project.problems);

    project.move_section(&slug("one"), Some(&slug("part-one"))).unwrap();
    assert_eq!(project.problems.len(), 1);
    project.step_section(&slug("two"), true).unwrap();
    assert_eq!(project.problems, []);
}

#[test]
fn renaming_a_level_migrates_sections_and_codex_references() {
    use crate::entity::FieldDef;
    use crate::fields::FieldKind;
    let (_dir, mut project) = project();

    let char_id = slug("character");
    let mut char_ty = project.entity_type(&char_id).unwrap().clone();
    let mut intro = FieldDef::new("intro", FieldKind::Section);
    intro.to = Some(slug("chapter"));
    char_ty.fields.push(intro);
    project.save_entity_type(&char_id, char_ty).unwrap();

    let rename = LevelChange::Rename { level: slug("chapter"), name: "Episode".into() };
    let planned = project.plan_levels(&rename).unwrap();
    assert_eq!(planned.replaced, Some((slug("chapter"), slug("episode"))));

    project.change_levels(&rename).unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.problems, []);
    assert_eq!(reopened.levels().chapter_level().id, slug("episode"));
    assert_eq!(reopened.levels().chapter_level().name, "Episode");
    assert!(
        reopened
            .structure
            .sections
            .iter()
            .filter(|s| s.id != slug("part-one") && !reopened.levels().is_leaf(&s.level))
            .all(|s| s.level == slug("episode"))
    );
    let intro = reopened.entity_type(&char_id).unwrap().fields.iter().find(|f| f.key == "intro").unwrap();
    assert_eq!(intro.to, Some(slug("episode")));
}

#[test]
fn leaf_level_is_a_text_file_and_converts_when_given_a_child() {
    let dir = tempfile::tempdir().unwrap();
    let levels = Levels::from_chain(&["Anthology", "Story"], None);
    let mut project = Project::create_with_levels(dir.path().join("Book"), "Book", levels).unwrap();
    assert!(project.levels().is_leaf(&slug("story")));
    let story_scene = project.structure.documents().next().unwrap().clone();
    project.save_document_prose(&story_scene, "Once upon a harbour.").unwrap();
    project.rename_document(&story_scene, "The Lantern").unwrap();

    // Give `Story` a child level `Chapter`: `Story` automatically becomes a folder
    // holding a child `Chapter` text file with the prose intact.
    let add = LevelChange::Add { parent: Some(slug("story")), name: "Chapter".into() };
    project.change_levels(&add).unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert!(reopened.levels().is_container(&slug("story")));
    assert!(reopened.levels().is_leaf(&slug("chapter")));

    let story_sec = reopened.structure.sections.iter().find(|s| s.level == slug("story")).unwrap();
    assert_eq!(story_sec.title, "The Lantern");
    assert!(story_sec.scenes.is_empty(), "parent folder no longer directly holds scenes");

    let child_sec = reopened.structure.sections.iter().find(|s| s.level == slug("chapter")).unwrap();
    assert_eq!(child_sec.parent.as_ref(), Some(&story_sec.id));
    assert_eq!(child_sec.scenes, vec![story_scene.clone()]);
    assert_eq!(reopened.document(&story_scene).unwrap().prose(), "Once upon a harbour.");
}
