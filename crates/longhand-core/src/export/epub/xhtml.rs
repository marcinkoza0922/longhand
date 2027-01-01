//! The EPUB's XHTML: the page frame, the title and cover pages, and a
//! chapter's prose with its endnotes. Everything from the book is escaped,
//! so every page is well-formed XML whatever the prose holds.

use std::collections::{BTreeMap, HashMap};
// `write!` to a `String` can't fail: its `fmt::Result` is dropped with `.ok()`.
use std::fmt::Write as _;

use crate::manuscript::{Block, Book, Division, Figure, ImageAlign, Inline, SpreadSide};

/// Escape text for XML content and attribute values, dropping the
/// characters XML can't hold at all (most C0 controls, U+FFFE, U+FFFF).
pub(super) fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if u32::from(c) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

/// A complete XHTML page: `title` is the document title, `body_type` the
/// body's `epub:type` (if any), `body` the markup inside `<body>`.
pub(super) fn page(lang: &str, title: &str, body_type: Option<&str>, body: &str) -> String {
    let lang = esc(lang);
    let body_type = body_type.map(|t| format!(" epub:type=\"{t}\"")).unwrap_or_default();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE html>\n\
         <html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" \
         xml:lang=\"{lang}\" lang=\"{lang}\">\n\
         <head>\n\
         <meta charset=\"utf-8\"/>\n\
         <title>{}</title>\n\
         <link rel=\"stylesheet\" type=\"text/css\" href=\"{}\"/>\n\
         </head>\n\
         <body{body_type}>\n{body}</body>\n\
         </html>\n",
        esc(title),
        super::STYLESHEET,
    )
}

/// The cover page: the image, as large as the screen allows.
pub(super) fn cover_page(book: &Book, image_href: &str) -> String {
    let body = format!(
        "<section epub:type=\"cover\" class=\"cover\">\n<img src=\"{}\" alt=\"{}\"/>\n</section>\n",
        esc(image_href),
        esc(&super::title_of(book)),
    );
    page(&super::language_of(book), &super::title_of(book), None, &body)
}

/// The title page: the title and the byline, centered.
pub(super) fn title_page(book: &Book) -> String {
    let title = super::title_of(book);
    let mut body = String::from("<section epub:type=\"titlepage\" class=\"titlepage\">\n");
    writeln!(body, "<h1 class=\"title\">{}</h1>", esc(&title)).ok();
    if !book.byline.trim().is_empty() {
        writeln!(body, "<p class=\"byline\">{}</p>", esc(book.byline.trim())).ok();
    }
    body.push_str("</section>\n");
    page(&super::language_of(book), &title, Some("frontmatter"), &body)
}

/// The page of a part or the like: its title, centered.
pub(super) fn division_page(book: &Book, division: &Division) -> String {
    let title = division.title.trim();
    let mut body = String::from("<section epub:type=\"part\" class=\"part\">\n");
    if !title.is_empty() {
        writeln!(body, "<h1>{}</h1>", esc(title)).ok();
    }
    body.push_str("</section>\n");
    let title = if title.is_empty() { super::title_of(book) } else { title.to_owned() };
    page(&super::language_of(book), &title, Some("bodymatter"), &body)
}

/// Where each footnote lives and how references to it link there.
pub(super) struct NoteMap {
    /// The chapter (an index into [`Book::chapters`]) each note is placed
    /// in, by note number minus one. `None` when the book has no chapter.
    pub(super) chapter_of: Vec<Option<usize>>,
}

impl NoteMap {
    /// Notes go at the end of the chapter [`Note::chapter`](crate::manuscript::Note::chapter)
    /// names; one that names a chapter the book doesn't have goes in the
    /// last chapter, so no note is ever lost.
    pub(super) fn new(book: &Book) -> Self {
        let last = book.chapters.len().checked_sub(1);
        let chapter_of = book.notes.iter().map(|note| last.map(|last| note.chapter.min(last))).collect();
        Self { chapter_of }
    }

    fn chapter(&self, number: usize) -> Option<usize> {
        number.checked_sub(1).and_then(|i| self.chapter_of.get(i).copied().flatten())
    }
}

