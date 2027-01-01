//! Tests for import plans and writing them into a project.
use super::*;
use crate::Slug;

fn temp_project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("Novel"), "My Novel").unwrap();
    (dir, project)
}

fn scene(title: &str, prose: &str) -> PlannedScene {
    PlannedScene { title: title.into(), prose: prose.into(), ..Default::default() }
}

fn chapter(title: &str, scenes: Vec<PlannedScene>) -> PlannedChapter {
    PlannedChapter { title: title.into(), scenes }
}

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn applies_chapters_scenes_and_metadata() {
    let (_dir, mut project) = temp_project();
    let mut extra = BTreeMap::new();
    extra.insert("label".to_owned(), serde_json::json!("Flashback"));
    extra.insert("compile".to_owned(), serde_json::json!(false));
    let plan = ImportPlan {
        chapters: vec![
            chapter(
                "Arrival",
                vec![
                    PlannedScene {
                        title: "Dockside".into(),
                        prose: "The ship came in on the *evening* tide.\n".into(),
                        synopsis: "Mara arrives.".into(),
                        status: Some(DocumentStatus::Revised),
                        extra,
                        notes: Some("Check the tide tables.\n\nAnd the moon.".into()),
                    },
                    scene("The Inn", "Mara slept.\n"),
                ],
            ),
            chapter("Departure", vec![scene("Dawn", "She left.\n")]),
        ],
        ..Default::default()
    };
    let summary = apply(&mut project, &plan, "Harbour.scriv").unwrap();
    assert_eq!(
        summary,
        ImportSummary {
            sections: 0,
            chapters: 2,
            scenes: 3,
            notes: 1,
            research: 0,
            message: "Imported 3 scenes from Harbour.scriv".into()
        }
    );

    let project = Project::open(project.root()).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    let chapters: Vec<_> = project.chapters().collect();
    // After the starting chapter.
    let titles: Vec<&str> = chapters.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, vec!["Chapter 1", "Arrival", "Departure"]);
    assert_eq!(chapters[1].id, slug("arrival"));
    assert_eq!(project.structure.documents_in(&chapters[1].id).cloned().collect::<Vec<_>>(), vec![slug("dockside"), slug("the-inn")]);
    assert_eq!(project.structure.documents_in(&chapters[2].id).cloned().collect::<Vec<_>>(), vec![slug("dawn")]);

    let dockside = project.document(&slug("dockside")).unwrap();
    assert_eq!(dockside.prose(), "The ship came in on the *evening* tide.\n");
    let meta = dockside.meta();
    assert_eq!(meta.title, "Dockside");
    assert_eq!(meta.synopsis, "Mara arrives.");
    assert_eq!(meta.status, DocumentStatus::Revised);
    assert_eq!(meta.extra["label"], serde_json::json!("Flashback"));
    assert_eq!(meta.extra["compile"], serde_json::json!(false));
    let inn = project.document(&slug("the-inn")).unwrap();
    assert_eq!(inn.meta().status, DocumentStatus::Draft);
    assert!(inn.meta().extra.is_empty());
    assert_eq!(project.document_word_count(&slug("dockside")), 8);
    // Dockside's imported compile=false keeps its eight words out of the chapter.
    assert_eq!(project.section_word_count(&slug("arrival")), 2);

    let notes = read(&project.root().join("notes/dockside.md"));
    assert_eq!(
        notes,
        "Notes for [Dockside](../manuscript/scenes/dockside.html)\n\nCheck the tide tables.\n\nAnd the moon.\n"
    );
}

