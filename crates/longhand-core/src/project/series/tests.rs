//! Compatibility, book boundaries, metadata, multi-branch manuscripts and the saved series.

use std::fs;

use super::*;
use crate::import::{self, ImportPlan, PlannedChapter, PlannedScene, PlannedSection};
use crate::manuscript::{Book, BookOptions};
use crate::structure::schema::LevelChange;

fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

fn export(p: &Project, id: Option<&Slug>) -> Book {
    Book::from_project(p, id, &BookOptions::default()).unwrap()
}

#[test]
fn old_books_remain_one_work_until_explicitly_converted() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(dir.path()).unwrap();
    p.change_levels(&LevelChange::Add { parent: None, name: "Book".into() }).unwrap();
    p.change_levels(&LevelChange::Move { level: slug("part"), parent: Some(slug("book")), at: None }).unwrap();
    let b1 = p.create_section(&slug("book"), "Book 1", None).unwrap();
    let top_sections: Vec<Slug> = p.structure.sections.iter().filter(|s| s.parent.is_none() && s.id != b1).map(|s| s.id.clone()).collect();
    for s in top_sections {
        p.move_section(&s, Some(&b1)).unwrap();
    }
    let path = p.root().join(MANIFEST_FILE);
    let text = fs::read_to_string(&path).unwrap();
    let book = export(&p, None);
    let mut p = Project::open(dir.path()).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(export(&p, None), book);
    assert_eq!(book.divisions[0].title, "Book 1");
    let order = p.structure.clone();
    p.change_levels(&LevelChange::Manuscript { level: slug("book"), on: true }).unwrap();
    assert_eq!(p.structure, order);
    let text = fs::read_to_string(&path).unwrap();
    let format = format!("format = {}", crate::manifest::RELATED_FORMAT);
    assert!(text.contains(&format) && text.contains("role = \"manuscript\""), "{text}");
    assert!(Book::from_project(&p, None, &BookOptions::default()).is_err());
    assert_eq!(
        export(&p, Some(&slug("book-1"))).divisions,
        book.divisions[1..]
            .iter()
            .cloned()
            .map(|mut d| {
                d.level -= 1;
                d
            })
            .collect::<Vec<_>>()
    );
    fs::write(&path, text.replace(&format, "format = 4")).unwrap();
    assert!(Project::open(dir.path()).is_err());
}

#[test]
fn multiple_manuscripts_under_non_manuscript_sublevels_export_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path().join("World"), "World").unwrap();
    // Build: Trilogy › Book [Manuscript] › Part › Chapter, and Anthology › Story [Manuscript].
    p.change_levels(&LevelChange::Add { parent: None, name: "Trilogy".into() }).unwrap();
    p.change_levels(&LevelChange::Add { parent: Some(slug("trilogy")), name: "Book".into() }).unwrap();
    p.change_levels(&LevelChange::Move { level: slug("part"), parent: Some(slug("book")), at: None }).unwrap();
    p.change_levels(&LevelChange::Manuscript { level: slug("book"), on: true }).unwrap();
    p.change_levels(&LevelChange::Add { parent: None, name: "Anthology".into() }).unwrap();
    p.change_levels(&LevelChange::Add { parent: Some(slug("anthology")), name: "Story".into() }).unwrap();
    p.change_levels(&LevelChange::Manuscript { level: slug("story"), on: true }).unwrap();

    // Organize Book 1 under Trilogy 1, and Story 1 under Anthology 1.
    let trilogy = p.create_section(&slug("trilogy"), "First Trilogy", None).unwrap();
    let book1 = p.manuscripts().next().unwrap().id.clone();
    p.move_section(&book1, Some(&trilogy)).unwrap();
    p.save_document_prose(&slug("untitled-scene"), "Novel prose.").unwrap();

    let anthology = p.create_section(&slug("anthology"), "Short Tales", None).unwrap();
    let story1 = p.create_section(&slug("story"), "The Ferry", Some(&anthology)).unwrap();
    let story_scene = p.append_document(&story1, "Crossing").unwrap();
    p.save_document_prose(&story_scene, "Short story prose.").unwrap();

    let reopened = Project::open(p.root()).unwrap();
    assert_eq!(reopened.problems, []);
    assert_eq!(reopened.manuscripts().count(), 2);

    // Exporting Book 1 must NOT include "First Trilogy" as a division inside Book 1!
    let exported_book = export(&reopened, Some(&book1));
    assert!(exported_book.divisions.is_empty(), "{:?}", exported_book.divisions);
    assert_eq!(exported_book.chapters.len(), 1);

    // Exporting Story 1 must NOT include "Short Tales" as a division inside Story 1!
    let exported_story = export(&reopened, Some(&story1));
    assert_eq!(exported_story.title, "The Ferry");
    assert!(exported_story.divisions.is_empty(), "{:?}", exported_story.divisions);
    assert_eq!(exported_story.chapters.len(), 1);
}

