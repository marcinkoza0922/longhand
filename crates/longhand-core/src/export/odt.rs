//! ODT export in Standard Manuscript Format
//! (`docs/design/import-export/export.md`), written by hand: no crate
//! writes ODT.
//!
//! The package is `mimetype` (first and stored, as ODF requires),
//! `META-INF/manifest.xml`, `meta.xml` (title, author, word count),
//! `settings.xml`, `styles.xml` and `content.xml`. `styles.xml` holds the
//! named paragraph styles (Body, Quote, Scene Break, Scene Heading,
//! Heading 1 for chapter titles…) and two master pages: "First Page" for the cover, with no header, and
//! "Standard", whose header is the running head with a page-number field.
//! The first page after the cover switches to "Standard" and restarts the
//! numbering at 1.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

use super::smf::{self, Content, Cover, INDENT, Para, Role, escape, inches};
use super::{ManuscriptFont, ManuscriptOptions};
use crate::manuscript::{Block, Book, Inline};
use crate::{Error, Result};

#[cfg(test)]
mod tests;

pub(super) const MIME_TYPE: &str = "application/vnd.oasis.opendocument.text";
const VERSION: &str = "1.2";

const NS_OFFICE: &str = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";
const NAMESPACES: &str = concat!(
    r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" "#,
    r#"xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" "#,
    r#"xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" "#,
    r#"xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" "#,
    r#"xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" "#,
    r#"xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0" "#,
    r#"xmlns:dc="http://purl.org/dc/elements/1.1/""#
);

/// Named styles, as ODF encodes their display names (a space is `_20_`).
mod style {
    pub const BODY: &str = "Body";
    /// "Heading 1", as in the DOCX.
    pub const CHAPTER: &str = "Heading_20_1";
    pub const CENTERED: &str = "Centered";
    pub const SCENE_BREAK: &str = "Scene_20_Break";
    /// A level 2 heading inside a scene: centered, bold.
    pub const SCENE_HEADING: &str = "Scene_20_Heading";
    /// Level 3 and deeper: centered, italic.
    pub const SCENE_SUBHEADING: &str = "Scene_20_Subheading";
    pub const QUOTE: &str = "Quote";
    pub const RAW: &str = "Raw_20_Text";
    pub const COVER: &str = "Cover";
    pub const COVER_TITLE: &str = "Cover_20_Title";
    pub const HEADER: &str = "Header";
    pub const FOOTNOTE: &str = "Footnote";
    pub const FIRST_PAGE: &str = "First_20_Page";
    pub const STANDARD: &str = "Standard";
}

pub(super) fn write(book: &Book, options: &ManuscriptOptions) -> Result<Vec<u8>> {
    let parts = [
        ("META-INF/manifest.xml", manifest()),
        ("meta.xml", meta(book)),
        ("settings.xml", settings()),
        ("styles.xml", styles(book, options)),
        ("content.xml", content(book, options)),
    ];
    let error = |e: zip::result::ZipError| Error::Serialize { what: "ODT", message: e.to_string() };
    let io_error = |e: std::io::Error| Error::Serialize { what: "ODT", message: e.to_string() };
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("mimetype", SimpleFileOptions::default().compression_method(CompressionMethod::Stored))
        .map_err(error)?;
    zip.write_all(MIME_TYPE.as_bytes()).map_err(io_error)?;
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, xml) in parts {
        zip.start_file(name, deflated).map_err(error)?;
        zip.write_all(xml.as_bytes()).map_err(io_error)?;
    }
    Ok(zip.finish().map_err(error)?.into_inner())
}

fn manifest() -> String {
    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="{VERSION}"><manifest:file-entry manifest:full-path="/" manifest:version="{VERSION}" manifest:media-type="{MIME_TYPE}"/>"#
    );
    for part in ["content.xml", "styles.xml", "meta.xml", "settings.xml"] {
        let _ = write!(xml, r#"<manifest:file-entry manifest:full-path="{part}" manifest:media-type="text/xml"/>"#);
    }
    xml.push_str("</manifest:manifest>");
    xml
}