#[test]
fn duplicate_titles_get_unique_ids() {
    let (_dir, mut project) = temp_project();
    let plan = ImportPlan {
        chapters: vec![
            chapter(
                "Chapter 1",
                vec![scene("Untitled scene", "A.\n"), scene("Dockside", "B.\n"), scene("Dockside", "C.\n")],
            ),
            chapter("Chapter 1", vec![scene("", "D.\n"), scene("!!!", "E.\n")]),
        ],
        ..Default::default()
    };
    apply(&mut project, &plan, "x.md").unwrap();
    let project = Project::open(project.root()).unwrap();
    let chapters: Vec<_> = project.chapters().collect();
    assert_eq!(
        chapters.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        vec!["chapter-1", "chapter-1-2", "chapter-1-3"]
    );
    assert_eq!(
        project.structure.documents_in(&chapters[1].id).cloned().collect::<Vec<_>>(),
        vec![slug("untitled-scene-2"), slug("dockside"), slug("dockside-2")]
    );
    assert_eq!(
        project.structure.documents_in(&chapters[2].id).cloned().collect::<Vec<_>>(),
        vec![slug("untitled-scene-3"), slug("scene")]
    );
    assert_eq!(project.document(&slug("dockside-2")).unwrap().prose(), "C.\n");
    assert_eq!(project.document(&slug("untitled-scene-3")).unwrap().meta().title, "Untitled scene");
    assert_eq!(project.document(&slug("scene")).unwrap().meta().title, "!!!");
}

#[test]
fn notes_and_research_never_overwrite() {
    let (dir, mut project) = temp_project();
    let root = project.root().to_path_buf();
    fs::write(root.join("notes/places.md"), "Mine.").unwrap();
    fs::write(root.join("notes/dockside.md"), "My notes.").unwrap();
    fs::create_dir_all(root.join("research/maps")).unwrap();
    fs::write(root.join("research/maps/calder.png"), "old").unwrap();
    let source = dir.path().join("calder.png");
    fs::write(&source, "new").unwrap();
    let bare = dir.path().join("README");
    fs::write(&bare, "readme").unwrap();

    let plan = ImportPlan {
        chapters: vec![chapter(
            "One",
            vec![PlannedScene { notes: Some("Scene notes.".into()), ..scene("Dockside", "A.\n") }],
        )],
        notes: vec![
            PlannedNote { path: "places.md".into(), text: "Theirs.".into() },
            PlannedNote { path: "places.md".into(), text: "Theirs again.".into() },
            PlannedNote { path: "Research/People/mara.md".into(), text: "Mara.".into() },
        ],
        research: vec![
            PlannedFile { source: source.clone(), dest: "maps/calder.png".into() },
            PlannedFile { source: source.clone(), dest: "maps/calder.png".into() },
            PlannedFile { source: bare.clone(), dest: "README".into() },
            PlannedFile { source: bare, dest: "README".into() },
        ],
        ..Default::default()
    };
    let summary = apply(&mut project, &plan, "Harbour.scriv").unwrap();
    assert_eq!((summary.notes, summary.research), (4, 4));
    assert_eq!(summary.message, "Imported 1 scene from Harbour.scriv");

    assert_eq!(read(&root.join("notes/places.md")), "Mine.");
    assert_eq!(read(&root.join("notes/places 2.md")), "Theirs.");
    assert_eq!(read(&root.join("notes/places 3.md")), "Theirs again.");
    assert_eq!(read(&root.join("notes/Research/People/mara.md")), "Mara.");
    assert_eq!(read(&root.join("notes/dockside.md")), "My notes.");
    assert!(read(&root.join("notes/dockside 2.md")).ends_with("\n\nScene notes.\n"));
    assert_eq!(read(&root.join("research/maps/calder.png")), "old");
    assert_eq!(read(&root.join("research/maps/calder 2.png")), "new");
    assert_eq!(read(&root.join("research/maps/calder 3.png")), "new");
    assert_eq!(read(&root.join("research/README")), "readme");
    assert_eq!(read(&root.join("research/README 2")), "readme");
}

