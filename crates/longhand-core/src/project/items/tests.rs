//! End-to-end item roles, including mixed-format projects and independent works.

use crate::manuscript::sample::{Sample, Selection};
use crate::manuscript::{Book, BookOptions};
use crate::structure::SectionRole::{Act, Book as Division, Chapter, Manuscript, Plain, Scene};
use crate::{Project, Slug};

fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("draft"), "Draft").unwrap();
    (dir, project)
}

fn export(p: &Project, manuscript: Option<&Slug>) -> Book {
    Book::from_project(p, manuscript, &BookOptions::default()).unwrap()
}

#[test]
fn settings_roll_back_document_title_on_structure_failure() {
    use crate::structure::{CollationHint, Opening, STRUCTURE_FILE};
    use crate::test_support::{Effect, Op, Plan};
    let (_dir, mut p) = project();
    let scene = p.create_document(Scene, "Original", None, None, "Prose", |_| {}).unwrap();
    let id = p.structure.section_of(&scene).unwrap().id.clone();
    let before = p.item_settings(&id).unwrap();
    let mut after = before.clone();
    after.title = "Revised".into();
    after.hint = Some(CollationHint::Section);
    after.opening = Opening::Recto;
    after.excluded = true;
    let fault = Plan::new(p.root(), STRUCTURE_FILE, vec![(Op::Rename, 1, Effect::Fail)]);
    assert!(p.set_item_settings(&before, &after).is_err());
    drop(fault);
    assert_eq!(p.item_settings(&id).unwrap(), before);
    assert_eq!(Project::open(p.root()).unwrap().item_settings(&id).unwrap(), before);
    p.set_item_settings(&before, &after).unwrap();
    let saved = Project::open(p.root()).unwrap();
    assert_eq!(saved.document(&scene).unwrap().prose(), "Prose");
    assert_eq!(saved.document(&scene).unwrap().meta().title, "Revised");
    assert_eq!(saved.structure.section(&id).unwrap().title, "Revised");
    assert_eq!(saved.structure.section(&id).unwrap().hint, after.hint);
    assert!(p.set_item_settings(&before, &after).is_err());
}

#[test]
fn changing_opening_preserves_a_legacy_role() {
    let (_dir, mut p) = project();
    let folder = p.create_folder(Chapter, "Chapter", None).unwrap();
    let before = p.item_settings(&folder).unwrap();
    assert_eq!(before.auto_hint, Some(crate::structure::CollationHint::Chapter));
    let mut after = before.clone();
    after.opening = crate::structure::Opening::NewPage;
    p.set_item_settings(&before, &after).unwrap();
    let saved = Project::open(p.root()).unwrap();
    assert_eq!(saved.structure.section(&folder).unwrap().role, Some(Chapter));
}

#[test]
fn a_scene_inside_a_shared_legacy_section_cannot_edit_its_parent() {
    let (_dir, mut p) = project();
    let folder = p.create_folder(Chapter, "Chapter", None).unwrap();
    let first = p.append_document(&folder, "First").unwrap();
    let second = p.append_document(&folder, "Second").unwrap();
    let owner = p.structure.section_of(&first).unwrap().id.clone();
    if owner != folder {
        // Older layouts can store both scenes directly under a container.
        p.structure.sections.retain(|section| !section.scenes.contains(&first) && !section.scenes.contains(&second));
        p.structure.section_mut(&folder).unwrap().scenes = vec![first.clone(), second.clone()];
    }
    assert!(p.document_settings(&first).is_none());
    assert!(p.document_settings(&second).is_none());
    assert_eq!(p.item_settings(&folder).unwrap().document, None);
}

