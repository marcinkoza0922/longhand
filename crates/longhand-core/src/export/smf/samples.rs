//! The sample books and options the exporters' tests share.
use super::super::{Contact, ManuscriptFont, ManuscriptOptions, PageSize};
use crate::manuscript::{Block, Book, Inline};

/// A book with every block and inline kind, for the writers' tests.
pub(in crate::export) fn sample_book() -> Book {
    use crate::manuscript::{Chapter, Note, Scene};
    use crate::scene::DocumentStatus;

    fn text(s: &str) -> Inline {
        Inline::Text(s.into())
    }
    fn para(content: Vec<Inline>) -> Block {
        Block::Paragraph(content)
    }
    fn scene(id: &str, blocks: Vec<Block>, words: usize) -> Scene {
        Scene { marker: None, id: crate::Slug::new(id).unwrap(), title: id.into(), status: DocumentStatus::Draft, blocks, words }
    }

    let one = vec![
        Block::Quote(vec![
            para(vec![text("The sea remembers everything.")]),
            Block::Quote(vec![para(vec![text("Nested, as a letter in a letter.")])]),
        ]),
        para(vec![
            text("Mara walked to the "),
            Inline::Emphasis(vec![text("harbour")]),
            text(" at dawn"),
            Inline::Note(1),
            text("."),
        ]),
        para(vec![
            text("Fish & chips < \"lobster\" > 'crab'"),
            Inline::Strong(vec![text(" loud"), Inline::Emphasis(vec![text(" and slanted")])]),
            text("."),
        ]),
        Block::SceneBreak,
        para(vec![
            Inline::SmallCaps(vec![text("The Gull")]),
            text(" was closed."),
            Inline::LineBreak,
            text("Second line  with two spaces."),
        ]),
        Block::Heading { level: 2, content: vec![text("Tuesday")] },
        para(vec![text("After the heading."), Inline::Raw("<kbd>x</kbd>".into())]),
        para(vec![text("Indented, after a paragraph.")]),
    ];
    let two = vec![
        Block::Centered(vec![para(vec![text("A centered line")])]),
        Block::Raw("- a list\n- of things".into()),
        para(vec![text("Second scene"), Inline::Note(2), text(".")]),
    ];
    let three = vec![para(vec![text("Chapter two begins.")])];
    Book {
        id: uuid::Uuid::nil(),
        title: "The Harbour & the Sea".into(),
        author: "Mara K. Hale".into(),
        byline: "M. K. Hale".into(),
        language: "en-GB".into(),
        scene_break: "* * *".into(),
        assets: std::collections::BTreeMap::new(),
        missing_assets: Vec::new(),
        chapters: vec![
            Chapter {
                opening: None,
                id: crate::Slug::new("one").unwrap(),
                title: "Chapter One".into(),
                scenes: vec![scene("arrival", one, 84_000), scene("gull", two, 210)],
            },
            Chapter {
                opening: None,
                id: crate::Slug::new("two").unwrap(),
                title: "Chapter <Two>".into(),
                scenes: vec![scene("later", three, 4)],
            },
        ],
        divisions: Vec::new(),
        navigation: Default::default(),
        notes: vec![
            Note { chapter: 0, blocks: vec![para(vec![text("Low tide, "), Inline::Emphasis(vec![text("probably")])])] },
            Note { chapter: 0, blocks: vec![para(vec![text("A second note & more.")])] },
        ],
    }
}

/// [`sample_book`] with its second chapter in a part of a book, so its
/// chapters' headings are of level 3.
pub(in crate::export) fn sample_book_in_parts() -> Book {
    use crate::manuscript::Division;
    let division = |id: &str, title: &str, level| Division {
        id: crate::Slug::new(id).unwrap(),
        title: title.into(),
        level,
        chapters: 1..2,
    };
    let divisions = vec![division("book-one", "Book One", 1), division("part-one", "Part <One>", 2)];
    Book { divisions, ..sample_book() }
}

/// Options with a full contact block.
pub(in crate::export) fn sample_options() -> ManuscriptOptions {
    ManuscriptOptions {
        draft: false,
        include_images: false,
        contact: Contact {
            legal_name: "Mara Kestrel Hale".into(),
            lines: vec!["12 Quay Street".into(), "Portwen, PW1 2AB".into(), "mara@example.com".into()],
        },
        page: PageSize::Letter,
        font: ManuscriptFont::Times,
    }
}
