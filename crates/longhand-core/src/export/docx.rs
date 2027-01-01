//! DOCX export in Standard Manuscript Format
//! (`docs/design/import-export/export.md`), with `docx-rs`.
//!
//! The document has two sections: the cover, with no header, and the
//! manuscript, whose header is the running head with a PAGE field and
//! whose pages are numbered from 1. Every paragraph has a named style
//! (Body, Quote, Scene Break, Scene Heading, a heading for chapter
//! titles…), so an editor can change the look in one place; chapter
//! titles are Word's "heading 1", so the navigation pane lists them.
//!
//! docx-rs is vendored (`vendor/docx-rs/LONGHAND.md`) for three things a
//! manuscript needs that it couldn't write: small caps, the footnote number
//! inside a footnote, and the title, author and language in the core
//! properties and the default run properties.

use std::io::Cursor;

use docx_rs::{
    AlignmentType, BreakType, Docx, Footnote, Header, LineSpacing, LineSpacingType, PageMargin, PageNum, PageNumType,
    Paragraph, Run, RunFonts, Section, SpecialIndentType, Style, StyleType, Tab, TabValueType, VertAlignType,
};

use super::smf::{self, Content, Cover, INDENT, MARGIN, Para, Role};
use super::ManuscriptOptions;
use crate::manuscript::{Block, Book, Inline};
use crate::num::LossyFrom;
use crate::{Error, Result};

mod images;
#[cfg(test)]
mod tests;

/// Paragraph and character style ids.
mod style {
    pub const BODY: &str = "Body";
    /// Word's own "heading 1" and so on, so Word's navigation pane, Pandoc
    /// and other readers take the titles of parts and chapters for headings.
    pub fn heading(level: u8) -> String {
        format!("Heading{level}")
    }
    pub const CENTERED: &str = "Centered";
    pub const SCENE_BREAK: &str = "SceneBreak";
    /// A level 2 heading inside a scene: centered, bold.
    pub const SCENE_HEADING: &str = "SceneHeading";
    /// Level 3 and deeper: centered, italic.
    pub const SCENE_SUBHEADING: &str = "SceneSubheading";
    pub const QUOTE: &str = "Quote";
    pub const RAW: &str = "RawText";
    pub use crate::export::manuscript_style::{COVER, COVER_TITLE, END};
    pub const HEADER: &str = "Header";
    pub const FOOTNOTE_TEXT: &str = "FootnoteText";
    pub const FOOTNOTE_REFERENCE: &str = "FootnoteReference";
    pub const SMALL_CAPS: &str = "SmallCaps";
}

/// Double spacing, in 240ths of a line.
const DOUBLE: i32 = 480;
const SINGLE: i32 = 240;