#[test]
fn the_first_sequel_preserves_the_novel_and_shares_the_codex() {
    let (_dir, p) = project();
    let mut p = crate::project::older_format(p);
    let scene = p.structure.documents().next().unwrap().clone();
    p.save_document_prose(&scene, "First book").unwrap();
    let character = p.create_entity(&Slug::new("character").unwrap(), "Mara").unwrap();
    let original = export(&p, None);
    let before = p.structure.clone();
    assert!(p.add_top_level(Manuscript, " ").is_err());
    assert!(p.add_top_level(Chapter, "Wrong").is_err());
    assert_eq!(before, Project::open(p.root()).unwrap().structure);

    let second = p.add_top_level(Manuscript, "Sequel").unwrap();
    let first = p.document_manuscript(&scene).unwrap().id.clone();
    p.create_document(Chapter, "Home", Some(&second), None, "After", |_| {}).unwrap();
    let third = p.add_top_level(Manuscript, "Third").unwrap();
    let p = Project::open(p.root()).unwrap();
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    assert_eq!(p.manifest.format, 10);
    assert_eq!(p.manuscripts().map(|s| &s.id).collect::<Vec<_>>(), [&first, &second, &third]);
    assert_eq!(p.entity(&character).unwrap().meta().name, "Mara");
    let book = export(&p, Some(&first));
    assert_eq!(book.title, original.title);
    assert_eq!(book.id, original.id);
    assert_eq!(book.word_count(), 2);
    let sequel = export(&p, Some(&second));
    assert_ne!(book.id, sequel.id);
    assert_eq!(sequel.word_count(), 1);
}

#[test]
fn a_parallel_folder_can_hold_manuscripts_and_keeps_the_whole_original_order() {
    let (_dir, mut p) = project();
    let folder = p.create_folder(Plain, "Notes", None).unwrap();
    p.create_document(Chapter, "Closing", Some(&folder), None, "End", |_| {}).unwrap();
    let before = p.structure.clone();
    let mut stale = Project::open(p.root()).unwrap();
    let parallel = p.add_top_level(Plain, "Side stories").unwrap();
    assert!(stale.add_top_level(Manuscript, "Conflict").is_err());
    let story = p.create_folder(Manuscript, "Story", Some(&parallel)).unwrap();
    let p = Project::open(p.root()).unwrap();
    let first = p.manuscripts().next().unwrap();
    assert_eq!(p.structure.direct_children(None).len(), 2);
    assert_eq!(p.manuscript(&story).unwrap().parent.as_ref(), Some(&parallel));
    assert_eq!(p.structure.documents().collect::<Vec<_>>(), before.documents().collect::<Vec<_>>());
    for item in &before.sections {
        assert_eq!(p.manuscript_of(&item.id).unwrap().id, first.id);
    }
}

#[test]
fn presets_seed_plain_folders_and_documents_with_non_enforcing_hints() {
    use crate::levels::ProjectPreset;
    use crate::structure::CollationHint;
    for preset in ProjectPreset::ALL {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Project::create_with_preset(dir.path().join("draft"), "Draft", preset, &[]).unwrap();
        assert!(p.structure.mistakes(p.levels()).is_empty());
        assert_eq!(p.structure.documents().count(), 1);
        let parent = p.structure.sections.first().filter(|s| s.hint == Some(CollationHint::Book)).map(|s| s.id.clone());
        let part = p.new_folder("Part", parent.as_ref(), None, Some(CollationHint::Part)).unwrap();
        p.new_document("Draft", Some(&part), None, None, "After", |_| {}).unwrap();
        assert_eq!(
            export(&Project::open(p.root()).unwrap(), parent.as_ref()).word_count(),
            1
        );
    }
}

#[test]
fn hints_never_block_nesting_including_act_inside_act() {
    use crate::structure::CollationHint;
    let (_dir, mut p) = project();
    let chapter = p.chapters().next().unwrap().id.clone();
    let inside = p.new_folder("Inside", Some(&chapter), None, None).unwrap();
    let act1 = p.new_folder("Act One", Some(&inside), None, Some(CollationHint::Act)).unwrap();
    let act2 = p.new_folder("Act Two", Some(&act1), None, Some(CollationHint::Act)).unwrap();
    let vol = p.new_folder("Volume", Some(&act2), None, Some(CollationHint::Volume)).unwrap();
    p.new_document("Nested", Some(&vol), None, Some(CollationHint::Prologue), "Words", |_| {}).unwrap();
    assert!(p.structure.mistakes(p.levels()).is_empty());
    assert_eq!(export(&Project::open(p.root()).unwrap(), None).word_count(), 1);
}

