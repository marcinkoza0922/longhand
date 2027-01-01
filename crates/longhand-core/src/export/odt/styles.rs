//! `styles.xml` for the ODT export: fonts, the named paragraph styles, the
//! page layouts and the two master pages. Separate from `content.xml`,
//! which only refers to these styles by name.

// `write!` to a `String` can't fail: its `fmt::Result` is dropped with `.ok()`.
use std::fmt::Write as _;

use super::content::escaped_text;
use super::{NAMESPACES, VERSION, style};
use crate::export::smf::{self, INDENT, escape, inches};
use crate::export::{Format, ManuscriptFont, ManuscriptOptions};
use crate::manuscript::Book;

/// `fo:language`, `fo:script` and `fo:country` from a BCP 47 tag.
pub(super) fn language_attributes(tag: &str) -> String {
    let mut parts = tag.split(['-', '_']).filter(|p| !p.is_empty());
    let Some(language) = parts.next() else { return String::new() };
    let mut attrs = format!(r#" fo:language="{}""#, escape(&language.to_lowercase()));
    let mut country = None;
    for part in parts {
        if part.len() == 4 && part.chars().all(|c| c.is_ascii_alphabetic()) {
            write!(attrs, r#" fo:script="{}""#, escape(part)).ok();
        } else if country.is_none()
            && ((part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic()))
                || (part.len() == 3 && part.chars().all(|c| c.is_ascii_digit())))
        {
            country = Some(part.to_uppercase());
        }
    }
    if let Some(country) = country {
        write!(attrs, r#" fo:country="{}""#, escape(&country)).ok();
    }
    attrs
}

/// `styles.xml`: fonts, the named styles, the page layouts and the two
/// master pages.
pub(super) fn styles(book: &Book, options: &ManuscriptOptions) -> String {
    let font = options.font.family(Format::Odt);
    let (family, pitch) = match options.font {
        ManuscriptFont::Times => ("roman", "variable"),
        ManuscriptFont::Courier => ("modern", "fixed"),
    };
    let (width, height) = smf::page_twips(options.page);
    let zero = inches(0);
    let indent = inches(INDENT);
    let mut xml = String::with_capacity(8 * 1024);
    write!(
        xml,
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-styles {NAMESPACES} office:version="{VERSION}">"#
    ).ok();
    write!(
        xml,
        r#"<office:font-face-decls><style:font-face style:name="{font}" svg:font-family="&apos;{font}&apos;" style:font-family-generic="{family}" style:font-pitch="{pitch}"/></office:font-face-decls>"#
    ).ok();
    xml.push_str("<office:styles>");
    // Everything is 12 pt, double-spaced, with no space between paragraphs.
    write!(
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
    ).ok();
    let paragraph = |xml: &mut String, name: &str, display: &str, parent: &str, extra: &str, props: &str| {
        write!(
            xml,
            r#"<style:style style:name="{name}" style:display-name="{display}" style:family="paragraph"{parent}{extra}><style:paragraph-properties {props}/></style:style>"#,
            parent = if parent.is_empty() { String::new() } else { format!(r#" style:parent-style-name="{parent}""#) },
        ).ok();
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
    let chapter_level = book.chapter_level();
    for level in 1..=chapter_level {
        let drop = if level == chapter_level { smf::chapter_drop(options.page) } else { smf::division_drop(options.page) };
        paragraph(
            &mut xml,
            &style::heading(level),
            &format!("Heading {level}"),
            "Standard",
            &format!(
                r#" style:next-style-name="{}" style:default-outline-level="{level}" style:class="text""#,
                style::BODY
            ),
            &format!(
                r#"{centered} fo:margin-top="{}" fo:break-before="page" fo:keep-with-next="always""#,
                inches(drop)
            ),
        );
    }
    paragraph(&mut xml, style::CENTERED, "Centered", "Standard", "", &centered);
    paragraph(&mut xml, style::END, "Longhand End", "Standard", "", &centered);
    paragraph(
        &mut xml,
        style::SCENE_BREAK,
        "Scene Break",
        "Standard",
        &format!(r#" style:next-style-name="{}""#, style::BODY),
        &format!(r#"{centered} fo:keep-with-next="always""#),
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
        write!(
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
        ).ok();
    }
    let right_tab = format!(
        r#"<style:tab-stops><style:tab-stop style:position="{}" style:type="right"/></style:tab-stops>"#,
        inches(smf::text_width(options.page))
    );
    write!(
        xml,
        r#"<style:style style:name="{}" style:display-name="Cover" style:family="paragraph" style:parent-style-name="Standard"><style:paragraph-properties {no_indent} {single}>{right_tab}</style:paragraph-properties></style:style>"#,
        style::COVER
    ).ok();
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
    write!(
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
    ).ok();
    write!(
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
    ).ok();
    xml
}
