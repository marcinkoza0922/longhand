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
        let scene = project.create_scene(&chapter, scene).unwrap();
        project.save_scene_prose(&scene, "Three more words.").unwrap();
    }
    (dir, project)
}

/// Titles, each with the titles it is inside.
fn layout(project: &Project) -> Vec<String> {
    let path = |s: &Section| match project.section_path(&s.id) {
        path if path.is_empty() => s.title.clone(),
        path => format!("{path} › {}", s.title),
    };
    project.structure.sections.iter().map(path).collect()
}

fn manifest(project: &Project) -> String {
    fs::read_to_string(project.root().join(MANIFEST_FILE)).unwrap()
}

#[test]
fn parts_hold_chapters() {
    let (_dir, mut project) = project();
    assert_eq!(layout(&project), ["Chapter 1", "Part One", "Part One › One", "Part One › Two"]);
    assert_eq!(project.section_word_count(&slug("part-one")), 6);
    assert_eq!(project.section_word_count(&slug("two")), 3);
    let place = project.chapter_place(&slug("b")).unwrap();
    assert_eq!((place.section.title.as_str(), place.number, place.scene), ("Two", 3, 1));
    let refused = project.create_scene(&slug("part-one"), "C").unwrap_err().to_string();
    assert!(refused.contains("“Part One” can't hold scenes itself; they go in a chapter"), "{refused}");
    assert!(project.place_scene(&slug("a"), Some((&slug("part-one"), 0))).is_err());

    project.change_section_id(&slug("part-one"), &slug("harbour")).unwrap();
    assert!(project.change_section_id(&slug("two"), &slug("harbour")).is_err(), "ids are unique across levels");
    project.move_section(&slug("one"), None).unwrap();
    assert!(project.step_section(&slug("chapter-1"), false).unwrap());
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.problems, []);
    assert_eq!(layout(&reopened), ["Part One", "Part One › Chapter 1", "Part One › Two", "One"]);
    assert_eq!(reopened.structure, project.structure);

    assert_eq!(project.delete_section(&slug("harbour")).unwrap(), [], "its chapters stay");
    assert_eq!(layout(&project), ["Chapter 1", "Two", "One"]);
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
    assert_eq!(names(&project), ["Series", "Book", "Chapter"]);

    let reopened = Project::open(project.root()).unwrap();
    assert_eq!((reopened.problems.len(), names(&reopened)), (0, names(&project)));
    assert_eq!(reopened.structure, project.structure);

    // Deleting a level with child sublevels or sections is refused.
    assert!(project.change_levels(&LevelChange::Delete(slug("series"))).is_err());
    assert!(project.change_levels(&LevelChange::Delete(slug("chapter"))).is_err());

    // An empty leaf level can be deleted.
    project.change_levels(&LevelChange::Add { parent: None, name: "Appendix".into() }).unwrap();
    project.change_levels(&LevelChange::Delete(slug("appendix"))).unwrap();
    assert_eq!(names(&project), ["Series", "Book", "Chapter"]);
}

/// The structure is written before the manifest: what the app would find if
/// it stopped between the two.
#[test]
fn stopping_halfway_marks_the_sections_and_loses_none() {
    let (_dir, mut project) = project();
    let before = manifest(&project);
    let scenes: Vec<Slug> = project.structure.scenes().cloned().collect();
    project.change_levels(&LevelChange::Add { parent: Some(slug("chapter")), name: "Beat".into() }).unwrap();
    fs::write(project.root().join(MANIFEST_FILE), before).unwrap();

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.structure.scenes().eq(&scenes));
    let messages: Vec<&str> = reopened.problems.iter().map(|p| p.message.as_str()).collect();
    assert!(messages.iter().any(|m| m.contains("is of the level beat, which longhand.toml doesn't have")), "{messages:?}");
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
fn renaming_a_level_migrates_sections_fields_and_codex_references() {
    use crate::entity::FieldDef;
    use crate::fields::{Field, FieldKind};
    let (_dir, mut project) = project();

    let mut chapter_q = Field::new("level:chapter", "question", "Dramatic question", FieldKind::Text);
    chapter_q.help = "Core tension".into();
    let mut scene_ref = Field::new("scene", "arc_chapter", "Arc chapter", FieldKind::Section);
    scene_ref.to = Some(slug("chapter"));
    project.set_fields(vec![chapter_q, scene_ref]).unwrap();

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
    assert_eq!(reopened.levels().lowest().id, slug("episode"));
    assert_eq!(reopened.levels().lowest().name, "Episode");
    assert!(reopened.structure.sections.iter().filter(|s| s.id != slug("part-one")).all(|s| s.level == slug("episode")));
    assert_eq!(reopened.manifest.manuscript.fields[0].target, "level:episode");
    assert_eq!(reopened.manifest.manuscript.fields[1].to, Some(slug("episode")));
    let intro = reopened.entity_type(&char_id).unwrap().fields.iter().find(|f| f.key == "intro").unwrap();
    assert_eq!(intro.to, Some(slug("episode")));
}