#[test]
fn export_combines_scenes_without_printing_working_folders() {
    let (_dir, p) = project();
    let mut p = crate::project::older_format(p);
    let first = p.chapters().next().unwrap().id.clone();
    let start = p.structure.documents().next().unwrap().clone();
    p.save_document_prose(&start, "One").unwrap();
    let mut folder = first.clone();
    for _ in 0..18 {
        folder = p.create_folder(Plain, "Working notes", Some(&folder)).unwrap();
    }
    let second = p
        .create_document(Plain, "Letter", Some(&folder), None, "Two", |_| {})
        .unwrap();
    let book = p.create_folder(Division, "Autumn", None).unwrap();
    let act = p.create_folder(Act, "Arrival", Some(&book)).unwrap();
    let single = p
        .create_document(Chapter, "Home", Some(&act), None, "Three", |_| {})
        .unwrap();
    let p = Project::open(p.root()).unwrap();
    assert_eq!(p.manifest.format, 10);
    assert_eq!(p.chapter_place(&second).unwrap().section.id, first);
    assert_eq!(p.chapter_place(&second).unwrap().scene, 2);
    assert_eq!(p.chapter_place(&single).unwrap().number, 2);
    let b = export(&p, None);
    assert_eq!(b.chapters.len(), 2);
    assert_eq!(b.chapters[0].scenes.len(), 2);
    assert_eq!(b.chapters[1].title, "Home");
    assert_eq!(b.word_count(), 3);
    assert_eq!(
        b.divisions.iter().map(|d| d.title.as_str()).collect::<Vec<_>>(),
        ["Autumn", "Arrival"]
    );
    let sample = Sample::new(&p, None, &Selection::default()).unwrap();
    assert_eq!(sample.book.word_count(), 3);
}

#[test]
fn documents_cannot_hold_children_until_converted_to_folders() {
    let (_dir, mut p) = project();
    let folder = p.new_folder("A moment", None, None, None).unwrap();
    let doc = p.new_document("First beat", Some(&folder), None, None, "Knock", |_| {}).unwrap();
    let doc_sec = p.structure.section_of(&doc).unwrap().id.clone();
    assert!(p.new_document("Bad", Some(&doc_sec), None, None, "", |_| {}).is_err());
    let sub = p.make_folder(&doc).unwrap();
    assert!(p.structure.mistakes(p.levels()).is_empty());
    let other = p.new_document("Another beat", Some(&sub), None, None, "Open", |_| {}).unwrap();
    assert_eq!(p.document_parent(&other).unwrap().id, sub);
}

#[test]
fn import_targets_the_selected_folder_and_never_appends_inside_a_document() {
    use crate::import::{self, ImportPlan, PlannedChapter, PlannedScene, PlannedSection};
    let (_dir, mut p) = project();
    let folder = p.create_folder(Manuscript, "Long", None).unwrap();
    let doc = p
        .create_document(Manuscript, "Short", None, None, "Alone", |_| {})
        .unwrap();
    let file = p.document_manuscript(&doc).unwrap().id.clone();
    let plan = ImportPlan {
        chapters: vec![PlannedChapter {
            title: "Beginning".into(),
            scenes: vec![PlannedScene {
                title: "One".into(),
                prose: "First words".into(),
                ..Default::default()
            }],
        }],
        sections: vec![PlannedSection {
            title: "Start".into(),
            up: 1,
            chapters: 0..1,
        }],
        ..Default::default()
    };
    assert!(import::apply_into(&mut p, &plan, "source.md", Some(&file)).is_err());
    import::apply_into(&mut p, &plan, "source.md", Some(&folder)).unwrap();
    let p = Project::open(p.root()).unwrap();
    assert_eq!(export(&p, Some(&file)).word_count(), 1);
    let b = export(&p, Some(&folder));
    assert_eq!(b.word_count(), 2);
    assert_eq!(b.divisions[0].title, "Start");
    assert_eq!(b.chapters[0].title, "Beginning");
}

#[test]
fn plain_prose_and_a_file_chapter_follow_binder_order() {
    let (_dir, mut p) = project();
    let first = p.chapters().next().unwrap().id.clone();
    p.set_section_role(&first, Plain).unwrap();
    let a = p.structure.documents().next().unwrap().clone();
    p.save_document_prose(&a, "A").unwrap();
    let b = p
        .create_document(Plain, "Working title", None, None, "B", |_| {})
        .unwrap();
    let c = p.create_document(Chapter, "End", None, None, "C", |_| {}).unwrap();
    let book = export(&p, None);
    assert!(book.chapters[0].heading().is_empty());
    assert_eq!(book.chapters[0].scenes.len(), 2);
    assert_eq!(book.chapters[1].title, "End");
    assert!(p.step_document(&c, true).unwrap());
    let book = export(&p, None);
    assert_eq!(
        book.chapters.iter().map(|ch| &ch.scenes[0].id).collect::<Vec<_>>(),
        [&a, &c, &b]
    );
    assert!(book.chapters[2].heading().is_empty());
}