/// The title, the byline as the author, the language and the word count.
fn meta(book: &Book) -> String {
    let author = if book.byline.trim().is_empty() { &book.author } else { &book.byline };
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?><office:document-meta {ns} office:version="{version}"><office:meta>"#,
            "<meta:generator>Longhand</meta:generator><dc:title>{title}</dc:title>",
            "<meta:initial-creator>{author}</meta:initial-creator><dc:creator>{author}</dc:creator>",
            "<dc:language>{language}</dc:language>",
            r#"<meta:document-statistic meta:word-count="{words}"/></office:meta></office:document-meta>"#
        ),
        ns = NAMESPACES,
        version = VERSION,
        title = escape(book.title.trim()),
        author = escape(author.trim()),
        language = escape(&book.language),
        words = book.word_count(),
    )
}

/// LibreOffice's settings: only that space above a paragraph counts at the
/// top of a page too, which a chapter's opening relies on.
fn settings() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?><office:document-settings xmlns:office="{office}" "#,
            r#"xmlns:config="urn:oasis:names:tc:opendocument:xmlns:config:1.0" office:version="{version}">"#,
            r#"<office:settings><config:config-item-set config:name="ooo:configuration-settings">"#,
            r#"<config:config-item config:name="AddParaTableSpacingAtStart" config:type="boolean">true</config:config-item>"#,
            "</config:config-item-set></office:settings></office:document-settings>"
        ),
        office = NS_OFFICE,
        version = VERSION
    )
}