#[test]
fn two_books_share_mara_and_keep_their_own_exports_after_a_move_and_id_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(dir.path()).unwrap();
    let original = export(&p, None);
    let first = p.convert_to_series("Harbour").unwrap();
    let second = p.create_section(&slug("manuscript"), "Open Water", Some(&first)).unwrap();
    let plan = ImportPlan {
        chapters: vec![PlannedChapter {
            title: "Chapter 1".into(),
            scenes: vec![PlannedScene {
                title: "Departure".into(),
                prose: "Mara sailed.[^1]\n\n[^1]: Sequel note.".into(),
                ..Default::default()
            }],
        }],
        sections: vec![PlannedSection { title: "At sea".into(), up: 1, chapters: 0..1 }],
        ..Default::default()
    };
    let before = p.structure.clone();
    assert!(import::apply(&mut p, &plan, "draft.md").is_err());
    assert!(import::apply_into(&mut p, &plan, "draft.md", Some(&slug("missing-folder"))).is_err());
    assert_eq!(p.structure, before);
    import::apply_into(&mut p, &plan, "draft.md", Some(&second)).unwrap();
    assert_eq!(p.document_manuscript(&slug("departure")).unwrap().id, second);
    let path = p.root().join(MANIFEST_FILE);
    let text = fs::read_to_string(&path).unwrap()
        + r#"
[export]
cover = "research/shared.jpg"
byline = "Default"

[manuscript.books.open-water]
byline = "Pen name" # keep me
cover = "research/sequel.jpg"

[manuscript.books.open-water.goals]
words = 12345
"#;
    p.write_manifest_text(&text).unwrap();
    let a = export(&p, Some(&first));
    let b = export(&p, Some(&second));
    assert_eq!(a.chapters, original.chapters);
    assert_eq!(a.divisions, original.divisions);
    assert_eq!(a.notes, original.notes);
    assert_eq!((a.title.as_str(), a.byline.as_str()), ("Harbour", "Default"));
    assert_eq!((b.title.as_str(), b.byline.as_str()), ("Open Water", "Pen name"));
    assert_ne!(a.id, b.id);
    assert_eq!(b.chapters.len(), 1);
    assert_eq!(b.divisions[0].title, "At sea");
    assert_eq!(b.notes.len(), 1);
    assert_eq!(b.notes[0].chapter, 0);
    assert!(crate::export::markdown(&b).contains("Mara sailed.[^1]"));
    check_packages(&a, &b);
    assert_eq!(p.book_cover(Some(&first)), Some("research/shared.jpg"));
    let new = slug("sequel");
    p.change_section_id(&second, &new).unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    assert_eq!(export(&p, Some(&new)), b);
    assert!(fs::read_to_string(&path).unwrap().contains("# keep me"));
    assert_eq!(p.book_cover(Some(&new)), Some("research/sequel.jpg"));
    assert_eq!(p.book_goals(Some(&new)).words, Some(12345));
    assert_eq!(p.book_goals(Some(&new)).daily, p.manifest.goals.daily);
    assert!(p.book_settings(Some(&second)).is_none());
    let chapter = slug("the-admiralty");
    let text = crate::manifest::edit::set_key(&fs::read_to_string(&path).unwrap(), &format!("manuscript.books.{new}.stage"), Some(&"editing".into())).unwrap();
    p.write_manifest_text(&text).unwrap();
    assert_eq!(p.effective_stage(p.manuscript_of(&chapter).map(|s| &s.id)), crate::levels::Stage::Draft);
    p.move_section(&chapter, Some(&new)).unwrap();
    assert_eq!(p.effective_stage(p.manuscript_of(&chapter).map(|s| &s.id)), crate::levels::Stage::Editing);
    let mut p = Project::open(dir.path()).unwrap();
    assert_eq!(export(&p, Some(&new)).chapters.len(), 2);
    assert_eq!(export(&p, Some(&first)).chapters.len(), 3);
    assert_eq!(a.word_count() + b.word_count(), p.manuscript_word_count());
    p.change_levels(&LevelChange::Manuscript { level: slug("manuscript"), on: false }).unwrap();
    let p = Project::open(dir.path()).unwrap();
    assert_eq!(p.manifest.format, crate::manifest::RELATED_FORMAT);
    assert!(p.manifest.manuscript.books.is_empty());
    assert_eq!(export(&p, None).chapters.len(), 5);
}