/// One chapter's page: its title, its scenes separated by scene breaks,
/// then its endnotes.
pub(super) fn chapter_page(
    book: &Book,
    index: usize,
    notes: &NoteMap,
    assets: &BTreeMap<String, String>,
) -> String {
    let chapter = book.chapters.get(index);
    let heading = chapter.map_or("", |c| c.heading());
    let title = super::chapter_title(book, index);
    let mut writer = ChapterWriter { book, index, notes, assets, out: String::new(), refs: HashMap::new() };

    let class = match chapter.map(|c| book.navigation.heading(&c.id)) {
        Some(crate::structure::Opening::Continue) => "chapter continuous",
        Some(crate::structure::Opening::NewPage | crate::structure::Opening::Recto
            | crate::structure::Opening::RevealAfterPageTurn) => "chapter page-start",
        Some(crate::structure::Opening::Edition) | None => "chapter",
    };
    writeln!(writer.out, "<section epub:type=\"chapter\" class=\"{class}\">").ok();
    if !heading.is_empty() {
        let style = chapter.and_then(|c| c.opening.as_ref()?.style())
            .map(|p| format!(" style=\"{}\"", esc(&p.css()))).unwrap_or_default();
        let lines = esc(heading).replace('\n', "<br/>");
        writeln!(writer.out, "<h1{style}>{lines}</h1>").ok();
    }
    let mut first = true;
    for scene in chapter.into_iter().flat_map(|c| c.written_scenes()) {
        if !first {
            writer.scene_break(scene.marker.as_deref());
        }
        first = false;
        for (offset, block) in scene.blocks.iter().enumerate() {
            if matches!(book.navigation.block(&scene.id, offset),
                crate::structure::Opening::NewPage | crate::structure::Opening::Recto
                    | crate::structure::Opening::RevealAfterPageTurn) {
                writer.out.push_str("<div class=\"page-start\"></div>\n");
            }
            writer.block(block, false);
        }
    }
    writer.out.push_str("</section>\n");
    writer.endnotes();
    page(&super::language_of(book), &title, Some("bodymatter"), &writer.out)
}

struct ChapterWriter<'a> {
    book: &'a Book,
    index: usize,
    notes: &'a NoteMap,
    assets: &'a BTreeMap<String, String>,
    out: String,
    /// How many references to each note this page has made so far: the
    /// first is `fnrefN`, later ones `fnrefN-2`…, so ids stay unique.
    refs: HashMap<usize, usize>,
}