pub(super) fn write(book: &Book, options: &ManuscriptOptions) -> Result<Vec<u8>> {
    let (width, height) = smf::page_twips(options.page);
    let margin = PageMargin {
        top: MARGIN,
        left: MARGIN,
        bottom: MARGIN,
        right: MARGIN,
        header: smf::HEADER_DISTANCE,
        footer: smf::HEADER_DISTANCE,
        gutter: 0,
    };
    let font = options.font.family(super::Format::Docx);
    let head = Paragraph::new()
        .style(style::HEADER)
        .add_run(Run::new().add_text(smf::xml_text(&smf::running_head(book, options))))
        .add_page_num(PageNum::new());

    // The byline is the author, in the core properties as on the cover.
    let author = if book.byline.trim().is_empty() { &book.author } else { &book.byline };
    let author = smf::xml_text(author.trim());
    // Dated now, like an EPUB's dcterms:modified; docx-rs writes 1970 otherwise.
    let now = jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ").to_string();

    // The manuscript's section is the document's last, so its settings are
    // the document's; the cover is a section of its own before it.
    let mut docx = Docx::new()
        .title(smf::xml_text(book.title.trim()))
        .creator(author.clone())
        .last_modified_by(author)
        .language(smf::xml_text(&book.language))
        .created_at(&now)
        .updated_at(&now)
        .page_size(u32::lossy_from(width), u32::lossy_from(height))
        .page_margin(margin.clone())
        .default_fonts(RunFonts::new().ascii(font).hi_ansi(font).cs(font).east_asia(font))
        .default_size(24)
        .default_line_spacing(LineSpacing::new().line(DOUBLE).line_rule(LineSpacingType::Auto).before(0).after(0))
        // For Word's spelling and hyphenation.
        .default_lang(smf::xml_text(&book.language))
        .header(Header::new().add_paragraph(head))
        .page_num_type(PageNumType::new().start(1))
        .default_tab_stop(usize::lossy_from(INDENT));
    for style in styles(book, options) {
        docx = docx.add_style(style);
    }
    docx = docx.add_section(cover(book, options, margin));

    let mut writer = Writer { book, footnotes: 0, draft: options.draft, include_images: options.include_images };
    for (i, para) in smf::body_with_images(book, options.draft, options.include_images).iter().enumerate() {
        if let Content::Figure(fig) = para.content {
            docx = images::push_figure(docx, book, options.page, fig, |mut d, blocks| {
                let mut inner = Vec::new();
                for block in blocks {
                    match block {
                        Block::Paragraph(content) => {
                            inner.push(Para { role: Role::Body, depth: 0, content: Content::Inlines(content) });
                        }
                        Block::Centered(b) => {
                            for sub in b {
                                if let Block::Paragraph(c) = sub {
                                    inner.push(Para { role: Role::Centered, depth: 0, content: Content::Inlines(c) });
                                }
                            }
                        }
                        Block::Heading { .. }
                        | Block::Quote(_)
                        | Block::VisibleBreak | Block::SceneBreak
                        | Block::Image(_)
                        | Block::Raw(_) => {}
                    }
                }
                for p in &inner {
                    d = d.add_paragraph(writer.paragraph(p, false, None));
                }
                d
            });
            continue;
        }
        let mut p = writer.paragraph(para, false, None);
        // The first title follows the cover's section break, which already
        // starts a new page.
        if matches!(para.role, Role::ChapterTitle | Role::Division(_)) && i > 0 {
            p = p.page_break_before(true);
        }
        docx = docx.add_paragraph(p);
    }

    let mut out = Cursor::new(Vec::new());
    docx.build().pack(&mut out).map_err(|e| Error::Serialize { what: "DOCX", message: e.to_string() })?;
    Ok(out.into_inner())
}

/// The cover's section: the contact block top left with the word count at
/// the right of its first line, single-spaced; the title and byline
/// centered about halfway down. It has no header.
fn cover(book: &Book, options: &ManuscriptOptions, margin: PageMargin) -> Section {
    let cover = Cover::new(book, options);
    let (width, height) = smf::page_twips(options.page);
    let right = Tab::new().val(TabValueType::Right).pos(usize::lossy_from(smf::text_width(options.page)));
    let first = cover.contact.first().map(String::as_str).unwrap_or("");
    let mut section = Section::new()
        .page_size(docx_rs::PageSize::new().size(u32::lossy_from(width), u32::lossy_from(height)))
        .page_margin(margin)
        .add_paragraph(
            Paragraph::new()
                .style(style::COVER)
                .add_tab(right)
                .add_run(Run::new().add_text(smf::xml_text(first)).add_tab().add_text(cover.words.clone())),
        );
    for line in cover.contact.iter().skip(1) {
        section = section
            .add_paragraph(Paragraph::new().style(style::COVER).add_run(Run::new().add_text(smf::xml_text(line))));
    }
    let drop = smf::cover_title_drop(options.page, cover.top_lines());
    section = section.add_paragraph(
        Paragraph::new()
            .style(style::COVER_TITLE)
            .line_spacing(LineSpacing::new().before(u32::lossy_from(drop)))
            .add_run(Run::new().add_text(smf::xml_text(&cover.title))),
    );
    if !cover.byline.is_empty() {
        section = section.add_paragraph(
            Paragraph::new().style(style::COVER_TITLE).add_run(Run::new().add_text(smf::xml_text(&cover.byline))),
        );
    }
    section
}

