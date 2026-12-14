//! What the DOCX and ODT writers share for Standard Manuscript Format
//! (`docs/design/import-export/export.md`): the cover's lines, the running
//! head, the page geometry, and the book flattened into a list of paragraphs
//! with the role each plays, so both writers lay out the same manuscript.
//!
//! Lengths are in twips (1/1440 inch), Word's unit; the ODT writer turns
//! them into inches.

use std::borrow::Cow;

use super::{ManuscriptOptions, PageSize, approximate_words};
use crate::manuscript::{Block, Book, Inline};

/// One inch, in twips.
pub(super) const INCH: i32 = 1440;
/// The page margins: an inch all round.
pub(super) const MARGIN: i32 = INCH;
/// The first-line indent, and each block quote's indent on both sides.
pub(super) const INDENT: i32 = INCH / 2;
/// Where the running head sits: half an inch from the top of the page.
pub(super) const HEADER_DISTANCE: i32 = INCH / 2;
/// A single-spaced line of 12 pt type, roughly (Word's single spacing is
/// about 1.15 times the font size).
const SINGLE_LINE: i32 = 276;

/// The page's width and height in twips.
pub(super) fn page_twips(page: PageSize) -> (i32, i32) {
    match page {
        PageSize::Letter => (12240, 15840),
        PageSize::A4 => (11906, 16838),
    }
}

/// The width of the text between the margins, where the cover's word
/// count is right-aligned with a tab stop.
pub(super) fn text_width(page: PageSize) -> i32 {
    page_twips(page).0 - 2 * MARGIN
}

/// The space above a chapter title, so it starts about a third of the way
/// down the page.
pub(super) fn chapter_drop(page: PageSize) -> i32 {
    page_twips(page).1 / 3 - MARGIN
}

/// The space above the cover's title, so it sits about halfway down the
/// page below `lines_above` single-spaced lines (the contact block).
pub(super) fn cover_title_drop(page: PageSize, lines_above: usize) -> i32 {
    let above = i32::try_from(lines_above).unwrap_or(i32::MAX / SINGLE_LINE) * SINGLE_LINE;
    (page_twips(page).1 / 2 - MARGIN - above).max(INCH / 2)
}

/// Twips as inches for ODF, like `2.6667in`.
pub(super) fn inches(twips: i32) -> String {
    let s = format!("{:.4}", f64::from(twips) / f64::from(INCH));
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("{s}in")
}

/// The cover page's text.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Cover {
    /// The legal name, then the contact lines, top left; empty when the
    /// writer has none set.
    pub contact: Vec<String>,
    /// "about 84,000 words", top right on the first line.
    pub words: String,
    /// The title as typed, centered halfway down.
    pub title: String,
    /// "by <byline>", or empty when there's no byline.
    pub byline: String,
}

impl Cover {
    pub fn new(book: &Book, options: &ManuscriptOptions) -> Cover {
        let name = options.contact.legal_name.trim();
        let contact = std::iter::once(name)
            .filter(|n| !n.is_empty())
            .chain(options.contact.lines.iter().map(|l| l.trim()))
            .map(str::to_owned)
            .collect();
        let byline = book.byline.trim();
        Cover {
            contact,
            words: format!("about {} words", thousands(approximate_words(book.word_count()))),
            title: book.title.trim().to_owned(),
            byline: if byline.is_empty() { String::new() } else { format!("by {byline}") },
        }
    }

    /// The lines at the top left: the first carries the word count at the
    /// right, so there is always at least one.
    pub fn top_lines(&self) -> usize {
        self.contact.len().max(1)
    }
}

/// `84000` as `84,000`.
pub(super) fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The running head before the page number: "Surname / TITLE / ". Parts
/// that are empty are left out.
pub(super) fn running_head(book: &Book, options: &ManuscriptOptions) -> String {
    let title = running_title(&book.title);
    let mut head = String::new();
    for part in [options.surname(book), title.as_str()] {
        if !part.is_empty() {
            head.push_str(part);
            head.push_str(" / ");
        }
    }
    head
}