impl ChapterWriter<'_> {
    fn scene_break(&mut self, marker: Option<&str>) {
        let text = match marker {
            Some("") => "\u{a0}".to_owned(),
            Some(text) => text.to_owned(),
            None => scene_break_text(self.book),
        };
        writeln!(self.out, "<p class=\"break\" role=\"separator\">{}</p>", esc(&text)).ok();
    }

    /// `in_note` is set inside a note's text, where a note reference is
    /// shown but not linked (notes don't have notes).
    fn block(&mut self, block: &Block, in_note: bool) {
        match block {
            Block::Paragraph(content) => {
                if let Some(p) = crate::draft::output::paragraph(content) {
                    write!(self.out, "<p style=\"{}\">", esc(&p.css())).ok();
                } else { self.out.push_str("<p>"); }
                self.inlines(content, in_note);
                self.out.push_str("</p>\n");
            }
            Block::Heading { level, content } => {
                let level = (*level).clamp(2, 6);
                write!(self.out, "<h{level}>").ok();
                self.inlines(content, in_note);
                writeln!(self.out, "</h{level}>").ok();
            }
            Block::Quote(blocks) => {
                self.out.push_str("<blockquote>\n");
                for block in blocks {
                    self.block(block, in_note);
                }
                self.out.push_str("</blockquote>\n");
            }
            Block::SceneBreak => self.scene_break(None),
            Block::VisibleBreak => self.scene_break(Some(crate::manuscript::visible_separator(&self.book.scene_break))),
            Block::Centered(blocks) => {
                self.out.push_str("<div class=\"centered\">\n");
                for block in blocks {
                    self.block(block, in_note);
                }
                self.out.push_str("</div>\n");
            }
            Block::Image(fig) => self.figure(fig, in_note),
            Block::Raw(text) => {
                self.out.push_str("<p class=\"raw\">");
                raw_lines(&mut self.out, text);
                self.out.push_str("</p>\n");
            }
        }
    }

    fn inlines(&mut self, content: &[Inline], in_note: bool) {
        for inline in content {
            match inline {
                Inline::Text(text) => self.out.push_str(&esc(text)),
                Inline::Emphasis(c) => self.wrap("<em>", c, "</em>", in_note),
                Inline::Strong(c) => self.wrap("<strong>", c, "</strong>", in_note),
                Inline::Styled(false, p, c) => self.wrap(&format!("<span style=\"{}\">", esc(&p.css())), c, "</span>", in_note),
                Inline::Styled(true, ..) => {}
                Inline::SmallCaps(c) => self.wrap("<span class=\"smallcaps\">", c, "</span>", in_note),
                Inline::Note(n) => self.note_ref(*n, in_note),
                Inline::LineBreak => self.out.push_str("<br/>"),
                Inline::Image(img) => {
                    if let Some(href) = self.assets.get(&img.path) {
                        let h = f64::from(img.height_em.clamp(0.5, 4.0));
                        write!(
                            self.out,
                            "<img src=\"{}\" alt=\"{}\" class=\"inline-img\" style=\"height: {h:.2}em\"/>",
                            esc(href),
                            esc(&img.alt),
                        )
                        .ok();
                    } else {
                        let label = if img.alt.trim().is_empty() { "image" } else { img.alt.trim() };
                        write!(self.out, "[Missing image: {}]", esc(label)).ok();
                    }
                }
                Inline::Raw(text) => self.out.push_str(&esc(text)),
            }
        }
    }

    fn wrap(&mut self, open: &str, content: &[Inline], close: &str, in_note: bool) {
        self.out.push_str(open);
        self.inlines(content, in_note);
        self.out.push_str(close);
    }

    fn figure(&mut self, fig: &Figure, in_note: bool) {
        match fig {
            Figure::Block { path, alt, caption, width_pct, align } => {
                let Some(href) = self.assets.get(path) else {
                    let label = if alt.trim().is_empty() { path.as_str() } else { alt.trim() };
                    writeln!(self.out, "<p class=\"raw\">[Missing image: {}]</p>", esc(label)).ok();
                    return;
                };
                let margin = match align {
                    ImageAlign::Left => "margin-left: 0; margin-right: auto;",
                    ImageAlign::Center => "margin-left: auto; margin-right: auto;",
                    ImageAlign::Right => "margin-left: auto; margin-right: 0;",
                };
                writeln!(
                    self.out,
                    "<figure class=\"figure\" style=\"width: {}%; {margin}\"><img src=\"{}\" alt=\"{}\"/>",
                    (*width_pct).clamp(10, 100),
                    esc(href),
                    esc(alt),
                )
                .ok();
                if let Some(cap) = caption.as_deref().filter(|c| !c.trim().is_empty()) {
                    writeln!(self.out, "<figcaption>{}</figcaption>", esc(cap)).ok();
                }
                self.out.push_str("</figure>\n");
            }
            Figure::Plate { image, .. } | Figure::PanoramicSpread { image, .. } => {
                let Some(href) = self.assets.get(&image.path) else {
                    let label = if image.alt.trim().is_empty() { image.path.as_str() } else { image.alt.trim() };
                    writeln!(self.out, "<p class=\"raw\">[Missing image: {}]</p>", esc(label)).ok();
                    return;
                };
                writeln!(
                    self.out,
                    "<figure class=\"spread-page\"><img src=\"{}\" alt=\"{}\"/>",
                    esc(href),
                    esc(&image.alt),
                )
                .ok();
                if let Some(cap) = image.caption.as_deref().filter(|c| !c.trim().is_empty()) {
                    writeln!(self.out, "<figcaption>{}</figcaption>", esc(cap)).ok();
                }
                self.out.push_str("</figure>\n");
            }
            Figure::PairedSpread { verso, recto, .. } => {
                for side in [verso, recto] {
                    self.out.push_str("<section class=\"spread-side\">\n");
                    match side {
                        SpreadSide::Image(image) => {
                            if let Some(href) = self.assets.get(&image.path) {
                                writeln!(
                                    self.out,
                                    "<figure class=\"figure\"><img src=\"{}\" alt=\"{}\"/>",
                                    esc(href),
                                    esc(&image.alt),
                                )
                                .ok();
                                if let Some(cap) = image.caption.as_deref().filter(|c| !c.trim().is_empty()) {
                                    writeln!(self.out, "<figcaption>{}</figcaption>", esc(cap)).ok();
                                }
                                self.out.push_str("</figure>\n");
                            } else {
                                let label =
                                    if image.alt.trim().is_empty() { image.path.as_str() } else { image.alt.trim() };
                                writeln!(self.out, "<p class=\"raw\">[Missing image: {}]</p>", esc(label)).ok();
                            }
                        }
                        SpreadSide::Text(blocks) => {
                            for block in blocks {
                                self.block(block, in_note);
                            }
                        }
                    }
                    self.out.push_str("</section>\n");
                }
            }
        }
    }

    /// A superscript number linking to the note, wherever it was placed. A
    /// number the book has no note for is shown, unlinked.
    fn note_ref(&mut self, n: usize, in_note: bool) {
        let Some(chapter) = self.notes.chapter(n).filter(|_| !in_note) else {
            write!(self.out, "<sup>{n}</sup>").ok();
            return;
        };
        let count = self.refs.entry(n).or_default();
        *count += 1;
        let id = if *count == 1 { format!("fnref{n}") } else { format!("fnref{n}-{count}") };
        let file = if chapter == self.index { String::new() } else { super::chapter_file(chapter) };
        write!(
            self.out,
            "<sup><a epub:type=\"noteref\" role=\"doc-noteref\" class=\"noteref\" href=\"{file}#fn{n}\" id=\"{id}\">{n}</a></sup>"
        ).ok();
    }

    /// The notes placed in this chapter, each led by its number, which
    /// links back to the (first) reference.
    fn endnotes(&mut self) {
        let numbers: Vec<usize> =
            (1..=self.book.notes.len()).filter(|&n| self.notes.chapter(n) == Some(self.index)).collect();
        if numbers.is_empty() {
            return;
        }
        self.out.push_str("<section epub:type=\"endnotes\" role=\"doc-endnotes\" class=\"notes\">\n");
        for n in numbers {
            let Some(note) = n.checked_sub(1).and_then(|i| self.book.notes.get(i)) else { continue };
            let referenced = self.refs.contains_key(&n);
            writeln!(self.out, "<aside epub:type=\"footnote\" id=\"fn{n}\" class=\"note\">").ok();
            let number = if referenced {
                format!("<a role=\"doc-backlink\" class=\"backlink\" href=\"#fnref{n}\">{n}.</a> ")
            } else {
                // Referenced from another chapter (a hand-built book), or
                // not at all: nothing on this page to link back to.
                backlink_elsewhere(self.book, n).unwrap_or_else(|| format!("{n}. "))
            };
            let blocks = &note.blocks;
            match blocks.split_first() {
                Some((Block::Paragraph(content), rest)) => {
                    self.out.push_str("<p>");
                    self.out.push_str(&number);
                    self.inlines(content, true);
                    self.out.push_str("</p>\n");
                    for block in rest {
                        self.block(block, true);
                    }
                }
                _ => {
                    writeln!(self.out, "<p>{}</p>", number.trim_end()).ok();
                    for block in blocks {
                        self.block(block, true);
                    }
                }
            }
            self.out.push_str("</aside>\n");
        }
        self.out.push_str("</section>\n");
    }
}