fn check_packages(first: &Book, sequel: &Book) {
    use crate::export::{self, EpubOptions, ManuscriptOptions};
    use std::io::{Cursor, Read};

    fn part(bytes: &[u8], name: &str) -> String {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut text = String::new();
        archive.by_name(name).unwrap().read_to_string(&mut text).unwrap();
        text
    }

    let opts = ManuscriptOptions::default();
    for (book, own, other) in [(first, "The ship came in", "Mara sailed"), (sequel, "Mara sailed", "The ship came in")]
    {
        let epub = export::epub(book, &EpubOptions::default()).unwrap();
        let package = part(&epub, "OEBPS/content.opf");
        assert!(package.contains(&book.id.to_string()));
        assert!(package.contains(&book.title) && package.contains(&book.byline));
        for body in [
            part(&export::docx(book, &opts).unwrap(), "word/document.xml"),
            part(&export::odt(book, &opts).unwrap(), "content.xml"),
            part(&epub, "OEBPS/chapter-1.xhtml"),
        ] {
            assert!(body.contains(own) && !body.contains(other), "{body}");
        }
    }
    let epub = export::epub(sequel, &EpubOptions::default()).unwrap();
    let chapter = part(&epub, "OEBPS/chapter-1.xhtml");
    assert!(chapter.contains("Sequel note."));
    for link in [r##"href="#fn1""##, r#"id="fn1""#, r##"href="#fnref1""##, r#"id="fnref1""#] {
        assert!(chapter.contains(link), "{link} missing from {chapter}");
    }
}

#[test]
fn stage_inheritance_and_explicit_draft_follow_books() {
    use crate::levels::Stage;
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path(), "Harbour").unwrap();
    let scene = slug("untitled-scene");
    let before = export(&project, None);
    let goals = project.manifest.goals.clone();
    let feedback = project.review(None).0;
    let path = project.root().join(MANIFEST_FILE);
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.contains("stage ="));
    assert_eq!(project.effective_stage(None), Stage::Draft);
    for stage in Stage::ALL {
        let edited = crate::manifest::edit::set_key(&text, "manuscript.stage", Some(&stage.key().into())).unwrap();
        project.write_manifest_text(&edited).unwrap();
        assert_eq!(Project::open(dir.path()).unwrap().effective_stage(None), stage);
        assert_eq!(export(&project, None), before);
        assert_eq!(project.manifest.goals, goals);
        assert_eq!(project.review(None).0, feedback);
    }
    assert!(project.write_manifest_text(&crate::manifest::edit::set_key(&text, "manuscript.stage", Some(&"unknown".into())).unwrap()).is_err());
    let first = project.convert_to_series("Harbour").unwrap();
    let edited = fs::read_to_string(&path).unwrap().replace("stage = \"complete\"", "stage = \"revision\"");
    let key = format!("manuscript.books.{first}.stage");
    let edited = crate::manifest::edit::set_key(&edited, &key, Some(&"draft".into())).unwrap();
    project.write_manifest_text(&edited).unwrap();
    assert_eq!(project.effective_stage(Some(&first)), Stage::Draft);
    let second = project.create_section(&slug("manuscript"), "Second", Some(&first)).unwrap();
    let third = project.create_section(&slug("manuscript"), "Third", Some(&second)).unwrap();
    assert_eq!(project.effective_stage(Some(&second)), Stage::Revision);
    assert_eq!(project.effective_stage(Some(&third)), Stage::Revision);
    let renamed = slug("new-harbour");
    project.change_section_id(&first, &renamed).unwrap();
    assert_eq!(project.effective_stage(Some(&renamed)), Stage::Draft);
    assert_eq!(project.document_manuscript(&scene).unwrap().id, renamed);
    let edited = crate::manifest::edit::set_key(&fs::read_to_string(&path).unwrap(), &format!("manuscript.books.{renamed}.stage"), None).unwrap();
    project.write_manifest_text(&edited).unwrap();
    assert_eq!(project.effective_stage(Some(&renamed)), Stage::Revision);
}