/// The title in the running head: uppercase, and when it's long (more
/// than 30 characters) shortened to a keyword title: the subtitle after a
/// colon dropped, then a leading article, then the words that fit.
pub(super) fn running_title(title: &str) -> String {
    const MAX: usize = 30;
    const SMALL: [&str; 14] = ["A", "AN", "THE", "AND", "OR", "BUT", "OF", "TO", "IN", "ON", "AT", "FOR", "WITH", "BY"];
    let upper = title.trim().to_uppercase();
    if upper.chars().count() <= MAX {
        return upper;
    }
    let main = upper.split(':').next().unwrap_or("").trim();
    if !main.is_empty() && main.chars().count() <= MAX {
        return main.to_owned();
    }
    let mut words: Vec<&str> = main.split_whitespace().collect();
    if words.len() > 1 && matches!(words[0], "A" | "AN" | "THE") {
        words.remove(0);
    }
    let mut kept: Vec<&str> = Vec::new();
    let mut len = 0;
    for word in words {
        let add = word.chars().count() + usize::from(!kept.is_empty());
        if !kept.is_empty() && len + add > MAX {
            break;
        }
        kept.push(word);
        len += add;
    }
    while kept.len() > 1 && kept.last().is_some_and(|w| SMALL.contains(w)) {
        kept.pop();
    }
    kept.join(" ")
}

/// What a paragraph of the manuscript is, which decides its style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    /// A chapter's title: a new page, a third of the way down, centered.
    ChapterTitle,
    /// Prose, with a first-line indent: every paragraph has one, the first
    /// after a chapter title or scene break too, like the PDF manuscript.
    Body,
    /// Centered text: a centered block, and "END".
    Centered,
    /// The centered `#` between scenes.
    SceneBreak,
    /// A heading inside a scene (levels 2 to 6): a centered paragraph,
    /// not a document heading; level 2 bold, deeper ones italic.
    Heading(u8),
    /// Syntax outside the dialect, as plain text with its line breaks,
    /// unindented.
    Raw,
}

/// A paragraph's content.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Content<'a> {
    Inlines(&'a [Inline]),
    /// Plain text; a newline is a line break.
    Text(&'a str),
}

/// One paragraph of the manuscript.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Para<'a> {
    pub role: Role,
    /// How many block quotes it's inside: each indents it half an inch
    /// more on both sides.
    pub depth: usize,
    pub content: Content<'a>,
}

/// The scene break of a standard manuscript.
pub(super) const SCENE_BREAK: &str = "#";
/// What closes the manuscript.
pub(super) const END: &str = "END";

/// The book after the cover, in order: each chapter's title, its scenes
/// with a scene break between them, and "END".
pub(super) fn body(book: &Book) -> Vec<Para<'_>> {
    let mut out = Vec::new();
    for chapter in &book.chapters {
        out.push(Para { role: Role::ChapterTitle, depth: 0, content: Content::Text(chapter.title.trim()) });
        for (i, scene) in chapter.scenes.iter().enumerate() {
            if i > 0 {
                out.push(scene_break(0));
            }
            flow(&mut out, &scene.blocks, 0, false);
        }
    }
    out.push(Para { role: Role::Centered, depth: 0, content: Content::Text(END) });
    out
}

/// A footnote's paragraphs.
pub(super) fn note(blocks: &[Block]) -> Vec<Para<'_>> {
    let mut out = Vec::new();
    flow(&mut out, blocks, 0, false);
    out
}

fn scene_break(depth: usize) -> Para<'static> {
    Para { role: Role::SceneBreak, depth, content: Content::Text(SCENE_BREAK) }
}

/// Flatten `blocks`, `depth` quotes deep, centered or not.
fn flow<'a>(out: &mut Vec<Para<'a>>, blocks: &'a [Block], depth: usize, centered: bool) {
    for block in blocks {
        match block {
            Block::Paragraph(content) => {
                let role = if centered { Role::Centered } else { Role::Body };
                out.push(Para { role, depth, content: Content::Inlines(content) });
            }
            Block::Heading { level, content } => {
                out.push(Para { role: Role::Heading(*level), depth, content: Content::Inlines(content) })
            }
            Block::Quote(blocks) => flow(out, blocks, depth + 1, centered),
            Block::SceneBreak => out.push(scene_break(depth)),
            Block::Centered(blocks) => flow(out, blocks, depth, true),
            Block::Raw(text) => {
                let role = if centered { Role::Centered } else { Role::Raw };
                out.push(Para { role, depth, content: Content::Text(text.trim_end_matches('\n')) });
            }
        }
    }
}

