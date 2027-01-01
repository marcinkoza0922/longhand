//! What the DOCX and ODT writers share for Standard Manuscript Format
//! (`docs/design/import-export/export.md`): the cover's lines, the running
//! head, the page geometry, and the book flattened into a list of paragraphs
//! with the role each plays, so both writers lay out the same manuscript.
//!
//! Lengths are in twips (1/1440 inch), Word's unit; the ODT writer turns
//! them into inches.

use std::borrow::Cow;

use super::{ManuscriptOptions, PageSize, approximate_words};
use crate::manuscript::{Block, Book, Figure, Inline, Item, SpreadSide};

#[cfg(test)]
mod samples;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(super) use samples::{sample_book, sample_book_in_parts, sample_options};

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

/// The height of the text area between the top and bottom margins.
pub(super) fn text_height(page: PageSize) -> i32 {
    page_twips(page).1 - 2 * MARGIN
}

/// Scale `(src_w, src_h)` to fit within `(max_w, max_h)` twips while
/// preserving aspect ratio.
pub(super) fn fit_twips(src_w: u32, src_h: u32, max_w: i32, max_h: i32) -> (i32, i32) {
    let sw = f64::from(src_w.max(1));
    let sh = f64::from(src_h.max(1));
    let mw = f64::from(max_w.max(1));
    let mh = f64::from(max_h.max(1));
    let scale = (mw / sw).min(mh / sh);
    let w = crate::num::LossyFrom::lossy_from((sw * scale).round().max(1.0));
    let h = crate::num::LossyFrom::lossy_from((sh * scale).round().max(1.0));
    (w, h)
}

/// The space above a chapter title, so it starts about a third of the way
/// down the page.
pub(super) fn chapter_drop(page: PageSize) -> i32 {
    page_twips(page).1 / 3 - MARGIN
}

