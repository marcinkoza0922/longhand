//! Tests for building the manuscript model from a project.
use super::*;
use crate::scene::SceneStatus;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn t(text: &str) -> Inline {
    Inline::Text(text.into())
}

fn pt(text: &str) -> Block {
    Block::Paragraph(vec![t(text)])
}

/// A project with three chapters: "Port Calder" (two scenes, both with a
/// `[^1]`), "Interlude" (empty) and "The Admiralty" (one scene), and one
/// scene left out of the manuscript.
fn project(dir: &std::path::Path) -> Project {
    let mut project = Project::create(dir.join("novel"), "Harbour").unwrap();
    let first = slug("chapter-1");
    project.rename_chapter(&first, "Port Calder").unwrap();
    let arrival = slug("untitled-scene");
    project.save_scene_prose(&arrival, "The ship came in.[^1]\n\n[^1]: On the evening tide.").unwrap();
    let tower = project.create_scene(&first, "The Tower").unwrap();
    project
        .save_scene_prose(
            &tower,
            "Ninety-one stairs.[^1] And a *window*.[^w]\n\n[^1]: She counted.\n[^w]: Facing the sea[^1].",
        )
        .unwrap();
    project.create_chapter("Interlude").unwrap();
    let admiralty = project.create_chapter("The Admiralty").unwrap();
    let audience = project.create_scene(&admiralty, "The Audience").unwrap();
    project.save_scene_prose(&audience, "No chairs.[^x]\n\n[^x]: A compliment.").unwrap();
    let cut = project.create_scene(&admiralty, "Cut").unwrap();
    project.save_scene_prose(&cut, "Never exported.[^1]\n\n[^1]: Gone.").unwrap();
    project.place_scene(&cut, None).unwrap();
    project
}

fn set_status(project: &mut Project, id: &str, status: SceneStatus) {
    let mut meta = project.scene(&slug(id)).unwrap().meta().clone();
    meta.status = status;
    project.set_scene_meta(meta).unwrap();
}

fn scene_ids(book: &Book) -> Vec<Vec<&str>> {
    book.chapters.iter().map(|c| c.scenes.iter().map(|s| s.id.as_str()).collect()).collect()
}

#[test]
fn chapters_and_scenes_in_order_without_empty_chapters_or_unplaced_scenes() {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path());
    let book = Book::from_project(&project, &BookOptions::default());
    assert_eq!(book.id, project.manifest.id);
    assert_eq!(book.title, "Harbour");
    let chapters: Vec<_> = book.chapters.iter().map(|c| (c.id.as_str(), c.title.as_str())).collect();
    assert_eq!(chapters, [("chapter-1", "Port Calder"), ("the-admiralty", "The Admiralty")]);
    assert_eq!(scene_ids(&book), [vec!["untitled-scene", "the-tower"], vec!["the-audience"]]);
    let tower = &book.chapters[0].scenes[1];
    assert_eq!(tower.title, "The Tower");
    assert_eq!(tower.status, SceneStatus::Draft);
    assert_eq!(tower.words, project.scene_word_count(&slug("the-tower")));
    assert_eq!(book.word_count(), project.manuscript_word_count());
}

#[test]
fn footnotes_are_numbered_through_the_book() {
    let dir = tempfile::tempdir().unwrap();
    let book = Book::from_project(&project(dir.path()), &BookOptions::default());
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
    set_status(&mut project, "untitled-scene", SceneStatus::Idea);
    set_status(&mut project, "the-tower", SceneStatus::Final);
    set_status(&mut project, "the-audience", SceneStatus::Revised);

    let all = Book::from_project(&project, &BookOptions::default());
    assert_eq!(scene_ids(&all), [vec!["untitled-scene", "the-tower"], vec!["the-audience"]]);

    let revised = Book::from_project(&project, &BookOptions { min_status: Some(SceneStatus::Revised) });
    assert_eq!(scene_ids(&revised), [vec!["the-tower"], vec!["the-audience"]]);
    // The tower's notes are now 1 and 2.
    assert_eq!(revised.notes.len(), 3);
    assert_eq!(revised.notes[0].blocks, vec![pt("She counted.")]);
    assert_eq!(revised.notes[1].blocks, vec![Block::Paragraph(vec![t("Facing the sea"), Inline::Note(1), t(".")])]);

    let final_only = Book::from_project(&project, &BookOptions { min_status: Some(SceneStatus::Final) });
    assert_eq!(scene_ids(&final_only), [vec!["the-tower"]]);
    assert_eq!(final_only.word_count(), project.scene_word_count(&slug("the-tower")));

    // `[export] include` is the project's own filter; no status keeps every scene.
    project.manifest.export.include = Some(SceneStatus::Final);
    assert_eq!(scene_ids(&Book::from_project(&project, &BookOptions::for_project(&project))), [vec!["the-tower"]]);
    assert_eq!(Book::from_project(&project, &BookOptions::default()), all);
    let idea = BookOptions { min_status: Some(SceneStatus::Idea) };
    assert_eq!(Book::from_project(&project, &idea).chapters.len(), 2);
}

#[test]
fn nothing_left_is_an_empty_book() {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path());
    let book = Book::from_project(&project, &BookOptions { min_status: Some(SceneStatus::Final) });
    assert!(book.chapters.is_empty());
    assert!(book.notes.is_empty());
    assert_eq!(book.word_count(), 0);
}

#[test]
fn byline_falls_back_to_the_author() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = project(dir.path());
    project.manifest.author = "Margaret Hale".into();
    let book = Book::from_project(&project, &BookOptions::default());
    assert_eq!((book.author.as_str(), book.byline.as_str()), ("Margaret Hale", "Margaret Hale"));
    project.manifest.export.byline = "M. K. Hale".into();
    let book = Book::from_project(&project, &BookOptions::default());
    assert_eq!((book.author.as_str(), book.byline.as_str()), ("Margaret Hale", "M. K. Hale"));
}

#[test]
fn language_comes_from_the_dialect() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = project(dir.path());
    let mut language = |dialect: Option<&str>| {
        project.manifest.language.dialect = dialect.map(str::to_owned);
        Book::from_project(&project, &BookOptions::default()).language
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
    assert_eq!(Book::from_project(&project, &BookOptions::default()).scene_break, "* * *");
    project.manifest.export.scene_break = Some("❦".into());
    assert_eq!(Book::from_project(&project, &BookOptions::default()).scene_break, "❦");
}