/// Text as XML 1.0 allows it: control characters other than tab and
/// newline dropped (an XML file holding one doesn't open), and a carriage
/// return made a newline.
pub(super) fn xml_text(text: &str) -> Cow<'_, str> {
    let allowed = |c: char| !matches!(c, '\u{0}'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}' | '\r');
    if text.chars().all(allowed) {
        return Cow::Borrowed(text);
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    Cow::Owned(text.chars().filter(|&c| allowed(c)).collect())
}

/// `text` escaped for XML content and attribute values.
pub(super) fn escape(text: &str) -> Cow<'_, str> {
    let text = xml_text(text);
    if !text.contains(['&', '<', '>', '"', '\'']) {
        return text;
    }
    let mut out = String::with_capacity(text.len() + 16);
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// A book with every block and inline kind, for the writers' tests.
#[cfg(test)]
pub(super) fn sample_book() -> Book {
    use crate::manuscript::{Chapter, Note, Scene};
    use crate::scene::SceneStatus;

    fn text(s: &str) -> Inline {
        Inline::Text(s.into())
    }
    fn para(content: Vec<Inline>) -> Block {
        Block::Paragraph(content)
    }
    fn scene(id: &str, blocks: Vec<Block>, words: usize) -> Scene {
        Scene { id: crate::Slug::new(id).unwrap(), title: id.into(), status: SceneStatus::Draft, blocks, words }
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
        chapters: vec![
            Chapter {
                id: crate::Slug::new("one").unwrap(),
                title: "Chapter One".into(),
                scenes: vec![scene("arrival", one, 84_000), scene("gull", two, 210)],
            },
            Chapter {
                id: crate::Slug::new("two").unwrap(),
                title: "Chapter <Two>".into(),
                scenes: vec![scene("later", three, 4)],
            },
        ],
        notes: vec![
            Note { chapter: 0, blocks: vec![para(vec![text("Low tide, "), Inline::Emphasis(vec![text("probably")])])] },
            Note { chapter: 0, blocks: vec![para(vec![text("A second note & more.")])] },
        ],
    }
}