/// The space above a part's title, so it sits about halfway down the page.
pub(super) fn division_drop(page: PageSize) -> i32 {
    cover_title_drop(page, 0)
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
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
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
    if words.len() > 1 && matches!(words.first(), Some(&("A" | "AN" | "THE"))) {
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
    /// The title of a part or the like, with its heading level: a page of
    /// its own, centered, halfway down.
    Division(u8),
    /// A chapter's title: a new page, a third of the way down, centered.
    /// Its heading level is [`Book::chapter_level`].
    ChapterTitle,
    /// Prose, with a first-line indent: every paragraph has one, the first
    /// after a chapter title or scene break too, like the PDF manuscript.
    Body,
    /// Centered prose.
    Centered,
    /// The generated end mark.
    End,
    /// The centered `#` between scenes.
    SceneBreak,
    /// A heading inside a scene (levels 2 to 6): a centered paragraph,
    /// not a document heading; level 2 bold, deeper ones italic.
    Heading(u8),
    /// Syntax outside the dialect, as plain text with its line breaks,
    /// unindented.
    Raw,
    /// An embedded figure, plate or spread (when `include_images` is true).
    Figure,
}

/// A paragraph's content.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Content<'a> {
    Hidden(&'a str),
    Inlines(&'a [Inline]),
    /// Plain text; a newline is a line break.
    Text(&'a str),
    /// Generated placeholder text.
    OwnedText(String),
    /// An image or spread to embed directly.
    Figure(&'a Figure),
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

/// Placeholder text for an image or spread in Standard Manuscript Format.
pub(super) fn image_placeholder(label: &str, alt: &str, caption: Option<&str>) -> String {
    let desc = caption.filter(|c| !c.trim().is_empty()).unwrap_or(alt).trim();
    if desc.is_empty() { format!("[{label}]") } else { format!("[{label}: {desc}]") }
}

fn side_summary(side: &SpreadSide) -> String {
    match side {
        SpreadSide::Image(img) => {
            let desc = img.caption.as_deref().filter(|c| !c.trim().is_empty()).unwrap_or(&img.alt).trim();
            if desc.is_empty() { "image".to_owned() } else { desc.to_owned() }
        }
        SpreadSide::Text(_) => "text".to_owned(),
    }
}

/// The book after the cover, in order: each part's title, each chapter's, its
/// scenes with a scene break between them, and "END".
#[cfg(test)]
pub(super) fn body(book: &Book, draft: bool) -> Vec<Para<'_>> {
    body_with_images(book, draft, false)
}

/// Like [`body`], optionally emitting [`Role::Figure`] entries instead of
/// centered bracketed placeholders when `include_images` is true.
pub(super) fn body_with_images(book: &Book, draft: bool, include_images: bool) -> Vec<Para<'_>> {
    let mut out = Vec::new();
    for (_, item) in book.contents() {
        let chapter = match item {
            Item::Division(division) => {
                let content = Content::Text(division.title.trim());
                out.push(Para { role: Role::Division(division.level), depth: 0, content });
                continue;
            }
            Item::Chapter(chapter) => chapter,
        };
        let content = match &chapter.opening {
            Some(_) if draft && chapter.heading().is_empty() => Content::Hidden(chapter.navigation()),
            Some(opening) if draft => Content::Inlines(&opening.inlines),
            Some(_) | None => Content::Text(chapter.title.trim()),
        };
        out.push(Para { role: Role::ChapterTitle, depth: 0, content });
        for (i, scene) in chapter.written_scenes().enumerate() {
            if i > 0 {
                let text = if draft { scene.marker.as_deref().unwrap_or(&book.scene_break) } else { SCENE_BREAK };
                out.push(Para { role: Role::SceneBreak, depth: 0, content: Content::Text(text) });
            }
            let visible = if draft { crate::manuscript::visible_separator(&book.scene_break) } else { SCENE_BREAK };
            flow(&mut out, &scene.blocks, 0, false, include_images, visible);
        }
    }
    out.push(Para { role: Role::End, depth: 0, content: Content::Text(END) });
    out
}

/// A footnote's paragraphs.
pub(super) fn note(blocks: &[Block]) -> Vec<Para<'_>> {
    let mut out = Vec::new();
    flow(&mut out, blocks, 0, false, false, SCENE_BREAK);
    out
}

fn scene_break(depth: usize) -> Para<'static> {
    Para { role: Role::SceneBreak, depth, content: Content::Text(SCENE_BREAK) }
}

/// Flatten `blocks`, `depth` quotes deep, centered or not.
fn flow<'a>(out: &mut Vec<Para<'a>>, blocks: &'a [Block], depth: usize, centered: bool, include_images: bool, visible: &'a str) {
    for block in blocks {
        match block {
            Block::Paragraph(content) => {
                let role = if centered { Role::Centered } else { Role::Body };
                out.push(Para { role, depth, content: Content::Inlines(content) });
            }
            Block::Heading { level, content } => {
                out.push(Para { role: Role::Heading(*level), depth, content: Content::Inlines(content) })
            }
            Block::Quote(blocks) => flow(out, blocks, depth + 1, centered, include_images, visible),
            Block::SceneBreak => out.push(scene_break(depth)),
            Block::VisibleBreak => out.push(Para { role: Role::SceneBreak, depth, content: Content::Text(visible) }),
            Block::Centered(blocks) => flow(out, blocks, depth, true, include_images, visible),
            Block::Image(fig) => {
                if include_images {
                    out.push(Para { role: Role::Figure, depth, content: Content::Figure(fig) });
                } else {
                    match fig {
                        Figure::Block { alt, caption, .. } => {
                            let text = image_placeholder("Illustration", alt, caption.as_deref());
                            out.push(Para { role: Role::Centered, depth, content: Content::OwnedText(text) });
                        }
                        Figure::Plate { image, .. } => {
                            let text = image_placeholder("Plate", &image.alt, image.caption.as_deref());
                            out.push(Para { role: Role::Centered, depth, content: Content::OwnedText(text) });
                        }
                        Figure::PanoramicSpread { image, .. } => {
                            let text = image_placeholder("Two-page spread", &image.alt, image.caption.as_deref());
                            out.push(Para { role: Role::Centered, depth, content: Content::OwnedText(text) });
                        }
                        Figure::PairedSpread { verso, recto, .. } => {
                            let text =
                                format!("[Two-page spread: {} / {}]", side_summary(verso), side_summary(recto));
                            out.push(Para { role: Role::Centered, depth, content: Content::OwnedText(text) });
                            for side in [verso, recto] {
                                if let SpreadSide::Text(inner) = side {
                                    flow(out, inner, depth, centered, false, visible);
                                }
                            }
                        }
                    }
                }
            }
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
