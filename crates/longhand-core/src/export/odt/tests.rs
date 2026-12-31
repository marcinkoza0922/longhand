//! Tests for the ODT writer.
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use super::styles::language_attributes;
use super::*;
use crate::export::{ManuscriptFont, PageSize};
use crate::export::smf::{sample_book, sample_book_in_parts, sample_options};
use crate::manuscript::{Block, Inline};

const PARTS: [&str; 6] = ["mimetype", "META-INF/manifest.xml", "meta.xml", "settings.xml", "styles.xml", "content.xml"];

/// The package's parts, by name.
fn unzip(bytes: &[u8]) -> BTreeMap<String, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut parts = BTreeMap::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        parts.insert(file.name().unwrap().into_owned(), text);
    }
    parts
}

fn export(book: &Book, options: &ManuscriptOptions) -> BTreeMap<String, String> {
    unzip(&write(book, options).unwrap())
}

fn sample() -> BTreeMap<String, String> {
    export(&sample_book(), &sample_options())
}

fn parse(xml: &str) -> roxmltree::Document<'_> {
    roxmltree::Document::parse(xml).unwrap_or_else(|e| panic!("{e}: {xml}"))
}

fn named<'a, 'i>(node: roxmltree::Node<'a, 'i>, name: &str) -> Vec<roxmltree::Node<'a, 'i>> {
    node.descendants().filter(|n| n.tag_name().name() == name).collect()
}

/// An attribute by local name (`style:name` → `name`).
fn attr<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes().find(|a| a.name() == name).map(|a| a.value())
}

/// A paragraph's text as ODF means it: `text:s` as spaces, tabs as `\t`,
/// line breaks as `\n`, a footnote as `[^n]`.
fn text(node: roxmltree::Node) -> String {
    let mut out = String::new();
    for child in node.children() {
        if child.is_text() {
            out.push_str(child.text().unwrap_or(""));
            continue;
        }
        match child.tag_name().name() {
            "s" => out.push_str(&" ".repeat(attr(child, "c").map_or(1, |c| c.parse().unwrap()))),
            "tab" => out.push('\t'),
            "line-break" => out.push('\n'),
            "note" => out.push_str(&format!("[^{}]", named(child, "note-citation")[0].text().unwrap())),
            _ => out.push_str(&text(child)),
        }
    }
    out
}

/// The automatic styles of `content.xml`, by name.
fn automatic<'a, 'i>(doc: &'a roxmltree::Document<'i>) -> BTreeMap<&'a str, roxmltree::Node<'a, 'i>> {
    let styles = named(doc.root(), "automatic-styles")[0];
    named(styles, "style").into_iter().map(|s| (attr(s, "name").unwrap(), s)).collect()
}

/// A paragraph's named style: its own, or its automatic style's parent.
fn base_style(doc: &roxmltree::Document, p: roxmltree::Node) -> String {
    let name = attr(p, "style-name").unwrap();
    match automatic(doc).get(name) {
        Some(style) => attr(*style, "parent-style-name").unwrap().to_owned(),
        None => name.to_owned(),
    }
}

/// The text's paragraphs and headings (not the notes') as (named style,
/// text).
fn paragraphs(content: &str) -> Vec<(String, String)> {
    let doc = parse(content);
    let body = named(doc.root(), "text")[0];
    body.children().filter(|n| n.is_element()).map(|p| (base_style(&doc, p), text(p))).collect()
}

/// A named style's paragraph or text properties, in `styles.xml`.
fn properties<'a>(doc: &'a roxmltree::Document, name: &str, kind: &str) -> roxmltree::Node<'a, 'a> {
    let style = named(doc.root(), "style").into_iter().find(|s| attr(*s, "name") == Some(name)).unwrap();
    named(style, kind)[0]
}