/// Options with a full contact block.
#[cfg(test)]
pub(super) fn sample_options() -> ManuscriptOptions {
    use super::{Contact, ManuscriptFont};
    ManuscriptOptions {
        contact: Contact {
            legal_name: "Mara Kestrel Hale".into(),
            lines: vec!["12 Quay Street".into(), "Portwen, PW1 2AB".into(), "mara@example.com".into()],
        },
        page: PageSize::Letter,
        font: ManuscriptFont::Times,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_separates_groups_of_three() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(84_000), "84,000");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn cover_has_contact_words_title_and_byline() {
        let cover = Cover::new(&sample_book(), &sample_options());
        assert_eq!(cover.contact, ["Mara Kestrel Hale", "12 Quay Street", "Portwen, PW1 2AB", "mara@example.com"]);
        assert_eq!(cover.words, "about 84,000 words");
        assert_eq!(cover.title, "The Harbour & the Sea");
        assert_eq!(cover.byline, "by M. K. Hale");
        assert_eq!(cover.top_lines(), 4);
    }

    #[test]
    fn cover_without_contact_still_has_a_top_line() {
        let mut book = sample_book();
        book.byline = String::new();
        let cover = Cover::new(&book, &ManuscriptOptions::default());
        assert!(cover.contact.is_empty());
        assert_eq!(cover.top_lines(), 1);
        assert_eq!(cover.byline, "");
    }

    #[test]
    fn running_head_has_surname_and_upper_title() {
        let book = sample_book();
        assert_eq!(running_head(&book, &sample_options()), "Hale / THE HARBOUR & THE SEA / ");
        // No legal name: the byline's last word.
        assert_eq!(running_head(&book, &ManuscriptOptions::default()), "Hale / THE HARBOUR & THE SEA / ");
        let mut nameless = book.clone();
        nameless.byline = String::new();
        assert_eq!(running_head(&nameless, &ManuscriptOptions::default()), "THE HARBOUR & THE SEA / ");
    }

    #[test]
    fn long_titles_shorten_to_a_keyword_title() {
        assert_eq!(running_title("Harbour"), "HARBOUR");
        assert_eq!(running_title("The Harbour: A Novel of the Western Isles"), "THE HARBOUR");
        assert_eq!(running_title("The Long and Winding Road to Somewhere Far Away"), "LONG AND WINDING ROAD");
        assert_eq!(
            running_title("Supercalifragilisticexpialidocious Adventures"),
            "SUPERCALIFRAGILISTICEXPIALIDOCIOUS"
        );
        assert!(running_title("A very long title that goes on and on and on").chars().count() <= 30);
    }

    #[test]
    fn geometry_puts_chapters_a_third_down() {
        assert_eq!(chapter_drop(PageSize::Letter), 3840);
        assert_eq!(inches(chapter_drop(PageSize::Letter)), "2.6667in");
        assert_eq!(inches(INCH), "1in");
        assert_eq!(inches(INDENT), "0.5in");
        assert_eq!(text_width(PageSize::Letter), 9360);
        assert_eq!(cover_title_drop(PageSize::Letter, 4), 7920 - 1440 - 4 * 276);
        assert_eq!(cover_title_drop(PageSize::A4, 1000), INCH / 2);
    }

    #[test]
    fn body_flattens_chapters_scenes_and_blocks() {
        let book = sample_book();
        let body = body(&book);
        let roles: Vec<(Role, usize)> = body.iter().map(|p| (p.role, p.depth)).collect();
        assert_eq!(
            roles,
            [
                (Role::ChapterTitle, 0),
                (Role::Body, 1), // quote
                (Role::Body, 2), // nested quote
                (Role::Body, 0),
                (Role::Body, 0),
                (Role::SceneBreak, 0),
                (Role::Body, 0),
                (Role::Heading(2), 0),
                (Role::Body, 0),
                (Role::Body, 0),
                (Role::SceneBreak, 0), // between scenes
                (Role::Centered, 0),
                (Role::Raw, 0),
                (Role::Body, 0),
                (Role::ChapterTitle, 0),
                (Role::Body, 0),
                (Role::Centered, 0), // END
            ]
        );
        assert_eq!(body[0].content, Content::Text("Chapter One"));
        assert_eq!(body[5].content, Content::Text("#"));
        assert_eq!(body[12].content, Content::Text("- a list\n- of things"));
        assert_eq!(body.last().unwrap().content, Content::Text("END"));
    }

    #[test]
    fn note_paragraphs_are_a_flow_of_their_own() {
        let book = sample_book();
        let paras = note(&book.notes[0].blocks);
        assert_eq!(paras.len(), 1);
        assert_eq!(paras[0].role, Role::Body);
    }

    #[test]
    fn escape_handles_markup_and_control_characters() {
        assert_eq!(escape("plain"), "plain");
        assert_eq!(escape("a & b < c > d \"e\" 'f'"), "a &amp; b &lt; c &gt; d &quot;e&quot; &apos;f&apos;");
        assert_eq!(escape("bell\u{7}here"), "bellhere");
        assert_eq!(xml_text("a\r\nb\rc\td"), "a\nb\nc\td");
    }

    /// LibreOffice opens both manuscripts and converts them to PDF, which
    /// catches files that are well-formed but that an office suite rejects.
    /// Ignored by default because it needs `soffice` installed and takes
    /// seconds: `cargo nextest run -p longhand-core --run-ignored all
    /// libreoffice`. Set `LONGHAND_EXPORT_KEEP` to a folder to keep the
    /// files and PDFs for a look.
    #[test]
    #[ignore = "needs LibreOffice (soffice) installed"]
    fn libreoffice_converts_both_manuscripts_to_pdf() {
        use std::process::Command;

        if Command::new("soffice").arg("--version").output().is_err() {
            eprintln!("soffice isn't installed; skipping");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let out = std::env::var_os("LONGHAND_EXPORT_KEEP").map_or_else(|| dir.path().to_owned(), Into::into);
        let book = sample_book();
        let options = sample_options();
        let files = [
            ("manuscript.docx", super::super::docx(&book, &options).unwrap()),
            ("manuscript.odt", super::super::odt(&book, &options).unwrap()),
        ];
        for (name, bytes) in files {
            let path = out.join(name);
            std::fs::write(&path, bytes).unwrap();
            let status = Command::new("soffice")
                .arg(format!("-env:UserInstallation=file://{}", dir.path().join("profile").display()))
                .args(["--headless", "--convert-to", "pdf", "--outdir"])
                .arg(&out)
                .arg(&path)
                .status()
                .unwrap();
            assert!(status.success(), "{name}: {status}");
            let pdf = out.join(name).with_extension("pdf");
            let pdf = std::fs::read(&pdf).unwrap_or_else(|e| panic!("{}: {e}", pdf.display()));
            assert!(pdf.starts_with(b"%PDF"), "{name}");
        }
    }
}