/// The back link for a note whose reference is in another chapter's page.
fn backlink_elsewhere(book: &Book, n: usize) -> Option<String> {
    let chapter = book.chapters.iter().position(|c| c.scenes.iter().any(|s| blocks_refer_to(&s.blocks, n)))?;
    Some(format!(
        "<a role=\"doc-backlink\" class=\"backlink\" href=\"{}#fnref{n}\">{n}.</a> ",
        super::chapter_file(chapter)
    ))
}

fn blocks_refer_to(blocks: &[Block], n: usize) -> bool {
    fn inlines(content: &[Inline], n: usize) -> bool {
        content.iter().any(|i| match i {
            Inline::Note(m) => *m == n,
            Inline::Emphasis(c) | Inline::Strong(c) | Inline::Styled(_, _, c) | Inline::SmallCaps(c) => inlines(c, n),
            Inline::Text(_) | Inline::Image(_) | Inline::LineBreak | Inline::Raw(_) => false,
        })
    }
    blocks.iter().any(|b| match b {
        Block::Paragraph(c) | Block::Heading { content: c, .. } => inlines(c, n),
        Block::Quote(b) | Block::Centered(b) => blocks_refer_to(b, n),
        Block::Image(Figure::PairedSpread { verso, recto, .. }) => {
            [verso, recto].into_iter().any(|side| match side {
                SpreadSide::Text(b) => blocks_refer_to(b, n),
                SpreadSide::Image(_) => false,
            })
        }
        Block::Image(
            Figure::Block { .. }
            | Figure::Plate { .. }
            | Figure::PanoramicSpread { .. },
        )
        | Block::VisibleBreak | Block::SceneBreak
        | Block::Raw(_) => false,
    })
}

/// Raw text, escaped, its lines kept apart with `<br/>`.
fn raw_lines(out: &mut String, text: &str) {
    for (i, line) in text.trim_matches('\n').lines().enumerate() {
        if i > 0 {
            out.push_str("<br/>");
        }
        out.push_str(&esc(line));
    }
}

/// The scene-break symbol, `* * *` when the book leaves it empty.
fn scene_break_text(book: &Book) -> String {
    let text = book.scene_break.trim();
    if text.is_empty() { "* * *".into() } else { text.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_markup_and_drops_what_xml_cannot_hold() {
        assert_eq!(esc("a < b & \"c\" > 'd'"), "a &lt; b &amp; &quot;c&quot; &gt; &#39;d&#39;");
        assert_eq!(esc("bell\u{7}\u{0}tab\there\u{FFFF}"), "belltab\there");
        assert_eq!(esc("café — “quoted”"), "café — “quoted”");
    }

    #[test]
    fn raw_text_keeps_its_lines() {
        let mut out = String::new();
        raw_lines(&mut out, "\n- one\n- <two>\n");
        assert_eq!(out, "- one<br/>- &lt;two&gt;");
    }
}