#[test]
fn mimetype_comes_first_stored_with_no_extra_field() {
    let bytes = write(&sample_book(), &sample_options()).unwrap();
    // The local file header: signature, …, method at 8, name length at 26,
    // extra length at 28, then the name and the data.
    assert_eq!(&bytes[..4], b"PK\x03\x04");
    assert_eq!(u16::from_le_bytes([bytes[8], bytes[9]]), 0, "stored");
    assert_eq!(u16::from_le_bytes([bytes[26], bytes[27]]), 8);
    assert_eq!(u16::from_le_bytes([bytes[28], bytes[29]]), 0, "no extra field");
    assert_eq!(&bytes[30..38], b"mimetype");
    assert_eq!(&bytes[38..38 + MIME_TYPE.len()], MIME_TYPE.as_bytes());

    let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let names: Vec<String> = (0..archive.len()).map(|i| archive.by_index(i).unwrap().name().unwrap().into_owned()).collect();
    assert_eq!(names, PARTS);
    assert_eq!(archive.by_index(0).unwrap().compression(), CompressionMethod::Stored);
    assert_eq!(archive.by_name("content.xml").unwrap().compression(), CompressionMethod::Deflated);
}

#[test]
fn every_part_is_well_formed_and_in_the_manifest() {
    let parts = sample();
    for (name, xml) in &parts {
        if name.ends_with(".xml") {
            roxmltree::Document::parse(xml).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
    let manifest = parse(&parts["META-INF/manifest.xml"]);
    let entries: BTreeMap<&str, &str> = named(manifest.root(), "file-entry")
        .into_iter()
        .map(|e| (attr(e, "full-path").unwrap(), attr(e, "media-type").unwrap()))
        .collect();
    assert_eq!(entries["/"], MIME_TYPE);
    for part in &PARTS[2..] {
        assert_eq!(entries[part], "text/xml", "{part}");
    }
}

#[test]
fn meta_has_title_author_language_and_word_count() {
    let parts = sample();
    let meta = parse(&parts["meta.xml"]);
    let get = |name: &str| named(meta.root(), name)[0].text().unwrap_or("").to_owned();
    assert_eq!(get("title"), "The Harbour & the Sea");
    assert_eq!(get("creator"), "M. K. Hale");
    assert_eq!(get("language"), "en-GB");
    assert_eq!(attr(named(meta.root(), "document-statistic")[0], "word-count"), Some("84214"));
}

#[test]
fn the_cover_master_has_no_header_and_the_standard_one_a_page_number() {
    let parts = sample();
    let styles = parse(&parts["styles.xml"]);
    let masters: BTreeMap<&str, roxmltree::Node> =
        named(styles.root(), "master-page").into_iter().map(|m| (attr(m, "name").unwrap(), m)).collect();
    assert!(named(masters["First_20_Page"], "header").is_empty());
    assert_eq!(attr(masters["First_20_Page"], "next-style-name"), Some("Standard"));
    let header = named(masters["Standard"], "header")[0];
    let p = named(header, "p")[0];
    assert_eq!(attr(p, "style-name"), Some("Header"));
    assert_eq!(text(p), "Hale / THE HARBOUR & THE SEA / 1");
    assert_eq!(attr(named(p, "page-number")[0], "select-page"), Some("current"));
    assert_eq!(attr(properties(&styles, "Header", "paragraph-properties"), "text-align"), Some("end"));

    // The cover's first paragraph starts the First Page master; the
    // manuscript's first starts Standard, numbered from 1.
    let content = parse(&parts["content.xml"]);
    let auto = automatic(&content);
    let body = named(content.root(), "text")[0];
    let blocks: Vec<_> = body.children().filter(|n| n.is_element()).collect();
    let cover = auto[attr(blocks[0], "style-name").unwrap()];
    assert_eq!(attr(cover, "master-page-name"), Some("First_20_Page"));
    let start = blocks.iter().find(|b| b.tag_name().name() == "h").unwrap();
    let start = auto[attr(*start, "style-name").unwrap()];
    assert_eq!(attr(start, "master-page-name"), Some("Standard"));
    assert_eq!(attr(start, "parent-style-name"), Some("Heading_20_1"));
    assert_eq!(attr(named(start, "paragraph-properties")[0], "page-number"), Some("1"));
    let masters_used = auto.values().filter(|s| attr(**s, "master-page-name").is_some()).count();
    assert_eq!(masters_used, 2);
}

#[test]
fn page_layouts_follow_the_options() {
    let parts = sample();
    let styles = parse(&parts["styles.xml"]);
    let layouts: BTreeMap<&str, roxmltree::Node> =
        named(styles.root(), "page-layout").into_iter().map(|m| (attr(m, "name").unwrap(), m)).collect();
    for (name, top) in [("pm_cover", "1in"), ("pm_body", "0.5in")] {
        let props = named(layouts[name], "page-layout-properties")[0];
        assert_eq!((attr(props, "page-width"), attr(props, "page-height")), (Some("8.5in"), Some("11in")));
        assert_eq!(attr(props, "margin-top"), Some(top), "{name}");
        for side in ["margin-bottom", "margin-left", "margin-right"] {
            assert_eq!(attr(props, side), Some("1in"), "{name} {side}");
        }
    }
    assert!(named(layouts["pm_cover"], "header-style").is_empty());
    let header = named(layouts["pm_body"], "header-footer-properties")[0];
    assert_eq!((attr(header, "min-height"), attr(header, "margin-bottom")), (Some("0.25in"), Some("0.25in")));

    let defaults = named(styles.root(), "default-style")[0];
    let text_props = named(defaults, "text-properties")[0];
    assert_eq!(attr(text_props, "font-name"), Some("Times New Roman"));
    assert_eq!(attr(text_props, "font-size"), Some("12pt"));
    assert_eq!((attr(text_props, "language"), attr(text_props, "country")), (Some("en"), Some("GB")));
    let para_props = named(defaults, "paragraph-properties")[0];
    assert_eq!(attr(para_props, "line-height"), Some("200%"));
    assert_eq!(attr(para_props, "margin-bottom"), Some("0in"));

    let options = ManuscriptOptions { page: PageSize::A4, font: ManuscriptFont::Courier, ..sample_options() };
    let parts = export(&sample_book(), &options);
    let styles = parse(&parts["styles.xml"]);
    let props = named(styles.root(), "page-layout-properties")[0];
    assert_eq!((attr(props, "page-width"), attr(props, "page-height")), (Some("8.2681in"), Some("11.6931in")));
    assert_eq!(attr(named(styles.root(), "font-face")[0], "name"), Some("Courier New"));
    assert_eq!(
        attr(named(named(styles.root(), "default-style")[0], "text-properties")[0], "font-name"),
        Some("Courier New")
    );
}

#[test]
fn named_styles_set_indents_centering_and_chapter_openings() {
    let parts = sample();
    let styles = parse(&parts["styles.xml"]);
    let para = |name: &str, key: &str| attr(properties(&styles, name, "paragraph-properties"), key).map(str::to_owned);
    assert_eq!(para("Body", "text-indent").as_deref(), Some("0.5in"));
    assert_eq!(para("Quote", "text-indent").as_deref(), Some("0.5in"));
    assert_eq!(para("Quote", "margin-left").as_deref(), Some("0.5in"));
    assert_eq!(para("Quote", "margin-right").as_deref(), Some("0.5in"));
    for name in
        ["Heading_20_1", "Centered", "Scene_20_Break", "Scene_20_Heading", "Scene_20_Subheading", "LonghandCoverTitle"]
    {
        assert_eq!(para(name, "text-align").as_deref(), Some("center"), "{name}");
    }
    assert_eq!(para("Heading_20_1", "break-before").as_deref(), Some("page"));
    assert_eq!(para("Heading_20_1", "margin-top").as_deref(), Some("2.6667in"));
    assert_eq!(para("Footnote", "line-height").as_deref(), Some("100%"));
    let tab = named(properties(&styles, "LonghandCover", "paragraph-properties"), "tab-stop")[0];
    assert_eq!((attr(tab, "position"), attr(tab, "type")), (Some("6.5in"), Some("right")));
    let notes = named(styles.root(), "notes-configuration")[0];
    assert_eq!(attr(notes, "note-class"), Some("footnote"));
    assert_eq!(attr(properties(&styles, "Footnote_20_anchor", "text-properties"), "text-position"), Some("super 58%"));
    // The settings make LibreOffice keep a chapter's space at the page top.
    assert!(parts["settings.xml"].contains(r#"config:name="AddParaTableSpacingAtStart""#));
}

#[test]
fn content_has_the_cover_and_every_paragraph_in_its_style() {
    let parts = sample();
    let paras = paragraphs(&parts["content.xml"]);
    let paras: Vec<(&str, &str)> = paras.iter().map(|(s, t)| (s.as_str(), t.as_str())).collect();
    assert_eq!(
        paras,
        [
            ("LonghandCover", "Mara Kestrel Hale\tabout 84,000 words"),
            ("LonghandCover", "12 Quay Street"),
            ("LonghandCover", "Portwen, PW1 2AB"),
            ("LonghandCover", "mara@example.com"),
            ("LonghandCoverTitle", "The Harbour & the Sea"),
            ("LonghandCoverTitle", "by M. K. Hale"),
            ("Heading_20_1", "Chapter One"),
            ("Quote", "The sea remembers everything."),
            ("Quote", "Nested, as a letter in a letter."),
            ("Body", "Mara walked to the harbour at dawn[^1]."),
            ("Body", "Fish & chips < \"lobster\" > 'crab' loud and slanted."),
            ("Scene_20_Break", "#"),
            ("Body", "The Gull was closed.\nSecond line  with two spaces."),
            ("Scene_20_Heading", "Tuesday"),
            ("Body", "After the heading.<kbd>x</kbd>"),
            ("Body", "Indented, after a paragraph."),
            ("Scene_20_Break", "#"),
            ("Centered", "A centered line"),
            ("Raw_20_Text", "- a list\n- of things"),
            ("Body", "Second scene[^2]."),
            ("Heading_20_1", "Chapter <Two>"),
            ("Body", "Chapter two begins."),
            ("LonghandEnd", "END"),
        ]
    );
    let content = parse(&parts["content.xml"]);
    let headings: Vec<_> = named(content.root(), "h")
        .into_iter()
        .map(|h| (text(h), attr(h, "outline-level").unwrap().to_owned()))
        .collect();
    assert_eq!(
        headings,
        [("Chapter One".into(), "1".into()), ("Chapter <Two>".into(), "1".into())],
        "headings inside scenes are centered paragraphs, not document headings"
    );
    let styles = parse(&parts["styles.xml"]);
    let font = |name: &str, key: &str| attr(properties(&styles, name, "text-properties"), key).map(str::to_owned);
    assert_eq!(font("Scene_20_Heading", "font-weight").as_deref(), Some("bold"));
    assert_eq!(font("Scene_20_Heading", "font-style"), None);
    assert_eq!(font("Scene_20_Subheading", "font-style").as_deref(), Some("italic"));
    let title = automatic(&content)
        .into_values()
        .find(|s| attr(*s, "parent-style-name") == Some("LonghandCoverTitle"))
        .map(|s| attr(named(s, "paragraph-properties")[0], "margin-top").unwrap().to_owned());
    assert_eq!(title.as_deref(), Some("3.7333in"), "the title sits about halfway down");
}

#[test]
fn quotes_indent_by_depth() {
    let mut book = sample_book();
    let Block::Quote(blocks) = &mut book.chapters[0].scenes[0].blocks[0] else { panic!() };
    blocks.insert(1, Block::Paragraph(vec![Inline::Text("A second paragraph.".into())]));
    let parts = export(&book, &sample_options());
    let content = parse(&parts["content.xml"]);
    let auto = automatic(&content);
    let props = |t: &str| {
        let p = named(content.root(), "p").into_iter().find(|p| text(*p) == t).unwrap();
        let style = named(auto[attr(p, "style-name").unwrap()], "paragraph-properties")[0];
        ["margin-left", "margin-right", "text-indent"].map(|k| attr(style, k).unwrap().to_owned())
    };
    assert_eq!(props("The sea remembers everything."), ["0.5in", "0.5in", "0.5in"]);
    assert_eq!(props("A second paragraph."), ["0.5in", "0.5in", "0.5in"]);
    assert_eq!(props("Nested, as a letter in a letter."), ["1in", "1in", "0.5in"]);
}

#[test]
fn inline_formatting_uses_text_styles() {
    let parts = sample();
    let content = parse(&parts["content.xml"]);
    let auto = automatic(&content);
    let span = |t: &str| {
        let span = named(content.root(), "span").into_iter().find(|s| text(*s) == t).unwrap();
        named(auto[attr(span, "style-name").unwrap()], "text-properties")[0]
    };
    let has = |props: roxmltree::Node, key: &str, value: &str| attr(props, key) == Some(value);
    assert!(has(span("harbour"), "font-style", "italic") && attr(span("harbour"), "font-weight").is_none());
    assert!(has(span(" loud"), "font-weight", "bold") && attr(span(" loud"), "font-style").is_none());
    assert!(has(span(" and slanted"), "font-weight", "bold") && has(span(" and slanted"), "font-style", "italic"));
    assert!(has(span("The Gull"), "font-variant", "small-caps"));
    assert_eq!(named(content.root(), "line-break").len(), 2, "the line break and the raw block's");
}

#[test]
fn footnotes_are_odf_notes() {
    let parts = sample();
    let content = parse(&parts["content.xml"]);
    let notes = named(content.root(), "note");
    assert_eq!(notes.len(), 2);
    assert_eq!(attr(notes[0], "note-class"), Some("footnote"));
    assert_eq!((attr(notes[0], "id"), attr(notes[1], "id")), (Some("ftn1"), Some("ftn2")));
    let body = named(notes[0], "note-body")[0];
    let p = named(body, "p")[0];
    assert_eq!(attr(p, "style-name"), Some("Footnote"));
    assert_eq!(text(p), "Low tide, probably");
    assert_eq!(text(named(notes[1], "note-body")[0]), "A second note & more.");
}

#[test]
fn missing_notes_stay_visible_and_notes_in_notes_are_dropped() {
    let mut book = sample_book();
    book.chapters[1].scenes[0].blocks = vec![Block::Paragraph(vec![Inline::Text("Lost".into()), Inline::Note(9)])];
    book.notes[1].blocks = vec![Block::Paragraph(vec![Inline::Text("Deep".into()), Inline::Note(1)])];
    let parts = export(&book, &sample_options());
    let paras = paragraphs(&parts["content.xml"]);
    assert!(paras.iter().any(|(_, t)| t == "Lost[9]"));
    let content = parse(&parts["content.xml"]);
    assert_eq!(text(named(named(content.root(), "note")[1], "note-body")[0]), "Deep");
}

#[test]
fn text_is_escaped_and_white_space_kept() {
    let mut book = sample_book();
    book.title = "Tom & Jerry's \"<Story>\"".into();
    book.chapters[0].title = "A\u{1}B & <C>".into();
    book.chapters[1].scenes[0].blocks =
        vec![Block::Paragraph(vec![Inline::Text("  two leading,\ttab,   three ".into()), Inline::Raw("a\nb".into())])];
    let parts = export(&book, &sample_options());
    let paras = paragraphs(&parts["content.xml"]);
    assert!(paras.iter().any(|(s, t)| s == "LonghandCoverTitle" && t == "Tom & Jerry's \"<Story>\""));
    assert!(paras.iter().any(|(s, t)| s == "Heading_20_1" && t == "AB & <C>"));
    // A soft line break in an inline is a space.
    assert!(paras.iter().any(|(_, t)| t == "  two leading,\ttab,   three a b"), "{paras:?}");
    let meta = parse(&parts["meta.xml"]);
    assert_eq!(named(meta.root(), "title")[0].text(), Some("Tom & Jerry's \"<Story>\""));
    let styles = parse(&parts["styles.xml"]);
    assert_eq!(text(named(named(styles.root(), "header")[0], "p")[0]), "Hale / TOM & JERRY'S \"<STORY>\" / 1");
}

#[test]
fn an_empty_book_is_a_cover_and_end() {
    let book = Book {
        id: uuid::Uuid::nil(),
        title: String::new(),
        author: String::new(),
        byline: String::new(),
        language: String::new(),
        scene_break: "* * *".into(),
        divisions: Vec::new(),
        navigation: Default::default(),
        chapters: Vec::new(),
        notes: Vec::new(),
        assets: BTreeMap::new(),
        missing_assets: Vec::new(),
    };
    let parts = export(&book, &ManuscriptOptions::default());
    let content = parse(&parts["content.xml"]);
    let paras = paragraphs(&parts["content.xml"]);
    assert_eq!(paras[0].1, "\tabout 100 words");
    assert_eq!(paras.last().unwrap(), &("LonghandEnd".to_owned(), "END".to_owned()));
    // "END" is the manuscript's first page, so it starts the Standard master.
    let end = named(content.root(), "p").into_iter().last().unwrap();
    assert_eq!(attr(automatic(&content)[attr(end, "style-name").unwrap()], "master-page-name"), Some("Standard"));
    let styles = parse(&parts["styles.xml"]);
    assert_eq!(text(named(named(styles.root(), "header")[0], "p")[0]), "1");
    assert!(!parts["styles.xml"].contains("fo:language"));
}

#[test]
fn language_tags_become_odf_attributes() {
    assert_eq!(language_attributes("en-US"), r#" fo:language="en" fo:country="US""#);
    assert_eq!(language_attributes("sr-Latn-RS"), r#" fo:language="sr" fo:script="Latn" fo:country="RS""#);
    assert_eq!(language_attributes("es-419"), r#" fo:language="es" fo:country="419""#);
    assert_eq!(language_attributes("de"), r#" fo:language="de""#);
    assert_eq!(language_attributes(""), "");
}

#[test]
fn deeper_scene_headings_are_italic_paragraphs() {
    let mut book = sample_book();
    book.chapters[1].scenes[0].blocks = vec![
        Block::Heading { level: 3, content: vec![Inline::Text("Three".into())] },
        Block::Heading { level: 6, content: vec![Inline::Text("Six".into())] },
    ];
    let parts = export(&book, &sample_options());
    let paras = paragraphs(&parts["content.xml"]);
    assert!(paras.contains(&("Scene_20_Subheading".into(), "Three".into())));
    assert!(paras.contains(&("Scene_20_Subheading".into(), "Six".into())));
}

#[test]
fn parts_are_headings_above_the_chapters_on_pages_of_their_own() {
    let parts = export(&sample_book_in_parts(), &sample_options());
    let content = parse(&parts["content.xml"]);
    let headings: Vec<_> = named(content.root(), "h")
        .into_iter()
        .map(|h| (base_style(&content, h), text(h), attr(h, "outline-level").unwrap().to_owned()))
        .collect();
    let expected = [
        ("Heading_20_3", "Chapter One", "3"),
        ("Heading_20_1", "Book One", "1"),
        ("Heading_20_2", "Part <One>", "2"),
        ("Heading_20_3", "Chapter <Two>", "3"),
    ];
    assert_eq!(headings, expected.map(|(style, text, level)| (style.into(), text.into(), level.into())));
    let styles = parse(&parts["styles.xml"]);
    for (name, drop) in [("Heading_20_1", "4.5in"), ("Heading_20_2", "4.5in"), ("Heading_20_3", "2.6667in")] {
        let properties = properties(&styles, name, "paragraph-properties");
        assert_eq!(attr(properties, "margin-top"), Some(drop), "{name}");
        assert_eq!(attr(properties, "break-before"), Some("page"), "{name}");
    }
}
