//! Exports of a book made from fuzzed prose: `roundtrip` (Markdown read back
//! is the same text), `packages` (DOCX, ODT and EPUB are well-formed) and
//! `pdf` (the Typst markup compiles).

use std::io::{Cursor, Read as _};

use longhand_core::export::{self, Contact, EpubOptions, ManuscriptOptions};
use longhand_core::manuscript::{self, Block, Book, Chapter, Division, Inline, Note, Scene};
use longhand_core::scene::DocumentStatus;
use longhand_core::{Slug, import};
use uuid::Uuid;

use crate::input::{Input, SEPARATOR};

const TITLE: &str = "One";

/// Input: the prose.
pub fn roundtrip(data: &[u8]) {
    let Some(prose) = Input::new(data).text() else { return };
    let content = manuscript::parse(prose);
    // Syntax outside the dialect is kept as written, not understood, so it
    // may well read differently in another place.
    if content.blocks.iter().chain(content.notes.iter().flatten()).any(has_raw) {
        return;
    }
    let text = |c: &manuscript::SceneContent| (outline(&c.blocks), c.notes.iter().map(|n| outline(n)).collect::<Vec<_>>());
    let expected = text(&content);
    let markdown = export::markdown(&book(content, prose, TITLE));
    let heading = format!("\n# {TITLE}\n");
    let (_, body) = markdown.split_once(&heading).expect("export includes the chapter heading");
    let again = manuscript::parse(body);
    assert_eq!(text(&again), expected, "{prose:?} was exported as {body:?}");
}

/// Input: the prose and, separated, a title (also the author's name) and
/// the title of the part it is in, if it is in one.
pub fn packages(data: &[u8]) {
    let Some(book) = titled(data) else { return };
    let options = manuscript_options(&book);
    let docx = export::docx(&book, &options).expect("DOCX export works");
    well_formed(&docx, "DOCX");
    import::docx::read(&docx).expect("our own DOCX imports");
    let odt = export::odt(&book, &options).expect("ODT export works");
    well_formed(&odt, "ODT");
    import::odt::read(&odt).expect("our own ODT imports");
    let epub = EpubOptions { cover: None, modified: Some(jiff::Timestamp::UNIX_EPOCH) };
    well_formed(&export::epub(&book, &epub).expect("EPUB export works"), "EPUB");
}

/// Input: as for `packages`.
pub fn pdf(data: &[u8]) {
    let mut input = Input::new(data);
    let manuscript = input.flag();
    let Some(book) = titled(input.bytes()) else { return };
    let layout = if manuscript {
        longhand_pdf::Layout::Manuscript(manuscript_options(&book))
    } else {
        longhand_pdf::Layout::Book { trim: longhand_pdf::Trim::Digest }
    };
    longhand_pdf::pdf(&book, &layout)
        .map_err(|e| format!("{e}\n{}", longhand_pdf::typst_source(&book, &layout)))
        .expect("PDF export works");
}

fn titled(data: &[u8]) -> Option<Book> {
    let text = Input::new(data).text()?;
    let (prose, title) = text.split_once(SEPARATOR).unwrap_or((text, TITLE));
    let (title, part) = title.split_once(SEPARATOR).map_or((title, None), |(title, part)| (title, Some(part)));
    let mut book = book(manuscript::parse(prose), prose, title);
    book.divisions = part.map(|part| part_of(&book, part)).into_iter().collect();
    Some(book)
}

/// A part with every chapter of `book` in it.
fn part_of(book: &Book, title: &str) -> Division {
    let id = Slug::new("part").expect("a slug");
    Division { id, title: title.to_owned(), level: 1, chapters: 0..book.chapters.len() }
}

fn manuscript_options(book: &Book) -> ManuscriptOptions {
    let contact = Contact { legal_name: book.author.clone(), lines: book.title.lines().map(str::to_owned).collect() };
    ManuscriptOptions { contact, ..Default::default() }
}

/// A book of one scene, as `Book::from_project` would build it.
fn book(content: manuscript::SceneContent, prose: &str, title: &str) -> Book {
    let mut blocks = content.blocks;
    number_notes(&mut blocks);
    let notes = content.notes.into_iter().map(|mut blocks| {
        number_notes(&mut blocks);
        Note { chapter: 0, blocks }
    });
    let id = Slug::new("one").expect("a slug");
    let scene = Scene {
        marker: None,
        id: id.clone(),
        title: title.to_owned(),
        status: DocumentStatus::default(),
        blocks,
        words: longhand_core::text::word_count(prose),
    };
    Book {
        id: Uuid::nil(),
        title: title.to_owned(),
        author: title.to_owned(),
        byline: title.to_owned(),
        language: "en-US".to_owned(),
        scene_break: "* * *".to_owned(),
        divisions: Vec::new(),
        navigation: Default::default(),
        notes: notes.collect(),
        assets: std::collections::BTreeMap::new(),
        missing_assets: Vec::new(),
        chapters: vec![Chapter { opening: None, id, title: title.to_owned(), scenes: vec![scene] }],
    }
}