/// The document's styles. Everything is 12 pt and double-spaced (the
/// defaults) unless a style says otherwise.
fn styles(book: &Book, options: &ManuscriptOptions) -> Vec<Style> {
    fn paragraph(id: &str, name: &str) -> Style {
        Style::new(id, StyleType::Paragraph).name(name).q_format(true)
    }
    fn centered(id: &str, name: &str) -> Style {
        paragraph(id, name).align(AlignmentType::Center).indent(
            Some(0),
            Some(SpecialIndentType::FirstLine(0)),
            Some(0),
            None,
        )
    }
    let first_line = |n| Some(SpecialIndentType::FirstLine(n));
    let single = LineSpacing::new().line(SINGLE).line_rule(LineSpacingType::Auto);

    let title = |level: u8, drop: i32| {
        let mut title = centered(&style::heading(level), &format!("heading {level}"))
            .next(style::BODY)
            .line_spacing(LineSpacing::new().before(u32::lossy_from(drop)))
            .outline_lvl(usize::from(level.saturating_sub(1)));
        title.paragraph_property = title.paragraph_property.keep_next(true);
        title
    };
    let chapter_level = book.chapter_level();
    let chapter = title(chapter_level, smf::chapter_drop(options.page));
    let divisions = (1..chapter_level).map(|level| title(level, smf::division_drop(options.page)));

    let mut styles = vec![
        paragraph(style::BODY, "Body").indent(Some(0), first_line(INDENT), Some(0), None),
        chapter,
        centered(style::CENTERED, "Centered"),
        centered(style::END, "Longhand End"),
        centered(style::SCENE_BREAK, "Scene Break").next(style::BODY),
        paragraph(style::QUOTE, "Quote").indent(Some(INDENT), first_line(INDENT), Some(INDENT), None),
        paragraph(style::RAW, "Raw Text").indent(Some(0), first_line(0), Some(0), None),
        paragraph(style::COVER, "Cover").line_spacing(single.clone()).indent(Some(0), first_line(0), Some(0), None),
        centered(style::COVER_TITLE, "Cover Title"),
        paragraph(style::HEADER, "header").align(AlignmentType::Right).line_spacing(single.clone()).indent(
            Some(0),
            first_line(0),
            Some(0),
            None,
        ),
        paragraph(style::FOOTNOTE_TEXT, "footnote text").line_spacing(single).indent(
            Some(0),
            first_line(0),
            Some(0),
            None,
        ),
    ];
    styles.extend(divisions);
    // Headings inside a scene are centered paragraphs, not document
    // headings, as in the PDF manuscript.
    for heading in [
        centered(style::SCENE_HEADING, "Scene Heading").bold(),
        centered(style::SCENE_SUBHEADING, "Scene Subheading").italic(),
    ] {
        let mut heading = heading.next(style::BODY);
        heading.paragraph_property = heading.paragraph_property.keep_next(true);
        styles.push(heading);
    }
    let mut reference = Style::new(style::FOOTNOTE_REFERENCE, StyleType::Character).name("footnote reference");
    reference.run_property = reference.run_property.vert_align(VertAlignType::SuperScript);
    styles.push(reference);
    styles.push(Style::new(style::SMALL_CAPS, StyleType::Character).name("Small Caps").q_format(true).small_caps());
    styles
}

/// Run formatting from the inlines around a run.
#[derive(Debug, Clone, Copy, Default)]
struct Format<'a> {
    draft: Option<&'a crate::draft::Properties>,
    italic: bool,
    bold: bool,
    small_caps: bool,
}

