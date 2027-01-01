//! `content.xml` for the ODT export: the cover and the manuscript as
//! paragraphs, with the automatic paragraph and text styles they use, and
//! the text writer that keeps the spaces ODF would collapse.

use std::collections::BTreeMap;
// `write!` to a `String` can't fail: its `fmt::Result` is dropped with `.ok()`.
use std::fmt::Write as _;

use super::images::{Picture, draw_frame};
use super::{NAMESPACES, VERSION, style};
use crate::export::smf::{self, Content, Cover, INDENT, Para, Role, inches};
use crate::export::{ManuscriptOptions, PageSize};
use crate::manuscript::{Block, Book, Figure, ImageAlign, Inline, SpreadSide};
use crate::num::LossyFrom;

/// Plain text for ODF: escaped, with spaces ODF would collapse kept.
pub(super) fn escaped_text(text: &str) -> String {
    let mut writer = TextWriter::default();
    writer.text(text, true);
    writer.out
}

/// `content.xml`: the cover, then the manuscript.
pub(super) fn content(
    book: &Book,
    options: &ManuscriptOptions,
    pictures: &[Picture],
    pic_map: &BTreeMap<String, usize>,
) -> String {
    let mut body = Body {
        book,
        draft: options.draft,
        include_images: options.include_images,
        page: options.page,
        pictures,
        pic_map,
        styles: BTreeMap::new(),
        text: TextWriter::default(),
        paragraph_styles: BTreeMap::new(),
        notes: 0,
    };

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
    for (i, para) in smf::body_with_images(book, options.draft, options.include_images).iter().enumerate() {
        body.paragraph(para, false, i == 0);
    }

    let mut xml = String::with_capacity(body.text.out.len() + 4096);
    write!(
        xml,
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content {NAMESPACES} office:version="{VERSION}"><office:automatic-styles>"#
    ).ok();
    for ((parent, master, props), name) in &body.paragraph_styles {
        let master = master.as_ref().map(|m| format!(r#" style:master-page-name="{m}""#)).unwrap_or_default();
        write!(
            xml,
            r#"<style:style style:name="{name}" style:family="paragraph" style:parent-style-name="{parent}"{master}><style:paragraph-properties {props}/></style:style>"#
        ).ok();
    }
    for (props, name) in &body.styles {
        write!(
            xml,
            r#"<style:style style:name="{name}" style:family="text"><style:text-properties {props}/></style:style>"#
        )
        .ok();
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
            write!(
                xml,
                r#"<style:style style:name="{}" style:family="text"><style:text-properties{props}/></style:style>"#,
                format.name()
            ).ok();
        }
    }
    xml.push_str("</office:automatic-styles><office:body><office:text>");
    xml.push_str(&body.text.out);
    xml.push_str("</office:text></office:body></office:document-content>");
    xml
}

fn formatting(p: &crate::draft::Properties, para: bool) -> String {
    let mut props = String::new();
    let mut add = |key: &str, value: &str| {
        write!(props, r#" {key}="{value}""#).ok();
    };
    if para {
        if p.get("keep").is_some() {
            add("fo:keep-together", "always");
        }
        if p.get("keep") == Some("next") {
            add("fo:keep-with-next", "always");
        }
        if p.on("reveal") {
            add("fo:break-before", "page");
        }
        for (key, attr) in [
            ("left", "fo:margin-left"),
            ("right", "fo:margin-right"),
            ("above", "fo:margin-top"),
            ("below", "fo:margin-bottom"),
            ("first", "fo:text-indent"),
        ] {
            if let Some(n) = p.number(key) {
                add(attr, &format!("{n}pt"));
            }
        }
        if let Some(align) = p.get("align") {
            add("fo:text-align", align);
        }
        if let Some(n) = p.number("line") {
            add("fo:line-height", &format!("{}%", 100. * n));
        }
    } else {
        if let Some(font) = p.get("font") {
            add("fo:font-family", font);
        }
        if let Some(n) = p.number("size") {
            add("fo:font-size", &format!("{n}pt"));
        }
        if let Some(v) = p.ink("color") {
            add("fo:color", v);
        }
        if let Some(v) = p.ink("highlight") {
            add("fo:background-color", v);
        }
        if p.on("underline") {
            add("style:text-underline-style", "solid");
        }
        if p.on("strike") {
            add("style:text-line-through-style", "solid");
        }
    }
    props
}

struct Body<'a> {
    draft: bool,
    include_images: bool,
    page: PageSize,
    pictures: &'a [Picture],
    pic_map: &'a BTreeMap<String, usize>,
    styles: BTreeMap<String, String>,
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
        if let Content::Figure(fig) = para.content {
            self.figure(fig, start);
            return;
        }
        let quoted = para.depth > 0;
        let (element, level, base) = match para.role {
            Role::ChapterTitle => {
                let level = self.book.chapter_level();
                ("h", Some(level), style::heading(level))
            }
            Role::Division(level) => ("h", Some(level), style::heading(level)),
            Role::Heading(..=2) => ("p", None, style::SCENE_HEADING.to_owned()),
            Role::Heading(_) => ("p", None, style::SCENE_SUBHEADING.to_owned()),
            Role::Centered | Role::Figure => ("p", None, style::CENTERED.to_owned()),
            Role::End => ("p", None, style::END.to_owned()),
            Role::SceneBreak => ("p", None, style::SCENE_BREAK.to_owned()),
            Role::Body | Role::Raw if in_note => ("p", None, style::FOOTNOTE.to_owned()),
            Role::Body if quoted => ("p", None, style::QUOTE.to_owned()),
            Role::Body => ("p", None, style::BODY.to_owned()),
            Role::Raw => ("p", None, style::RAW.to_owned()),
        };
        let name = if self.draft && let Content::Inlines(items) = para.content
            && let Some(p) = crate::draft::output::paragraph(items) {
            if start {
                self.automatic(&base, Some(style::STANDARD), &format!("style:page-number=\"1\" {}", formatting(p, true)))
            } else { self.automatic(&base, None, &formatting(p, true)) }
        } else if quoted {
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
        match &para.content {
            Content::Inlines(inlines) => self.inlines(inlines, Format::default(), in_note),
            Content::Hidden(title) => self.text.out.push_str(&format!(r#"<text:hidden-text xmlns:ooow="http://openoffice.org/2004/writer" text:condition="ooow:true()" text:is-hidden="true" text:string-value="{}"/>"#, smf::escape(title))),
            Content::Text(text) => self.text.text(text, true),
            Content::OwnedText(text) => self.text.text(text, true),
            Content::Figure(_) => {}
        }
        self.text.close(element);
    }

    fn figure(&mut self, fig: &Figure, start: bool) {
        let max_w = smf::text_width(self.page);
        let max_h = smf::text_height(self.page);
        let master = start.then_some(style::STANDARD);
        match fig {
            Figure::Block { path, alt, caption, width_pct, align } => {
                let target_w = i32::lossy_from(f64::from(max_w) * (f64::from((*width_pct).clamp(10, 100)) / 100.0));
                if let Some(pic) = self.pic_map.get(path).and_then(|&i| self.pictures.get(i)) {
                    let (w, h) = smf::fit_twips(pic.width, pic.height, target_w, max_h);
                    let fo_align = match align {
                        ImageAlign::Left => "start",
                        ImageAlign::Center => "center",
                        ImageAlign::Right => "end",
                    };
                    let st = self.automatic(style::CENTERED, master, &format!(r#"fo:text-align="{fo_align}" fo:text-indent="0in""#));
                    self.emit_pic_and_caption(&st, pic, w, h, alt, caption.as_deref());
                } else {
                    let st = if start { self.automatic(style::CENTERED, master, r#"style:page-number="1""#) } else { style::CENTERED.to_owned() };
                    self.emit_plain_p(&st, &smf::image_placeholder("Illustration", alt, caption.as_deref()));
                }
            }
            Figure::Plate { image, .. } | Figure::PanoramicSpread { image, .. } => {
                let label = if matches!(fig, Figure::PanoramicSpread { .. }) { "Two-page spread" } else { "Plate" };
                self.full_page_image(max_w, max_h, label, image, master);
            }
            Figure::PairedSpread { verso, recto, .. } => {
                for (i, side) in [verso, recto].into_iter().enumerate() {
                    let side_master = (i == 0).then_some(master).flatten();
                    match side {
                        SpreadSide::Image(image) => self.full_page_image(max_w, max_h, "Plate", image, side_master),
                        SpreadSide::Text(blocks) => {
                            for block in blocks {
                                if let Block::Paragraph(inlines) = block {
                                    let p = Para { role: Role::Body, depth: 0, content: Content::Inlines(inlines) };
                                    self.paragraph(&p, false, i == 0 && start);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn emit_pic_and_caption(&mut self, style_name: &str, pic: &Picture, w: i32, h: i32, alt: &str, caption: Option<&str>) {
        self.text.open("p", style_name, None);
        self.text.out.push_str(&draw_frame(pic, w, h, alt));
        self.text.close("p");
        if let Some(cap) = caption.filter(|c| !c.trim().is_empty()) {
            self.text.open("p", style::CENTERED, None);
            self.text.span(cap, Format { italic: true, bold: false, small_caps: false });
            self.text.close("p");
        }
    }

    fn emit_plain_p(&mut self, style_name: &str, text: &str) {
        self.text.open("p", style_name, None);
        self.text.text(text, true);
        self.text.close("p");
    }

    fn full_page_image(&mut self, max_w: i32, max_h: i32, label: &str, image: &crate::manuscript::PlateImage, master: Option<&str>) {
        let st = self.automatic(style::CENTERED, master, r#"fo:break-before="page" fo:break-after="page""#);
        if let Some(pic) = self.pic_map.get(&image.path).and_then(|&i| self.pictures.get(i)) {
            let cap_reserve = if image.caption.as_deref().is_some_and(|c| !c.trim().is_empty()) { 480 } else { 0 };
            let (w, h) = smf::fit_twips(pic.width, pic.height, max_w, (max_h - cap_reserve).max(smf::INCH));
            self.emit_pic_and_caption(&st, pic, w, h, &image.alt, image.caption.as_deref());
        } else {
            self.emit_plain_p(&st, &smf::image_placeholder(label, &image.alt, image.caption.as_deref()));
        }
    }

    fn inlines(&mut self, inlines: &[Inline], format: Format, in_note: bool) {
        for inline in inlines {
            match inline {
                Inline::Text(text) | Inline::Raw(text) => self.text.span(text, format),
                Inline::Image(img) => {
                    if self.include_images
                        && let Some(pic) = self.pic_map.get(&img.path).and_then(|&i| self.pictures.get(i))
                    {
                        let h_tw = i32::lossy_from((f64::from(img.height_em.clamp(0.5, 4.0)) * 240.0).round());
                        let w_tw = i32::lossy_from(
                            (f64::from(h_tw) * (f64::from(pic.width.max(1)) / f64::from(pic.height.max(1)))).round(),
                        );
                        self.text.out.push_str(&draw_frame(pic, w_tw.max(1), h_tw.max(1), &img.alt));
                    } else {
                        let text = smf::image_placeholder("Image", &img.alt, None);
                        self.text.span(&text, format);
                    }
                }
                Inline::Emphasis(content) => self.inlines(content, Format { italic: true, ..format }, in_note),
                Inline::Strong(content) => self.inlines(content, Format { bold: true, ..format }, in_note),
                Inline::Styled(true, ..) => {}
                Inline::Styled(false, p, content) => {
                    let props = formatting(p, false);
                    let custom = self.draft && !props.is_empty();
                    if custom {
                        let n = self.styles.len();
                        let name = self.styles.entry(props).or_insert_with(|| format!("D{n}"));
                        write!(self.text.out, r#"<text:span text:style-name="{name}">"#).ok();
                    }
                    self.inlines(content, Format { bold: format.bold || p.on("bold"),
                        italic: format.italic || p.on("italic"), small_caps: format.small_caps || p.on("caps") }, in_note);
                    if custom { self.text.out.push_str("</text:span>"); }
                }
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
        write!(
            self.text.out,
            r#"<text:note text:id="ftn{n}" text:note-class="footnote"><text:note-citation>{n}</text:note-citation><text:note-body>"#
        ).ok();
        let paras = smf::note(blocks);
        if paras.is_empty() {
            write!(self.text.out, r#"<text:p text:style-name="{}"/>"#, style::FOOTNOTE).ok();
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
        write!(self.out, r#"<text:{element} text:style-name="{style}""#).ok();
        if let Some(level) = level {
            write!(self.out, r#" text:outline-level="{level}""#).ok();
        }
        self.out.push('>');
        self.space = true;
    }

    fn close(&mut self, element: &str) {
        write!(self.out, "</text:{element}>").ok();
    }

    /// Text in `format`, as a span when it has any.
    fn span(&mut self, text: &str, format: Format) {
        if format == Format::default() {
            return self.text(text, false);
        }
        if let Some(used) = self.formats.get_mut(format.bits()) {
            *used = true;
        }
        write!(self.out, r#"<text:span text:style-name="{}">"#, format.name()).ok();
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
