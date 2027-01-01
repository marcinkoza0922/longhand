//! Tests for building the manuscript model from a project.
use super::*;
use crate::scene::DocumentStatus;
use crate::structure::schema::LevelChange;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn t(text: &str) -> Inline {
    Inline::Text(text.into())
}

fn pt(text: &str) -> Block {
    Block::Paragraph(vec![t(text)])
}

/// The project has three chapters and one unplaced document. "Port Calder"
/// has two documents, both with a `[^1]`. "Interlude" is empty and
/// "The Admiralty" has one document.
fn project(dir: &std::path::Path) -> Project {
    let mut project = Project::create(dir.join("novel"), "Harbour").unwrap();
    let first = slug("chapter-1");
    project.rename_section(&first, "Port Calder").unwrap();
    let arrival = slug("untitled-scene");
    project.save_document_prose(&arrival, "The ship came in.[^1]\n\n[^1]: On the evening tide.").unwrap();
    let tower = project.append_document(&first, "The Tower").unwrap();
    project
        .save_document_prose(
            &tower,
            "Ninety-one stairs.[^1] And a *window*.[^w]\n\n[^1]: She counted.\n[^w]: Facing the sea[^1].",
        )
        .unwrap();
    project.create_chapter("Interlude").unwrap();
    let admiralty = project.create_chapter("The Admiralty").unwrap();
    let audience = project.append_document(&admiralty, "The Audience").unwrap();
    project.save_document_prose(&audience, "No chairs.[^x]\n\n[^x]: A compliment.").unwrap();
    let cut = project.append_document(&admiralty, "Cut").unwrap();
    project.save_document_prose(&cut, "Never exported.[^1]\n\n[^1]: Gone.").unwrap();
    project.place_document(&cut, None).unwrap();
    project
}

fn set_status(project: &mut Project, id: &str, status: DocumentStatus) {
    let mut meta = project.document(&slug(id)).unwrap().meta().clone();
    meta.status = status;
    project.set_document_meta(meta).unwrap();
}

fn scene_ids(book: &Book) -> Vec<Vec<&str>> {
    book.chapters.iter().map(|c| c.scenes.iter().map(|s| s.id.as_str()).collect()).collect()
}

#[test]
fn chapters_and_scenes_in_order_without_empty_chapters_or_unplaced_scenes() {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path());
    let book = Book::from_project(&project, None, &BookOptions::default()).unwrap();
    assert_ne!(book.id, project.manifest.id, "the public identifier keeps the project UUID private");
    assert_eq!(book.title, "Harbour");
    let chapters: Vec<_> = book.chapters.iter().map(|c| (c.id.as_str(), c.title.as_str())).collect();
    assert_eq!(chapters, [("chapter-1", "Port Calder"), ("the-admiralty", "The Admiralty")]);
    assert_eq!(scene_ids(&book), [vec!["untitled-scene", "the-tower"], vec!["the-audience"]]);
    let tower = &book.chapters[0].scenes[1];
    assert_eq!(tower.title, "The Tower");
    assert_eq!(tower.status, DocumentStatus::Draft);
    assert_eq!(tower.words, project.document_word_count(&slug("the-tower")));
    assert_eq!(book.word_count(), project.manuscript_word_count());
}

#[test]
fn footnotes_are_numbered_through_the_book() {
    let dir = tempfile::tempdir().unwrap();
    let book = Book::from_project(&project(dir.path()), None, &BookOptions::default()).unwrap();
    let scene = |c: usize, s: usize| &book.chapters[c].scenes[s].blocks;
    assert_eq!(scene(0, 0), &[Block::Paragraph(vec![t("The ship came in."), Inline::Note(1)])]);
    assert_eq!(
        scene(0, 1),
        &[Block::Paragraph(vec![
            t("Ninety-one stairs."),
            Inline::Note(2),
            t(" And a "),
            Inline::Emphasis(vec![t("window")]),
            t("."),
            Inline::Note(3),
        ])]
    );
    assert_eq!(scene(1, 0), &[Block::Paragraph(vec![t("No chairs."), Inline::Note(4)])]);
    let notes: Vec<_> = book.notes.iter().map(|n| (n.chapter, n.blocks.clone())).collect();
    assert_eq!(
        notes,
        [
            (0, vec![pt("On the evening tide.")]),
            (0, vec![pt("She counted.")]),
            // A note's own reference is renumbered too.
            (0, vec![Block::Paragraph(vec![t("Facing the sea"), Inline::Note(2), t(".")])]),
            (1, vec![pt("A compliment.")]),
        ]
    );
}

#[test]
fn the_status_filter_leaves_out_scenes_and_their_notes() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = project(dir.path());
    set_status(&mut project, "untitled-scene", DocumentStatus::Idea);
    set_status(&mut project, "the-tower", DocumentStatus::Final);
    set_status(&mut project, "the-audience", DocumentStatus::Revised);

    let all = Book::from_project(&project, None, &BookOptions::default()).unwrap();
    assert_eq!(scene_ids(&all), [vec!["untitled-scene", "the-tower"], vec!["the-audience"]]);

    let revised = Book::from_project(&project, None, &BookOptions { min_status: Some(DocumentStatus::Revised) }).unwrap();
    assert_eq!(scene_ids(&revised), [vec!["the-tower"], vec!["the-audience"]]);
    // The tower's notes are now 1 and 2.
    assert_eq!(revised.notes.len(), 3);
    assert_eq!(revised.notes[0].blocks, vec![pt("She counted.")]);
    assert_eq!(revised.notes[1].blocks, vec![Block::Paragraph(vec![t("Facing the sea"), Inline::Note(1), t(".")])]);

    let final_only = Book::from_project(&project, None, &BookOptions { min_status: Some(DocumentStatus::Final) }).unwrap();
    assert_eq!(scene_ids(&final_only), [vec!["the-tower"]]);
    assert_eq!(final_only.word_count(), project.document_word_count(&slug("the-tower")));

    // `[export] include` is the project's own filter; no status keeps every scene.
    project.manifest.export.include = Some(DocumentStatus::Final);
    assert_eq!(scene_ids(&Book::from_project(&project, None, &BookOptions::for_project(&project)).unwrap()), [vec!["the-tower"]]);
    assert_eq!(Book::from_project(&project, None, &BookOptions::default()).unwrap(), all);
    let idea = BookOptions { min_status: Some(DocumentStatus::Idea) };
    assert_eq!(Book::from_project(&project, None, &idea).unwrap().chapters.len(), 2);
}