impl Format<'_> {
    fn run(self) -> Run {
        let mut run = Run::new();
        if let Some(p) = self.draft {
            if let Some(font) = p.get("font") {
                run = run.fonts(RunFonts::new().ascii(font).hi_ansi(font).cs(font).east_asia(font));
            }
            if let Some(size) = p.number("size") {
                run = run.size(usize::lossy_from((size * 2.).round()));
            }
            if let Some(color) = p.ink("color") {
                run = run.color(color.trim_start_matches('#'));
            }
            if let Some(fill) = p.ink("highlight") {
                run = run.shading(docx_rs::Shading::new().fill(fill.trim_start_matches('#')));
            }
            if p.on("underline") {
                run = run.underline("single");
            }
            if p.on("strike") {
                run = run.strike();
            }
        }
        if self.small_caps {
            run = run.style(style::SMALL_CAPS);
        }
        if self.italic {
            run = run.italic();
        }
        if self.bold {
            run = run.bold();
        }
        run
    }
}

fn paragraph_format(mut p: Paragraph, props: &crate::draft::Properties) -> Paragraph {
    if props.get("keep").is_some() {
        p = p.keep_lines(true).keep_next(props.get("keep") == Some("next"));
    }
    if props.on("reveal") {
        p = p.page_break_before(true);
    }
    if let Some(align) = props.get("align") {
        p = p.align(match align {
            "right" => AlignmentType::Right,
            "center" => AlignmentType::Center,
            "justify" => AlignmentType::Both,
            _ => AlignmentType::Left,
        });
    }
    let twips = |key| props.number(key).map(|n| i32::lossy_from((20. * n).round()));
    let first =
        twips("first").map(|n| if n < 0 { SpecialIndentType::Hanging(-n) } else { SpecialIndentType::FirstLine(n) });
    p = p.indent(twips("left"), first, twips("right"), None);
    let mut spacing = LineSpacing::new();
    if let Some(n) = props.number("line") {
        spacing = spacing.line(i32::lossy_from((240. * n).round())).line_rule(LineSpacingType::Auto);
    }
    if let Some(n) = twips("above") {
        spacing = spacing.before(u32::lossy_from(n));
    }
    if let Some(n) = twips("below") {
        spacing = spacing.after(u32::lossy_from(n));
    }
    p.line_spacing(spacing)
}

struct Writer<'a> {
    draft: bool,
    include_images: bool,
    book: &'a Book,
    /// Footnotes written so far; the last one's id.
    footnotes: usize,
}

