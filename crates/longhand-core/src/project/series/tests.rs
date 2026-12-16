//! Compatibility, book boundaries, metadata and the saved series.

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

fn series() -> LevelChange {
    LevelChange::Series { title: "Harbour".into() }
}

#[test]
fn old_books_remain_one_work_until_explicitly_converted() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(dir.path()).unwrap();
    p.change_levels(&LevelChange::Add { at: 0, name: "Book".into(), required: true }).unwrap();
    let path = p.root().join(MANIFEST_FILE);
    let text = fs::read_to_string(&path).unwrap();
    let book = export(&p, None);
    let mut p = Project::open(dir.path()).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(export(&p, None), book);
    assert_eq!(book.divisions[0].title, "Book 1");
    let order = p.structure.clone();
    p.plan_levels(&series()).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(p.structure, order);
    p.change_levels(&LevelChange::Manuscripts(true)).unwrap();
    assert_eq!(p.structure, order);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("format = 5") && text.contains("role = \"manuscript\""), "{text}");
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
    for invalid in [text.replace("format = 5", "format = 4"), text.replace("required = true", "required = false")] {
        fs::write(&path, invalid).unwrap();
        assert!(Project::open(dir.path()).is_err());
    }
}

#[test]
fn two_books_share_mara_and_keep_their_own_exports_after_a_move_and_id_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = crate::sample::create(dir.path()).unwrap();
    let original = export(&p, None);
    p.change_levels(&series()).unwrap();
    let first = slug("harbour");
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
    assert!(import::apply_into(&mut p, &plan, "draft.md", Some(&slug("chapter-1"))).is_err());
    assert_eq!(p.structure, before);
    import::apply_into(&mut p, &plan, "draft.md", Some(&second)).unwrap();
    assert_eq!(p.scene_manuscript(&slug("departure")).unwrap().id, second);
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
    p.move_section(&chapter, Some(&new)).unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    assert_eq!(export(&p, Some(&new)).chapters.len(), 2);
    assert_eq!(export(&p, Some(&first)).chapters.len(), 1);
    assert_eq!(a.word_count() + b.word_count(), p.manuscript_word_count());
    p.structure.section_mut(&chapter).unwrap().parent = None;
    let error = Book::from_project(&p, Some(&first), &BookOptions::default()).unwrap_err();
    assert!(error.to_string().contains("The Admiralty"), "{error}");
    p.structure.section_mut(&chapter).unwrap().parent = Some(new);
    p.change_levels(&LevelChange::Remove(slug("manuscript"))).unwrap();
    let p = Project::open(dir.path()).unwrap();
    assert_eq!(p.manifest.format, 4);
    assert!(p.manifest.manuscript.books.is_empty());
    assert_eq!(export(&p, None).chapters.len(), 3);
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