#[test]
fn manuscripts_may_be_documents_or_folders_and_splitting_keeps_the_work() {
    let (_dir, mut p) = project();
    let first = p.chapters().next().unwrap().id.clone();
    p.set_section_role(&first, Manuscript).unwrap();
    let shelf = p.create_folder(Plain, "Shelf", None).unwrap();
    let doc = p
        .create_document(Manuscript, "Two", Some(&shelf), None, "First. Second.", |_| {})
        .unwrap();
    let second = p.document_manuscript(&doc).unwrap().id.clone();
    let old = export(&p, Some(&second));
    assert_eq!(old.title, "Two");
    assert!(old.chapters[0].heading().is_empty());
    assert!(Book::from_project(&p, None, &BookOptions::default()).is_err());
    assert!(p.create_folder(Chapter, "Bad", Some(&second)).is_err());
    let tail = p.split_document(&doc, 6, "Tail").unwrap();
    let p = Project::open(p.root()).unwrap();
    assert_eq!(p.structure.section(&second).unwrap().hint, Some(crate::structure::CollationHint::Book));
    assert_eq!(p.document_parent(&tail).unwrap().id, second);
    assert_eq!(p.document_parent(&doc).unwrap().id, second);
    assert_eq!(export(&p, Some(&second)).id, old.id);
    assert_eq!(export(&p, Some(&second)).word_count(), 2);
    assert_eq!(export(&p, Some(&first)).word_count(), 0);
}

#[test]
fn each_work_restarts_numbering_and_bad_hand_edits_are_reported() {
    let (_dir, mut p) = project();
    let original = p.chapters().next().unwrap().id.clone();
    let a = p.create_folder(Manuscript, "The First", None).unwrap();
    p.move_section(&original, Some(&a)).unwrap();
    let b = p.create_folder(Manuscript, "The Second", None).unwrap();
    let scene = p.start_chapter("Begin", Some(&b), None, None).unwrap();
    let chapter = p.chapter_place(&scene).unwrap().section.id.clone();
    assert_eq!(p.chapter_place(&scene).unwrap().number, 1);
    assert_eq!(p.chapter_places()[&scene].number, 1);
    let mut broken = p.structure.clone();
    broken.section_mut(&b).unwrap().parent = Some(Slug::new("nonexistent").unwrap());
    assert!(broken.mistakes(p.levels()).iter().any(|problem| problem.section == b));
    let file = p.root().join(crate::structure::STRUCTURE_FILE);
    std::fs::write(&file, toml::to_string_pretty(&broken).unwrap()).unwrap();
    assert!(p.start_chapter("Stale", Some(&a), None, None).is_err());
    assert_eq!(p.documents().count(), 2);
    let reopened = Project::open(p.root()).unwrap();
    assert!(reopened.structure.section(&chapter).is_some());
    assert!(reopened.check_book_boundaries().is_err());
}

#[test]
fn a_document_chapter_becomes_a_folder_without_moving_the_prose_file() {
    let (_dir, mut p) = project();
    let doc = p
        .create_document(Plain, "Ending", None, None, "Last words.", |_| {})
        .unwrap();
    let id = p.structure.section_of(&doc).unwrap().id.clone();
    let path = p.document_path(&doc);
    let before = std::fs::read(&path).unwrap();
    p.set_section_role(&id, Chapter).unwrap();
    p.make_folder(&doc).unwrap();
    p.create_document(Scene, "End", Some(&id), None, "More.", |_| {})
        .unwrap();
    let p = Project::open(p.root()).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), before);
    assert_eq!(p.chapter_place(&doc).unwrap().section.id, id);
    // The empty starter chapter contributes no pages (docs/spec/interchange.md#io-029).
    let book = export(&p, None);
    assert_eq!(book.chapters.len(), 1);
    assert_eq!(book.chapters[0].id, id);
    assert_eq!(book.chapters[0].scenes.len(), 2);
}