#[test]
fn a_bad_plan_writes_nothing() {
    let (dir, mut project) = temp_project();
    let root = project.root().to_path_buf();
    let structure = read(&root.join(crate::structure::STRUCTURE_FILE));
    let plans = [
        ImportPlan {
            chapters: vec![chapter("One", vec![scene("A", "A.\n")])],
            notes: vec![PlannedNote { path: "../escape.md".into(), text: "x".into() }],
            ..Default::default()
        },
        ImportPlan {
            chapters: vec![chapter("One", vec![scene("A", "A.\n")])],
            research: vec![PlannedFile { source: dir.path().join("missing.png"), dest: "a.png".into() }],
            ..Default::default()
        },
        ImportPlan {
            chapters: vec![chapter("One", vec![scene("A", "A.\n")])],
            notes: vec![PlannedNote { path: "/etc/passwd".into(), text: "x".into() }],
            ..Default::default()
        },
    ];
    for plan in &plans {
        assert!(apply(&mut project, plan, "x").is_err());
    }
    assert_eq!(read(&root.join(crate::structure::STRUCTURE_FILE)), structure);
    assert!(!dir.path().join("escape.md").exists());
    assert_eq!(Project::open(&root).unwrap().documents().count(), 1);
}

#[test]
fn new_project_has_only_the_plan() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Harbour");
    let plan = ImportPlan {
        chapters: vec![
            chapter("Arrival", vec![scene("Untitled scene", "A.\n")]),
            chapter("Chapter 1", vec![scene("Dawn", "B.\n")]),
        ],
        ..Default::default()
    };
    let (project, summary) = new_project(&path, "Harbour", &plan, "Harbour.scriv").unwrap();
    assert_eq!(summary.message, "Imported 2 scenes from Harbour.scriv");
    assert_eq!(project.title(), "Harbour");

    let project = Project::open(&path).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    assert_eq!(project.title(), "Harbour");
    let chapters: Vec<_> = project.chapters().collect();
    assert_eq!(chapters.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), vec!["Arrival", "Chapter 1"]);
    // The starting chapter and document are gone, so their IDs are free again.
    assert_eq!(project.structure.documents_in(&chapters[0].id).cloned().collect::<Vec<_>>(), vec![slug("untitled-scene")]);
    assert_eq!(chapters[1].id, slug("chapter-1"));
    assert_eq!(project.documents().count(), 2);
    assert!(project.unplaced_documents().is_empty());
    assert_eq!(project.document(&slug("untitled-scene")).unwrap().prose(), "A.\n");
}

#[test]
fn new_project_needs_an_empty_folder() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("x"), "").unwrap();
    assert!(matches!(new_project(dir.path(), "X", &ImportPlan::default(), "x"), Err(Error::AlreadyExists(_))));
}

#[test]
fn an_import_of_a_split_markdown_manuscript() {
    let (_dir, mut project) = temp_project();
    let doc = split::read_markdown("# One\n\nIt rained.[^1]\n\n***\n\nIt poured.\n\n# Two\n\nSun.\n\n[^1]: Always.\n");
    let plan = split::split(&doc, &split::guess_rules(&doc));
    let summary = apply(&mut project, &plan, "harbour.md").unwrap();
    assert_eq!(summary.message, "Imported 3 scenes from harbour.md");
    let project = Project::open(project.root()).unwrap();
    let chapters: Vec<_> = project.chapters().collect();
    assert_eq!(project.structure.documents_in(&chapters[1].id).cloned().collect::<Vec<_>>(), vec![slug("one-1"), slug("one-2")]);
    assert_eq!(project.document(&slug("one-1")).unwrap().meta().title, "One – 1");
    assert_eq!(project.document(&slug("one-1")).unwrap().prose(), "It rained.[^1]\n\n[^1]: Always.\n");
    assert_eq!(project.document(&slug("two")).unwrap().prose(), "Sun.\n");
}