/// `fo:language`, `fo:script` and `fo:country` from a BCP 47 tag.
fn language_attributes(tag: &str) -> String {
    let mut parts = tag.split(['-', '_']).filter(|p| !p.is_empty());
    let Some(language) = parts.next() else { return String::new() };
    let mut attrs = format!(r#" fo:language="{}""#, escape(&language.to_lowercase()));
    let mut country = None;
    for part in parts {
        if part.len() == 4 && part.chars().all(|c| c.is_ascii_alphabetic()) {
            let _ = write!(attrs, r#" fo:script="{}""#, escape(part));
        } else if country.is_none()
            && ((part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic()))
                || (part.len() == 3 && part.chars().all(|c| c.is_ascii_digit())))
        {
            country = Some(part.to_uppercase());
        }
    }
    if let Some(country) = country {
        let _ = write!(attrs, r#" fo:country="{}""#, escape(&country));
    }
    attrs
}

/// `styles.xml`: fonts, the named styles, the page layouts and the two
/// master pages.
fn styles(book: &Book, options: &ManuscriptOptions) -> String {
    let (font, family, pitch) = match options.font {
        ManuscriptFont::Times => ("Times New Roman", "roman", "variable"),
        ManuscriptFont::Courier => ("Courier New", "modern", "fixed"),
    };
    let (width, height) = smf::page_twips(options.page);
    let zero = inches(0);
    let indent = inches(INDENT);
    let mut xml = String::with_capacity(8 * 1024);
    let _ = write!(
        xml,
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-styles {NAMESPACES} office:version="{VERSION}">"#
    );
    let _ = write!(
        xml,
        r#"<office:font-face-decls><style:font-face style:name="{font}" svg:font-family="&apos;{font}&apos;" style:font-family-generic="{family}" style:font-pitch="{pitch}"/></office:font-face-decls>"#
    );
    xml.push_str("<office:styles>");
    // Everything is 12 pt, double-spaced, with no space between paragraphs.
    let _ = write!(
        xml,
        concat!(
            r#"<style:default-style style:family="paragraph"><style:paragraph-properties fo:line-height="200%" "#,
            r#"fo:margin-top="{zero}" fo:margin-bottom="{zero}" fo:orphans="2" fo:widows="2" style:tab-stop-distance="{indent}" "#,
            r#"style:writing-mode="page"/><style:text-properties style:font-name="{font}" fo:font-size="12pt"{lang} "#,
            r#"style:font-name-asian="{font}" style:font-size-asian="12pt" style:font-name-complex="{font}" "#,
            r#"style:font-size-complex="12pt" fo:hyphenate="false"/></style:default-style>"#
        ),
        zero = zero,
        indent = indent,
        font = font,
        lang = language_attributes(&book.language),
    );
    let paragraph = |xml: &mut String, name: &str, display: &str, parent: &str, extra: &str, props: &str| {
        let _ = write!(
            xml,
            r#"<style:style style:name="{name}" style:display-name="{display}" style:family="paragraph"{parent}{extra}><style:paragraph-properties {props}/></style:style>"#,
            parent = if parent.is_empty() { String::new() } else { format!(r#" style:parent-style-name="{parent}""#) },
        );
    };
    let no_indent = format!(r#"fo:margin-left="{zero}" fo:margin-right="{zero}" fo:text-indent="{zero}""#);
    let centered = format!(r#"{no_indent} fo:text-align="center""#);
    let single = r#"fo:line-height="100%""#;
    xml.push_str(r#"<style:style style:name="Standard" style:family="paragraph" style:class="text"/>"#);
    paragraph(
        &mut xml,
        style::BODY,
        "Body",
        "Standard",
        r#" style:class="text""#,
        &format!(r#"fo:text-indent="{indent}""#),
    );
    paragraph(
        &mut xml,
        style::CHAPTER,
        "Heading 1",
        "Standard",
        &format!(r#" style:next-style-name="{}" style:default-outline-level="1" style:class="text""#, style::BODY),
        &format!(
            r#"{centered} fo:margin-top="{}" fo:break-before="page" fo:keep-with-next="always""#,
            inches(smf::chapter_drop(options.page))
        ),
    );
    paragraph(&mut xml, style::CENTERED, "Centered", "Standard", "", &centered);
    paragraph(
        &mut xml,
        style::SCENE_BREAK,
        "Scene Break",
        "Standard",
        &format!(r#" style:next-style-name="{}""#, style::BODY),
        &centered,
    );
    paragraph(
        &mut xml,
        style::QUOTE,
        "Quote",
        "Standard",
        r#" style:class="html""#,
        &format!(r#"fo:margin-left="{indent}" fo:margin-right="{indent}" fo:text-indent="{indent}""#),
    );
    paragraph(&mut xml, style::RAW, "Raw Text", "Standard", "", &no_indent);
    // Headings inside a scene are centered paragraphs, not document
    // headings, as in the PDF manuscript.
    for (name, display, text) in [
        (
            style::SCENE_HEADING,
            "Scene Heading",
            r#"fo:font-weight="bold" style:font-weight-asian="bold" style:font-weight-complex="bold""#,
        ),
        (
            style::SCENE_SUBHEADING,
            "Scene Subheading",
            r#"fo:font-style="italic" style:font-style-asian="italic" style:font-style-complex="italic""#,
        ),
    ] {
        let _ = write!(
            xml,
            concat!(
                r#"<style:style style:name="{name}" style:display-name="{display}" style:family="paragraph" "#,
                r#"style:parent-style-name="Standard" style:next-style-name="{next}">"#,
                r#"<style:paragraph-properties {centered} fo:keep-with-next="always"/><style:text-properties {text}/></style:style>"#
            ),
            name = name,
            display = display,
            next = style::BODY,
            centered = centered,
            text = text,
        );
    }
    let right_tab = format!(
        r#"<style:tab-stops><style:tab-stop style:position="{}" style:type="right"/></style:tab-stops>"#,
        inches(smf::text_width(options.page))
    );
    let _ = write!(
        xml,
        r#"<style:style style:name="{}" style:display-name="Cover" style:family="paragraph" style:parent-style-name="Standard"><style:paragraph-properties {no_indent} {single}>{right_tab}</style:paragraph-properties></style:style>"#,
        style::COVER
    );
    paragraph(&mut xml, style::COVER_TITLE, "Cover Title", "Standard", "", &centered);
    paragraph(
        &mut xml,
        style::HEADER,
        "Header",
        "Standard",
        r#" style:class="extra""#,
        &format!(r#"{no_indent} {single} fo:text-align="end""#),
    );
    paragraph(
        &mut xml,
        style::FOOTNOTE,
        "Footnote",
        "Standard",
        r#" style:class="extra""#,
        // A hanging indent, as in LibreOffice's own Footnote style: the
        // note's number sits in it, apart from the text.
        &format!(r#"fo:margin-left="0.2in" fo:margin-right="{zero}" fo:text-indent="-0.2in" {single}"#),
    );
    // The footnote's number: superscript in the text, plain in the note.
    xml.push_str(concat!(
        r#"<style:style style:name="Footnote_20_anchor" style:display-name="Footnote anchor" style:family="text">"#,
        r#"<style:text-properties style:text-position="super 58%"/></style:style>"#,
        r#"<style:style style:name="Footnote_20_Symbol" style:display-name="Footnote Symbol" style:family="text"/>"#,
        r#"<text:notes-configuration text:note-class="footnote" text:citation-style-name="Footnote_20_Symbol" "#,
        r#"text:citation-body-style-name="Footnote_20_anchor" style:num-format="1" text:start-value="0" "#,
        r#"text:footnotes-position="page" text:start-numbering-at="document"/>"#,
    ));
    xml.push_str("</office:styles>");

    // Page layouts: the cover's with no header; the manuscript's with the
    // header half an inch from the top and the text an inch down.
    let page = format!(
        r#"fo:page-width="{}" fo:page-height="{}" style:print-orientation="portrait""#,
        inches(width),
        inches(height)
    );
    let margins = |top: i32| {
        format!(
            r#"fo:margin-top="{}" fo:margin-bottom="{m}" fo:margin-left="{m}" fo:margin-right="{m}""#,
            inches(top),
            m = inches(smf::MARGIN)
        )
    };
    let half_gap = inches((smf::MARGIN - smf::HEADER_DISTANCE) / 2);
    let _ = write!(
        xml,
        concat!(
            "<office:automatic-styles>",
            r#"<style:page-layout style:name="pm_cover"><style:page-layout-properties {page} {cover_margins}/></style:page-layout>"#,
            r#"<style:page-layout style:name="pm_body"><style:page-layout-properties {page} {body_margins}/>"#,
            r#"<style:header-style><style:header-footer-properties fo:min-height="{half_gap}" fo:margin-left="{zero}" "#,
            r#"fo:margin-right="{zero}" fo:margin-bottom="{half_gap}" style:dynamic-spacing="false"/></style:header-style>"#,
            "</style:page-layout></office:automatic-styles>"
        ),
        page = page,
        cover_margins = margins(smf::MARGIN),
        body_margins = margins(smf::HEADER_DISTANCE),
        half_gap = half_gap,
        zero = zero,
    );
    let _ = write!(
        xml,
        concat!(
            "<office:master-styles>",
            r#"<style:master-page style:name="{standard}" style:page-layout-name="pm_body"><style:header>"#,
            r#"<text:p text:style-name="{header}">{head}<text:page-number text:select-page="current">1</text:page-number></text:p>"#,
            "</style:header></style:master-page>",
            r#"<style:master-page style:name="{first}" style:display-name="First Page" style:page-layout-name="pm_cover" "#,
            r#"style:next-style-name="{standard}"/>"#,
            "</office:master-styles></office:document-styles>"
        ),
        standard = style::STANDARD,
        header = style::HEADER,
        head = escaped_text(&smf::running_head(book, options)),
        first = style::FIRST_PAGE,
    );
    xml
}

/// Plain text for ODF: escaped, with spaces ODF would collapse kept.
fn escaped_text(text: &str) -> String {
    let mut writer = TextWriter::default();
    writer.text(text, true);
    writer.out
}

/// `content.xml`: the cover, then the manuscript.
fn content(book: &Book, options: &ManuscriptOptions) -> String {
    let mut body = Body { book, text: TextWriter::default(), paragraph_styles: BTreeMap::new(), notes: 0 };

    // The cover, on the "First Page" master.
    let cover = Cover::new(book, options);
    let first_style = body.automatic(style::COVER, Some(style::FIRST_PAGE), "");
    body.text.open("p", &first_style, None);
    body.text.text(cover.contact.first().map(String::as_str).unwrap_or(""), false);
    body.text.out.push_str("<text:tab/>");
    body.text.text(&cover.words, false);
    body.text.close("p");
    for line in cover.contact.iter().skip(1) {
        body.text.open("p", style::COVER, None);
        body.text.text(line, false);
        body.text.close("p");
    }
    let drop = smf::cover_title_drop(options.page, cover.top_lines());
    let title_style = body.automatic(style::COVER_TITLE, None, &format!(r#"fo:margin-top="{}""#, inches(drop)));
    body.text.open("p", &title_style, None);
    body.text.text(&cover.title, false);
    body.text.close("p");
    if !cover.byline.is_empty() {
        body.text.open("p", style::COVER_TITLE, None);
        body.text.text(&cover.byline, false);
        body.text.close("p");
    }

    // The manuscript: its first paragraph moves to the "Standard" master,
    // which starts a new page numbered 1.
    for (i, para) in smf::body(book).iter().enumerate() {
        body.paragraph(para, false, i == 0);
    }

    let mut xml = String::with_capacity(body.text.out.len() + 4096);
    let _ = write!(
        xml,
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content {NAMESPACES} office:version="{VERSION}"><office:automatic-styles>"#
    );
    for ((parent, master, props), name) in &body.paragraph_styles {
        let master = master.as_ref().map(|m| format!(r#" style:master-page-name="{m}""#)).unwrap_or_default();
        let _ = write!(
            xml,
            r#"<style:style style:name="{name}" style:family="paragraph" style:parent-style-name="{parent}"{master}><style:paragraph-properties {props}/></style:style>"#
        );
    }
    for (bits, used) in body.text.formats.iter().enumerate() {
        if *used {
            let format = Format::from_bits(bits);
            let mut props = String::new();
            if format.italic {
                props.push_str(
                    r#" fo:font-style="italic" style:font-style-asian="italic" style:font-style-complex="italic""#,
                );
            }
            if format.bold {
                props.push_str(
                    r#" fo:font-weight="bold" style:font-weight-asian="bold" style:font-weight-complex="bold""#,
                );
            }
            if format.small_caps {
                props.push_str(r#" fo:font-variant="small-caps""#);
            }
            let _ = write!(
                xml,
                r#"<style:style style:name="{}" style:family="text"><style:text-properties{props}/></style:style>"#,
                format.name()
            );
        }
    }
    xml.push_str("</office:automatic-styles><office:body><office:text>");
    xml.push_str(&body.text.out);
    xml.push_str("</office:text></office:body></office:document-content>");
    xml
}

struct Body<'a> {
    book: &'a Book,
    text: TextWriter,
    /// Automatic paragraph styles: (parent, master page, properties) → name.
    paragraph_styles: BTreeMap<(String, Option<String>, String), String>,
    /// Footnotes written so far.
    notes: usize,
}

impl Body<'_> {
    /// The name of an automatic paragraph style: `parent` with `props`,
    /// starting `master` if given.
    fn automatic(&mut self, parent: &str, master: Option<&str>, props: &str) -> String {
        let count = self.paragraph_styles.len();
        self.paragraph_styles
            .entry((parent.to_owned(), master.map(str::to_owned), props.to_owned()))
            .or_insert_with(|| format!("P{}", count + 1))
            .clone()
    }

    /// One paragraph, in the body or a footnote. `start` makes it the
    /// first on the manuscript's master page, numbered 1.
    fn paragraph(&mut self, para: &Para, in_note: bool, start: bool) {
        let quoted = para.depth > 0;
        let (element, level, base) = match para.role {
            Role::ChapterTitle => ("h", Some(1), style::CHAPTER.to_owned()),
            Role::Heading(..=2) => ("p", None, style::SCENE_HEADING.to_owned()),
            Role::Heading(_) => ("p", None, style::SCENE_SUBHEADING.to_owned()),
            Role::Centered => ("p", None, style::CENTERED.to_owned()),
            Role::SceneBreak => ("p", None, style::SCENE_BREAK.to_owned()),
            Role::Body | Role::Raw if in_note => ("p", None, style::FOOTNOTE.to_owned()),
            Role::Body if quoted => ("p", None, style::QUOTE.to_owned()),
            Role::Body => ("p", None, style::BODY.to_owned()),
            Role::Raw => ("p", None, style::RAW.to_owned()),
        };
        let name = if quoted {
            // Footnotes' paragraphs have no first-line indent.
            let first_line = inches(if para.role == Role::Body && !in_note { INDENT } else { 0 });
            let side = inches(INDENT * i32::try_from(para.depth).unwrap_or(1));
            let props = format!(r#"fo:margin-left="{side}" fo:margin-right="{side}" fo:text-indent="{first_line}""#);
            self.automatic(&base, None, &props)
        } else if start {
            self.automatic(&base, Some(style::STANDARD), r#"style:page-number="1""#)
        } else {
            base
        };
        self.text.open(element, &name, level);
        match para.content {
            Content::Inlines(inlines) => self.inlines(inlines, Format::default(), in_note),
            Content::Text(text) => self.text.text(text, true),
        }
        self.text.close(element);
    }

    fn inlines(&mut self, inlines: &[Inline], format: Format, in_note: bool) {
        for inline in inlines {
            match inline {
                Inline::Text(text) | Inline::Raw(text) => self.text.span(text, format),
                Inline::Emphasis(content) => self.inlines(content, Format { italic: true, ..format }, in_note),
                Inline::Strong(content) => self.inlines(content, Format { bold: true, ..format }, in_note),
                Inline::SmallCaps(content) => self.inlines(content, Format { small_caps: true, ..format }, in_note),
                Inline::LineBreak => {
                    self.text.out.push_str("<text:line-break/>");
                    self.text.space = true;
                }
                // A note inside a note has nowhere to go.
                Inline::Note(_) if in_note => {}
                Inline::Note(n) => match n.checked_sub(1).and_then(|i| self.book.notes.get(i)) {
                    Some(note) => self.note(&note.blocks),
                    None => self.text.span(&format!("[{n}]"), format),
                },
            }
        }
    }

    /// A footnote, where its reference is.
    fn note(&mut self, blocks: &[Block]) {
        self.notes += 1;
        let n = self.notes;
        let _ = write!(
            self.text.out,
            r#"<text:note text:id="ftn{n}" text:note-class="footnote"><text:note-citation>{n}</text:note-citation><text:note-body>"#
        );
        let paras = smf::note(blocks);
        if paras.is_empty() {
            let _ = write!(self.text.out, r#"<text:p text:style-name="{}"/>"#, style::FOOTNOTE);
        }
        for para in &paras {
            self.paragraph(para, true, false);
        }
        self.text.out.push_str("</text:note-body></text:note>");
        // The note's citation stands before whatever follows: a space after
        // it is a real one.
        self.text.space = false;
    }
}

/// Run formatting from the inlines around a run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Format {
    italic: bool,
    bold: bool,
    small_caps: bool,
}

impl Format {
    fn bits(self) -> usize {
        usize::from(self.italic) | usize::from(self.bold) << 1 | usize::from(self.small_caps) << 2
    }

    fn from_bits(bits: usize) -> Format {
        Format { italic: bits & 1 != 0, bold: bits & 2 != 0, small_caps: bits & 4 != 0 }
    }

    /// The automatic text style's name, like `T_ibc` (italic, bold, caps).
    fn name(self) -> String {
        let mut name = String::from("T_");
        for (on, c) in [(self.italic, 'i'), (self.bold, 'b'), (self.small_caps, 'c')] {
            if on {
                name.push(c);
            }
        }
        name
    }
}

/// Writes paragraphs' text: escaped, with the spaces, tabs and newlines
/// ODF would otherwise collapse as elements.
#[derive(Default)]
struct TextWriter {
    out: String,
    /// The last thing written was white space (or the paragraph's start),
    /// so a space now must be `<text:s/>`.
    space: bool,
    /// The formats used, by [`Format::bits`], for the automatic styles.
    formats: [bool; 8],
}

impl TextWriter {
    fn open(&mut self, element: &str, style: &str, level: Option<u8>) {
        let _ = write!(self.out, r#"<text:{element} text:style-name="{style}""#);
        if let Some(level) = level {
            let _ = write!(self.out, r#" text:outline-level="{level}""#);
        }
        self.out.push('>');
        self.space = true;
    }

    fn close(&mut self, element: &str) {
        let _ = write!(self.out, "</text:{element}>");
    }

    /// Text in `format`, as a span when it has any.
    fn span(&mut self, text: &str, format: Format) {
        if format == Format::default() {
            return self.text(text, false);
        }
        self.formats[format.bits()] = true;
        let _ = write!(self.out, r#"<text:span text:style-name="{}">"#, format.name());
        self.text(text, false);
        self.out.push_str("</text:span>");
    }

    /// Text: newlines as line breaks when `breaks`, else as spaces (a
    /// soft line break in Markdown).
    fn text(&mut self, text: &str, breaks: bool) {
        for c in smf::xml_text(text).chars() {
            match c {
                '\n' if breaks => {
                    self.out.push_str("<text:line-break/>");
                    self.space = true;
                }
                ' ' | '\n' => {
                    if self.space {
                        self.out.push_str("<text:s/>");
                    } else {
                        self.out.push(' ');
                    }
                    self.space = true;
                }
                '\t' => {
                    self.out.push_str("<text:tab/>");
                    self.space = false;
                }
                '&' => self.push("&amp;"),
                '<' => self.push("&lt;"),
                '>' => self.push("&gt;"),
                c => {
                    self.out.push(c);
                    self.space = false;
                }
            }
        }
    }

    fn push(&mut self, s: &str) {
        self.out.push_str(s);
        self.space = false;
    }
}