/// A scene's note indices (from 0) as a book's numbers (from 1).
fn number_notes(blocks: &mut [Block]) {
    fn inlines(content: &mut [Inline]) {
        for inline in content {
            match inline {
                Inline::Note(n) => *n += 1,
                Inline::Emphasis(c) | Inline::Strong(c) | Inline::Styled(_, _, c) | Inline::SmallCaps(c) => inlines(c),
                Inline::Text(_) | Inline::Image(_) | Inline::LineBreak | Inline::Raw(_) => {}
            }
        }
    }
    for block in blocks {
        match block {
            Block::Paragraph(c) | Block::Heading { content: c, .. } => inlines(c),
            Block::Quote(b) | Block::Centered(b) => number_notes(b),
            Block::Image(manuscript::Figure::PairedSpread { verso, recto, .. }) => {
                for side in [verso, recto] {
                    match side {
                        manuscript::SpreadSide::Text(b) => number_notes(b),
                        manuscript::SpreadSide::Image(_) => {}
                    }
                }
            }
            Block::Image(
                manuscript::Figure::Block { .. }
                | manuscript::Figure::Plate { .. }
                | manuscript::Figure::PanoramicSpread { .. },
            )
            | Block::VisibleBreak | Block::SceneBreak
            | Block::Raw(_) => {}
        }
    }
}

fn has_raw(block: &Block) -> bool {
    match block {
        Block::Raw(_) => true,
        Block::Paragraph(c) | Block::Heading { content: c, .. } => c.iter().any(is_raw),
        Block::Quote(b) | Block::Centered(b) => b.iter().any(has_raw),
        Block::Image(manuscript::Figure::PairedSpread { verso, recto, .. }) => {
            [verso, recto].into_iter().any(|side| match side {
                manuscript::SpreadSide::Text(b) => b.iter().any(has_raw),
                manuscript::SpreadSide::Image(_) => false,
            })
        }
        Block::Image(
            manuscript::Figure::Block { .. }
            | manuscript::Figure::Plate { .. }
            | manuscript::Figure::PanoramicSpread { .. },
        )
        | Block::VisibleBreak | Block::SceneBreak => false,
    }
}

fn is_raw(inline: &Inline) -> bool {
    match inline {
        Inline::Raw(_) => true,
        Inline::Emphasis(c) | Inline::Strong(c) | Inline::Styled(_, _, c) | Inline::SmallCaps(c) => c.iter().any(is_raw),
        Inline::Text(_) | Inline::Image(_) | Inline::Note(_) | Inline::LineBreak => false,
    }
}

/// What a reader sees of `blocks`: each one's kind and its words, without
/// formatting, and without blocks that show nothing. Plain spaces are
/// Markdown's to collapse; others (no-break, em) are text.
fn outline(blocks: &[Block]) -> Vec<String> {
    fn words(content: &[Inline], out: &mut String) {
        for inline in content {
            match inline {
                Inline::Text(t) | Inline::Raw(t) => out.push_str(t),
                Inline::Emphasis(c) | Inline::Strong(c) | Inline::Styled(_, _, c) | Inline::SmallCaps(c) => words(c, out),
                Inline::Image(_) => {}
                Inline::Note(_) => out.push('†'),
                Inline::LineBreak => out.push('\n'),
            }
        }
    }
    let line = |kind: &str, content: &[Inline]| {
        let mut text = String::new();
        words(content, &mut text);
        let plain_space = |c: char| c.is_ascii_whitespace() || c == '\u{b}';
        let text = text.split(plain_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
        if text.is_empty() { Vec::new() } else { vec![format!("{kind}{text}")] }
    };
    let nested = |kind: &str, blocks: &[Block]| outline(blocks).into_iter().map(|l| format!("{kind}{l}")).collect();
    blocks
        .iter()
        .flat_map(|block| match block {
            Block::Paragraph(c) => line("", c),
            Block::Heading { level, content } => line(&format!("h{level} "), content),
            Block::Quote(b) => nested("> ", b),
            Block::Centered(b) => nested("| ", b),
            Block::Image(manuscript::Figure::PairedSpread { verso, recto, .. }) => {
                [("left ", verso), ("right ", recto)].into_iter().flat_map(|(label, side)| match side {
                    manuscript::SpreadSide::Text(blocks) => nested(label, blocks),
                    manuscript::SpreadSide::Image(_) => Vec::new(),
                }).collect()
            }
            Block::Image(
                manuscript::Figure::Block { .. }
                | manuscript::Figure::Plate { .. }
                | manuscript::Figure::PanoramicSpread { .. },
            ) => Vec::new(),
            Block::VisibleBreak | Block::SceneBreak => vec!["***".to_owned()],
            Block::Raw(t) => vec![t.clone()],
        })
        .collect()
}

/// Every XML part of a zip package parses.
fn well_formed(bytes: &[u8], what: &str) {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("an export is a zip file");
    let mut checked = false;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).expect("its entries can be read");
        let name = file.name().expect("its entry name is valid UTF-8").into_owned();
        if ![".xml", ".rels", ".xhtml", ".opf", ".ncx"].iter().any(|ext| name.ends_with(ext)) {
            continue;
        }
        let mut xml = String::new();
        file.read_to_string(&mut xml).expect("XML parts are UTF-8");
        let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
        roxmltree::Document::parse_with_options(&xml, options)
            .map_err(|e| format!("{what}: {name}: {e}\n{xml}"))
            .expect("each XML part is well-formed");
        checked = true;
    }
    assert!(checked, "{what} contains no XML parts");
}