#[test]
fn nothing_left_is_an_empty_book() {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path());
    let book = Book::from_project(&project, None, &BookOptions { min_status: Some(DocumentStatus::Final) }).unwrap();
    assert!(book.chapters.is_empty());
    assert!(book.notes.is_empty());
    assert_eq!(book.word_count(), 0);
}

#[test]
fn byline_falls_back_to_the_author() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = project(dir.path());
    project.manifest.author = "Margaret Hale".into();
    let book = Book::from_project(&project, None, &BookOptions::default()).unwrap();
    assert_eq!((book.author.as_str(), book.byline.as_str()), ("Margaret Hale", "Margaret Hale"));
    project.manifest.export.byline = "M. K. Hale".into();
    let book = Book::from_project(&project, None, &BookOptions::default()).unwrap();
    assert_eq!((book.author.as_str(), book.byline.as_str()), ("Margaret Hale", "M. K. Hale"));
}

#[test]
fn language_comes_from_the_dialect() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = project(dir.path());
    let mut language = |dialect: Option<&str>| {
        project.manifest.language.dialect = dialect.map(str::to_owned);
        Book::from_project(&project, None, &BookOptions::default()).unwrap().language
    };
    assert_eq!(language(None), "en-US");
    assert_eq!(language(Some("american")), "en-US");
    assert_eq!(language(Some("British")), "en-GB");
    assert_eq!(language(Some("canadian")), "en-CA");
    assert_eq!(language(Some("australian")), "en-AU");
    assert_eq!(language(Some("indian")), "en-IN");
    assert_eq!(language(Some("en-NZ")), "en-NZ");
    assert_eq!(language(Some("not a tag")), "en-US");
}

#[test]
fn scene_break_comes_from_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = project(dir.path());
    assert_eq!(Book::from_project(&project, None, &BookOptions::default()).unwrap().scene_break, "* * *");
    project.manifest.export.scene_break = Some("❦".into());
    assert_eq!(Book::from_project(&project, None, &BookOptions::default()).unwrap().scene_break, "❦");
}

/// The divisions as `(id, level, chapters)`.
fn divisions(book: &Book) -> Vec<(&str, u8, Range<usize>)> {
    book.divisions.iter().map(|d| (d.id.as_str(), d.level, d.chapters.clone())).collect()
}

#[test]
fn parts_hold_their_written_chapters() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = project(dir.path());
    let part = slug("part");
    // The first chapter stays outside, as a prologue would.
    let one = project.create_section(&part, "Part One", Some(&slug("chapter-1"))).unwrap();
    let empty = project.create_section(&part, "Part Two", Some(&one)).unwrap();
    for id in ["interlude", "the-admiralty"] {
        project.move_section(&slug(id), Some(&one)).unwrap();
    }
    assert_eq!(project.structure.documents_in(&empty).count(), 0);
    let book = Book::from_project(&project, None, &BookOptions::default()).unwrap();
    assert_eq!(divisions(&book), [("part-one", 1, 1..2)], "a part with nothing in it is left out");
    let contents: Vec<_> = (book.contents().into_iter())
        .map(|(depth, item)| match item {
            Item::Division(d) => (depth, d.id.as_str()),
            Item::Chapter(c) => (depth, c.id.as_str()),
        })
        .collect();
    assert_eq!(contents, [(0, "chapter-1"), (0, "part-one"), (1, "the-admiralty")]);
    assert_eq!(book.chapter_level(), 2);

    // A level that isn't in the book leaves no trace of itself.
    let change = LevelChange::InBook { level: part, in_book: false };
    project.change_levels(&change).unwrap();
    let book = Book::from_project(&project, None, &BookOptions::default()).unwrap();
    assert_eq!(divisions(&book), []);
    assert_eq!(book.chapter_level(), 1);
    assert_eq!(scene_ids(&book).len(), 2);
}

#[test]
fn headings_count_only_the_levels_the_book_uses() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = project(dir.path());
    // Book › Part › Chapter, with no Part made.
    project.change_levels(&LevelChange::Add { parent: None, name: "Book".into() }).unwrap();
    project.change_levels(&LevelChange::Move {
        level: slug("part"),
        parent: Some(slug("book")),
        at: None,
    }).unwrap();
    let book_sec = project.create_section(&slug("book"), "Book 1", None).unwrap();
    let chapters: Vec<Slug> = project.chapters().map(|c| c.id.clone()).collect();
    for ch in chapters {
        project.move_section(&ch, Some(&book_sec)).unwrap();
    }
    let book = Book::from_project(&project, None, &BookOptions::default()).unwrap();
    assert_eq!(book.divisions.len(), 1);
    assert_eq!((book.divisions[0].level, book.divisions[0].chapters.clone()), (1, 0..2));
    assert_eq!(book.chapter_level(), 2);
}