impl Writer<'_> {
    /// One paragraph, in the body or in a footnote; `lead` goes first (a
    /// footnote's number).
    fn paragraph(&mut self, para: &Para, in_note: bool, lead: Option<Run>) -> Paragraph {
        let quoted = para.depth > 0;
        let heading;
        let style = match para.role {
            Role::ChapterTitle | Role::Division(_) => {
                let level = if let Role::Division(level) = para.role { level } else { self.book.chapter_level() };
                heading = style::heading(level);
                heading.as_str()
            }
            Role::Centered | Role::Figure => style::CENTERED,
            Role::End => style::END,
            Role::SceneBreak => style::SCENE_BREAK,
            Role::Heading(..=2) => style::SCENE_HEADING,
            Role::Heading(_) => style::SCENE_SUBHEADING,
            Role::Body | Role::Raw if in_note => style::FOOTNOTE_TEXT,
            Role::Body if quoted => style::QUOTE,
            Role::Body => style::BODY,
            Role::Raw => style::RAW,
        };
        let mut p = Paragraph::new().style(style);
        if para.role == Role::SceneBreak {
            p = p.keep_next(true);
        }
        if quoted {
            // Footnotes' paragraphs have no first-line indent.
            let first_line = if para.role == Role::Body && !in_note { INDENT } else { 0 };
            let side = INDENT * i32::try_from(para.depth).unwrap_or(1);
            p = p.indent(Some(side), Some(SpecialIndentType::FirstLine(first_line)), Some(side), None);
        }
        if let Some(lead) = lead {
            p = p.add_run(lead).add_run(Run::new().add_text(" "));
        }
        match &para.content {
            Content::Inlines(inlines) => self.inlines(p, inlines, Format::default(), in_note),
            Content::Hidden(text) => p.add_run(Run::new().vanish().add_text(smf::xml_text(text))),
            Content::Text(text) => text_run(p, text, Format::default(), true),
            Content::OwnedText(text) => text_run(p, text, Format::default(), true),
            Content::Figure(_) => p,
        }
    }

    fn inlines(&mut self, mut p: Paragraph, inlines: &[Inline], format: Format, in_note: bool) -> Paragraph {
        for inline in inlines {
            p = match inline {
                Inline::Text(text) | Inline::Raw(text) => text_run(p, text, format, false),
                Inline::Image(img) => {
                    if self.include_images
                        && let Some(pic) = images::inline_pic(self.book, img)
                    {
                        p.add_run(format.run().add_image(pic))
                    } else {
                        let text = smf::image_placeholder("Image", &img.alt, None);
                        text_run(p, &text, format, false)
                    }
                }
                Inline::Emphasis(content) => self.inlines(p, content, Format { italic: true, ..format }, in_note),
                Inline::Strong(content) => self.inlines(p, content, Format { bold: true, ..format }, in_note),
                Inline::Styled(true, props, _) => if self.draft { paragraph_format(p, props) } else { p },
                Inline::Styled(false, props, content) => self.inlines(p, content, Format {
                    draft: self.draft.then_some(props),
                    bold: format.bold || props.on("bold"), italic: format.italic || props.on("italic"),
                    small_caps: format.small_caps || props.on("caps"),
                }, in_note),
                Inline::SmallCaps(content) => self.inlines(p, content, Format { small_caps: true, ..format }, in_note),
                Inline::LineBreak => p.add_run(format.run().add_break(BreakType::TextWrapping)),
                // A note inside a note has nowhere to go.
                Inline::Note(_) if in_note => p,
                Inline::Note(n) => match n.checked_sub(1).and_then(|i| self.book.notes.get(i)) {
                    Some(note) => {
                        let footnote = self.footnote(&note.blocks);
                        p.add_run(Run::new().add_footnote_reference(footnote))
                    }
                    None => text_run(p, &format!("[{n}]"), format, false),
                },
            };
        }
        p
    }

    /// A footnote: its paragraphs, the first led by the footnote's number.
    fn footnote(&mut self, blocks: &[Block]) -> Footnote {
        self.footnotes += 1;
        let mut footnote = Footnote { id: self.footnotes, content: Vec::new() };
        let mark = || Run::new().style(style::FOOTNOTE_REFERENCE).add_footnote_ref();
        for (i, para) in smf::note(blocks).iter().enumerate() {
            let lead = (i == 0).then(mark);
            footnote.content.push(self.paragraph(para, true, lead));
        }
        if footnote.content.is_empty() {
            footnote.content.push(Paragraph::new().style(style::FOOTNOTE_TEXT).add_run(mark()));
        }
        footnote
    }
}

/// Add `text` as one run: tabs as tabs; newlines as line breaks when
/// `breaks`, else as spaces (a soft line break in Markdown).
fn text_run(p: Paragraph, text: &str, format: Format, breaks: bool) -> Paragraph {
    let text = smf::xml_text(text);
    let mut run = format.run();
    let mut pending = String::new();
    for c in text.chars() {
        match c {
            '\t' | '\n' if !(c == '\n' && !breaks) => {
                if !pending.is_empty() {
                    run = run.add_text(std::mem::take(&mut pending));
                }
                run = if c == '\t' { run.add_tab() } else { run.add_break(BreakType::TextWrapping) };
            }
            '\n' => pending.push(' '),
            c => pending.push(c),
        }
    }
    if !pending.is_empty() {
        run = run.add_text(pending);
    }
    p.add_run(run)
}