#[test]
fn parts_become_the_level_above() {
    let (_dir, mut project) = temp_project();
    let section = |title: &str, up, chapters| PlannedSection { title: title.into(), up, chapters };
    let plan = ImportPlan {
        chapters: ["Prologue", "A", "B", "C"].map(|t| chapter(t, vec![scene(t, "Text.\n")])).to_vec(),
        sections: vec![section("Book One", 2, 1..4), section("Part One", 1, 1..3), section("Part Two", 1, 3..4)],
        ..Default::default()
    };
    let summary = apply(&mut project, &plan, "x.md").unwrap();
    assert_eq!(summary.sections, 2, "a novel of parts and chapters has no level for books");
    let places = |project: &Project| -> Vec<(String, String)> {
        project.chapters().map(|c| (c.title.clone(), project.section_path(&c.id))).collect()
    };
    let place = |title: &str, path: &str| (title.to_owned(), path.to_owned());
    assert_eq!(places(&project), [
        place("Chapter 1", ""),
        place("Prologue", ""),
        place("A", "Part One"),
        place("B", "Part One"),
        place("C", "Part Two"),
    ]);
    // Again, after a part: the prologue still stands on its own.
    apply(&mut project, &plan, "x.md").unwrap();
    assert_eq!(project.problems, []);
    assert_eq!(places(&project)[5], place("Prologue", ""));
}

#[test]
fn a_file_can_stay_whole_or_split_without_chapter_folders() {
    let mut doc = split::read_markdown("# The interview\n\nFirst *answer*.[^a]\n\n***\n\nLast answer.\n\n[^a]: Check this.");
    doc.warnings.push("A comment was omitted.".into());
    let whole = split::documents(&doc, "Interview", None);
    assert!(whole.flat);
    assert_eq!(whole.scene_count(), 1);
    let scene = &whole.chapters[0].scenes[0];
    assert_eq!(scene.title, "Interview");
    assert!(scene.prose.starts_with("# The interview"));
    assert!(scene.prose.contains("***"));
    assert!(scene.prose.contains("[^1]: Check this."));
    let scenes = split::documents(&doc, "Interview", Some(&split::SplitRules::default()));
    assert_eq!(scenes.scene_count(), 2);
    assert_eq!(scenes.chapters[0].scenes[0].title, "The interview");
    assert_eq!(scenes.warnings, doc.warnings);
    assert_eq!(whole.warnings, doc.warnings);

    let (_dir, mut project) = temp_project();
    let folder = project.new_folder("Excluded", None, None, None).unwrap();
    project.set_section_excluded(&folder, true).unwrap();
    let last = project.new_document("Last", Some(&folder), None, None, "Still here.", |_| {}).unwrap();
    apply_at(&mut project, &scenes, "Interview.md", Some(&folder), Some(0)).unwrap();
    let project = Project::open(project.root()).unwrap();
    let ids = project.structure.documents_in(&folder).collect::<Vec<_>>();
    assert_eq!(ids.len(), 3);
    assert_eq!(ids[2], &last);
    assert_eq!(project.document(&last).unwrap().prose().trim(), "Still here.");
    for id in ids {
        let item = project.structure.section_of(id).unwrap();
        assert_eq!(item.parent.as_ref(), Some(&folder));
        assert!(project.structure.is_excluded(&item.id));
    }
}

#[test]
fn chapter_import_advances_only_at_the_destination_depth() {
    let (_dir, mut project) = temp_project();
    let doc = split::read_markdown("# Part One\n\n## A\n\na\n\n## B\n\nb\n\n# Part Two\n\n## C\n\nc");
    let plan = split::split(&doc, &split::guess_rules(&doc));
    let before = project.structure.clone();
    assert!(apply_at(&mut project, &plan, "book", Some(&slug("gone")), Some(0)).is_err());
    assert_eq!(project.structure, before);
    apply_at(&mut project, &plan, "book", None, Some(0)).unwrap();
    let roots: Vec<_> = project.structure.sections.iter().filter(|s| s.parent.is_none()).map(|s| s.title.as_str()).collect();
    assert_eq!(roots, ["Part One", "Part Two", "Chapter 1"]);
}
