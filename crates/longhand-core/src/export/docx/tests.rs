//! Tests for the DOCX writer.
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use super::*;
use crate::export::ManuscriptFont;
use crate::export::PageSize;
use crate::export::smf::{sample_book, sample_book_in_parts, sample_options};

/// The package's parts, by name.
fn unzip(bytes: &[u8]) -> BTreeMap<String, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut parts = BTreeMap::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        if file.is_dir() {
            continue;
        }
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

/// An attribute by local name (`w:val` → `val`).
fn attr<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes().find(|a| a.name() == name).map(|a| a.value())
}

/// A paragraph's text: `w:t`, tabs as `\t`, breaks as `\n`, a footnote
/// reference as `[^n]`.
fn text(p: roxmltree::Node) -> String {
    let mut out = String::new();
    for n in p.descendants() {
        match n.tag_name().name() {
            "t" => out.push_str(n.text().unwrap_or("")),
            "tab" if n.parent().is_some_and(|p| p.tag_name().name() == "r") => out.push('\t'),
            "br" => out.push('\n'),
            "footnoteReference" => out.push_str(&format!("[^{}]", attr(n, "id").unwrap())),
            _ => {}
        }
    }
    out
}

fn style(p: roxmltree::Node) -> String {
    named(p, "pStyle").first().and_then(|s| attr(*s, "val")).unwrap_or("").to_owned()
}

/// The body's paragraphs as (style, text), the section breaks' empty
/// paragraphs left out.
fn paragraphs(document: &str) -> Vec<(String, String)> {
    let doc = parse(document);
    let body = named(doc.root(), "body")[0];
    body.children()
        .filter(|n| n.tag_name().name() == "p" && named(*n, "sectPr").is_empty())
        .map(|p| (style(p), text(p)))
        .collect()
}

#[test]
fn every_part_is_well_formed_xml() {
    let parts = sample();
    for name in ["[Content_Types].xml", "word/document.xml", "word/styles.xml", "word/header1.xml"] {
        assert!(parts.contains_key(name), "{name} missing: {:?}", parts.keys());
    }
    for (name, xml) in &parts {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            roxmltree::Document::parse(xml).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}

#[test]
fn cover_section_has_no_header_and_the_manuscript_counts_from_one() {
    let parts = sample();
    let doc = parse(&parts["word/document.xml"]);
    let sections = named(doc.root(), "sectPr");
    assert_eq!(sections.len(), 2);
    let (cover, manuscript) = (sections[0], sections[1]);
    assert!(named(cover, "headerReference").is_empty());
    let head = named(manuscript, "headerReference");
    assert_eq!(head.len(), 1);
    assert_eq!(attr(head[0], "type"), Some("default"));
    assert_eq!(attr(named(manuscript, "pgNumType")[0], "start"), Some("1"));
    // The cover's section ends with the cover: the last paragraph before its
    // break is the byline.
    let body = named(doc.root(), "body")[0];
    let before_break: Vec<_> = body.children().take_while(|n| named(*n, "sectPr").is_empty()).collect();
    assert_eq!(text(*before_break.last().unwrap()), "by M. K. Hale");
}

#[test]
fn running_head_has_surname_title_and_a_page_field() {
    let parts = sample();
    let header = parse(&parts["word/header1.xml"]);
    let p = named(header.root(), "p")[0];
    assert_eq!(style(p), "Header");
    assert!(text(p).starts_with("Hale / THE HARBOUR & THE SEA / "), "{}", text(p));
    let instr: Vec<_> = named(p, "instrText").iter().map(|n| n.text().unwrap_or("").trim().to_owned()).collect();
    assert_eq!(instr, ["PAGE"]);
    let chars: Vec<_> = named(p, "fldChar").iter().map(|n| attr(*n, "fldCharType").unwrap()).collect();
    assert_eq!(chars, ["begin", "separate", "end"]);
    let styles = parse(&parts["word/styles.xml"]);
    let header_style =
        named(styles.root(), "style").into_iter().find(|s| attr(*s, "styleId") == Some("Header")).unwrap();
    assert_eq!(attr(named(header_style, "jc")[0], "val"), Some("right"));
}

#[test]
fn page_type_and_spacing_follow_the_options() {
    let parts = sample();
    let doc = parse(&parts["word/document.xml"]);
    for section in named(doc.root(), "sectPr") {
        let size = named(section, "pgSz")[0];
        assert_eq!((attr(size, "w"), attr(size, "h")), (Some("12240"), Some("15840")));
        let margin = named(section, "pgMar")[0];
        for side in ["top", "bottom", "left", "right"] {
            assert_eq!(attr(margin, side), Some("1440"), "{side}");
        }
    }
    let styles = parse(&parts["word/styles.xml"]);
    let defaults = named(styles.root(), "docDefaults")[0];
    assert_eq!(attr(named(defaults, "rFonts")[0], "ascii"), Some("Times New Roman"));
    assert_eq!(attr(named(defaults, "sz")[0], "val"), Some("24"));
    let spacing = named(defaults, "spacing")[0];
    assert_eq!((attr(spacing, "line"), attr(spacing, "after")), (Some("480"), Some("0")));
    assert_eq!(attr(named(defaults, "lang")[0], "val"), Some("en-GB"));

    let options = ManuscriptOptions { page: PageSize::A4, font: ManuscriptFont::Courier, ..sample_options() };
    let parts = export(&sample_book(), &options);
    let doc = parse(&parts["word/document.xml"]);
    let size = named(doc.root(), "pgSz")[0];
    assert_eq!((attr(size, "w"), attr(size, "h")), (Some("11906"), Some("16838")));
    let styles = parse(&parts["word/styles.xml"]);
    assert_eq!(attr(named(styles.root(), "rFonts")[0], "ascii"), Some("Courier New"));
}

#[test]
fn cover_has_contact_block_word_count_title_and_byline() {
    let parts = sample();
    let paras = paragraphs(&parts["word/document.xml"]);
    assert_eq!(
        &paras[..6],
        [
            ("LonghandCover".into(), "Mara Kestrel Hale\tabout 84,000 words".into()),
            ("LonghandCover".into(), "12 Quay Street".into()),
            ("LonghandCover".into(), "Portwen, PW1 2AB".into()),
            ("LonghandCover".into(), "mara@example.com".into()),
            ("LonghandCoverTitle".into(), "The Harbour & the Sea".into()),
            ("LonghandCoverTitle".into(), "by M. K. Hale".into()),
        ]
    );
    let doc = parse(&parts["word/document.xml"]);
    let first = named(doc.root(), "p")[0];
    let tab = named(named(first, "tabs")[0], "tab")[0];
    assert_eq!((attr(tab, "val"), attr(tab, "pos")), (Some("right"), Some("9360")));
    let title = named(doc.root(), "p")[4];
    let drop: i32 = attr(named(title, "spacing")[0], "before").unwrap().parse().unwrap();
    assert!(drop > 4000, "the title sits about halfway down: {drop}");
}

#[test]
fn cover_without_contact_has_the_word_count_and_byline() {
    let mut book = sample_book();
    book.chapters.truncate(1);
    book.chapters[0].scenes.truncate(1);
    book.chapters[0].scenes[0].words = 7_349;
    let parts = export(&book, &ManuscriptOptions::default());
    let paras = paragraphs(&parts["word/document.xml"]);
    assert_eq!(paras[0], ("LonghandCover".into(), "\tabout 7,300 words".into()));
    assert_eq!(paras[1].1, "The Harbour & the Sea");
    assert_eq!(paras[2].1, "by M. K. Hale");
}

#[test]
fn body_paragraphs_have_their_styles() {
    let parts = sample();
    let paras = paragraphs(&parts["word/document.xml"]);
    let body: Vec<(&str, &str)> = paras[6..].iter().map(|(s, t)| (s.as_str(), t.as_str())).collect();
    assert_eq!(
        body,
        [
            ("Heading1", "Chapter One"),
            ("Quote", "The sea remembers everything."),
            ("Quote", "Nested, as a letter in a letter."),
            ("Body", "Mara walked to the harbour at dawn[^1]."),
            ("Body", "Fish & chips < \"lobster\" > 'crab' loud and slanted."),
            ("SceneBreak", "#"),
            ("Body", "The Gull was closed.\nSecond line  with two spaces."),
            ("SceneHeading", "Tuesday"),
            ("Body", "After the heading.<kbd>x</kbd>"),
            ("Body", "Indented, after a paragraph."),
            ("SceneBreak", "#"),
            ("Centered", "A centered line"),
            ("RawText", "- a list\n- of things"),
            ("Body", "Second scene[^2]."),
            ("Heading1", "Chapter <Two>"),
            ("Body", "Chapter two begins."),
            ("LonghandEnd", "END"),
        ]
    );
}

#[test]
fn styles_set_indents_centering_and_chapter_openings() {
    let parts = sample();
    let styles = parse(&parts["word/styles.xml"]);
    let find = |id: &str| named(styles.root(), "style").into_iter().find(|s| attr(*s, "styleId") == Some(id)).unwrap();
    assert_eq!(attr(named(find("Body"), "ind")[0], "firstLine"), Some("720"));
    let quote = named(find("Quote"), "ind")[0];
    assert_eq!((attr(quote, "left"), attr(quote, "right")), (Some("720"), Some("720")));
    for id in ["Heading1", "Centered", "SceneBreak", "SceneHeading", "SceneSubheading", "LonghandCoverTitle"] {
        assert_eq!(attr(named(find(id), "jc")[0], "val"), Some("center"), "{id}");
    }
    let chapter = find("Heading1");
    assert_eq!(attr(named(chapter, "spacing")[0], "before"), Some("3840"));
    assert_eq!(attr(named(chapter, "outlineLvl")[0], "val"), Some("0"));
    // Headings inside scenes are centered paragraphs, not Word headings.
    for id in ["SceneHeading", "SceneSubheading"] {
        assert!(named(find(id), "outlineLvl").is_empty(), "{id}");
    }
    assert!(!named(find("SceneHeading"), "b").is_empty() && named(find("SceneHeading"), "i").is_empty());
    assert!(!named(find("SceneSubheading"), "i").is_empty() && named(find("SceneSubheading"), "b").is_empty());
    assert!(!named(find("SmallCaps"), "smallCaps").is_empty());
    assert_eq!(attr(named(find("FootnoteReference"), "vertAlign")[0], "val"), Some("superscript"));
}

#[test]
fn chapters_after_the_first_start_a_new_page() {
    let parts = sample();
    let doc = parse(&parts["word/document.xml"]);
    let titles: Vec<_> = named(doc.root(), "p").into_iter().filter(|p| style(*p) == "Heading1").collect();
    assert_eq!(titles.len(), 2);
    // The first follows the cover's section break, a new page already.
    assert!(named(titles[0], "pageBreakBefore").is_empty());
    assert_eq!(named(titles[1], "pageBreakBefore").len(), 1);
}

#[test]
fn quotes_indent_by_depth_on_both_sides_and_indent_every_first_line() {
    let parts = sample();
    let doc = parse(&parts["word/document.xml"]);
    let quotes: Vec<_> = named(doc.root(), "p").into_iter().filter(|p| style(*p) == "Quote").collect();
    let ind = |p: roxmltree::Node| {
        let i = named(p, "ind")[0];
        ["left", "right", "firstLine"].map(|k| attr(i, k).unwrap().to_owned())
    };
    assert_eq!(ind(quotes[0]), ["720", "720", "720"]);
    assert_eq!(ind(quotes[1]), ["1440", "1440", "720"]);

    let mut book = sample_book();
    let Block::Quote(blocks) = &mut book.chapters[0].scenes[0].blocks[0] else { panic!() };
    blocks.insert(1, Block::Paragraph(vec![Inline::Text("A second paragraph.".into())]));
    let parts = export(&book, &sample_options());
    let doc = parse(&parts["word/document.xml"]);
    let second = named(doc.root(), "p").into_iter().find(|p| text(*p) == "A second paragraph.").unwrap();
    assert_eq!(attr(named(second, "ind")[0], "firstLine"), Some("720"));
}

#[test]
fn inline_formatting_is_real_formatting() {
    let parts = sample();
    let doc = parse(&parts["word/document.xml"]);
    let run = |t: &str| {
        named(doc.root(), "r").into_iter().find(|r| named(*r, "t").iter().any(|n| n.text() == Some(t))).unwrap()
    };
    let has = |r: roxmltree::Node, name: &str| !named(r, name).is_empty();
    assert!(has(run("harbour"), "i") && !has(run("harbour"), "b"));
    assert!(has(run(" loud"), "b") && !has(run(" loud"), "i"));
    assert!(has(run(" and slanted"), "b") && has(run(" and slanted"), "i"));
    let caps = run("The Gull");
    assert_eq!(attr(named(caps, "rStyle")[0], "val"), Some("SmallCaps"));
    let breaks = named(doc.root(), "br");
    assert!(breaks.iter().all(|b| attr(*b, "type") == Some("textWrapping")));
    assert_eq!(breaks.len(), 2, "the line break and the raw block's");
}

#[test]
fn footnotes_are_word_footnotes() {
    let parts = sample();
    let doc = parse(&parts["word/document.xml"]);
    let refs: Vec<_> = named(doc.root(), "footnoteReference").iter().map(|n| attr(*n, "id").unwrap()).collect();
    assert_eq!(refs, ["1", "2"]);
    assert!(parts["word/_rels/document.xml.rels"].contains("relationships/footnotes"));
    assert!(parts["[Content_Types].xml"].contains("/word/footnotes.xml"));

    let notes = parse(&parts["word/footnotes.xml"]);
    let notes: Vec<_> = named(notes.root(), "footnote");
    assert_eq!(notes.len(), 2);
    assert_eq!(attr(notes[0], "id"), Some("1"));
    let p = named(notes[0], "p")[0];
    assert_eq!(style(p), "FootnoteText");
    assert_eq!(text(p), " Low tide, probably");
    assert_eq!(text(named(notes[1], "p")[0]), " A second note & more.");
    // Each note starts with its number, a footnoteRef run in the reference
    // style.
    for note in notes {
        assert_eq!(named(note, "footnoteRef").len(), 1, "the note starts with its number");
        let first = named(note, "r")[0];
        assert_eq!(named(first, "footnoteRef").len(), 1);
        assert_eq!(attr(named(first, "rStyle")[0], "val"), Some("FootnoteReference"));
    }
}

#[test]
fn a_missing_note_stays_visible_and_notes_in_notes_are_dropped() {
    let mut book = sample_book();
    book.chapters[1].scenes[0].blocks = vec![Block::Paragraph(vec![Inline::Text("Lost".into()), Inline::Note(9)])];
    book.notes[1].blocks = vec![Block::Paragraph(vec![Inline::Text("Deep".into()), Inline::Note(1)])];
    let parts = export(&book, &sample_options());
    let paras = paragraphs(&parts["word/document.xml"]);
    assert!(paras.iter().any(|(_, t)| t == "Lost[9]"));
    let notes = parse(&parts["word/footnotes.xml"]);
    assert_eq!(text(named(notes.root(), "footnote")[1]), " Deep");
}

#[test]
fn core_properties_have_title_author_and_language() {
    let parts = sample();
    let core = parse(&parts["docProps/core.xml"]);
    let get = |name: &str| named(core.root(), name)[0].text().unwrap_or("").to_owned();
    assert_eq!(get("title"), "The Harbour & the Sea");
    assert_eq!(get("creator"), "M. K. Hale");
    assert_eq!(get("language"), "en-GB");
    assert_eq!(get("lastModifiedBy"), "M. K. Hale");
    // Dated now, not docx-rs's 1970 placeholder.
    assert!(!get("created").starts_with("1970") && get("created").ends_with('Z'), "{}", get("created"));
    assert_eq!(get("created"), get("modified"));
}

#[test]
fn text_is_escaped_and_control_characters_dropped() {
    let mut book = sample_book();
    book.title = "Tom & Jerry's \"<Story>\"".into();
    book.chapters[0].title = "A\u{1}B & <C>".into();
    let parts = export(&book, &sample_options());
    let paras = paragraphs(&parts["word/document.xml"]);
    assert!(paras.iter().any(|(s, t)| s == "LonghandCoverTitle" && t == "Tom & Jerry's \"<Story>\""));
    assert!(paras.iter().any(|(s, t)| s == "Heading1" && t == "AB & <C>"));
    let core = parse(&parts["docProps/core.xml"]);
    assert_eq!(named(core.root(), "title")[0].text(), Some("Tom & Jerry's \"<Story>\""));
    let header = parse(&parts["word/header1.xml"]);
    assert!(text(named(header.root(), "p")[0]).starts_with("Hale / TOM & JERRY'S \"<STORY>\" / "));
}

#[test]
fn an_empty_book_is_a_cover_and_end() {
    let book = Book {
        id: uuid::Uuid::nil(),
        title: String::new(),
        author: String::new(),
        byline: String::new(),
        language: "en-US".into(),
        scene_break: "* * *".into(),
        divisions: Vec::new(),
        navigation: Default::default(),
        chapters: Vec::new(),
        notes: Vec::new(),
        assets: BTreeMap::new(),
        missing_assets: Vec::new(),
    };
    let parts = export(&book, &ManuscriptOptions::default());
    let paras = paragraphs(&parts["word/document.xml"]);
    assert_eq!(paras[0].1, "\tabout 100 words");
    assert_eq!(paras.last().unwrap(), &("LonghandEnd".to_owned(), "END".to_owned()));
    let header = parse(&parts["word/header1.xml"]);
    assert_eq!(text(named(header.root(), "p")[0]), "1");
}

#[test]
fn deeper_scene_headings_are_italic_paragraphs() {
    let mut book = sample_book();
    book.chapters[1].scenes[0].blocks = vec![
        Block::Heading { level: 3, content: vec![Inline::Text("Three".into())] },
        Block::Heading { level: 6, content: vec![Inline::Text("Six".into())] },
    ];
    let parts = export(&book, &sample_options());
    let paras = paragraphs(&parts["word/document.xml"]);
    assert!(paras.contains(&("SceneSubheading".into(), "Three".into())));
    assert!(paras.contains(&("SceneSubheading".into(), "Six".into())));
}

#[test]
fn parts_are_headings_above_the_chapters_on_pages_of_their_own() {
    let parts = export(&sample_book_in_parts(), &sample_options());
    let doc = parse(&parts["word/document.xml"]);
    let titles: Vec<_> =
        named(doc.root(), "p").into_iter().filter(|p| style(*p).starts_with("Heading")).collect();
    let shown: Vec<_> =
        titles.iter().map(|p| (style(*p), text(*p), named(*p, "pageBreakBefore").len())).collect();
    let expected = [
        ("Heading3", "Chapter One", 0),
        ("Heading1", "Book One", 1),
        ("Heading2", "Part <One>", 1),
        ("Heading3", "Chapter <Two>", 1),
    ];
    assert_eq!(shown, expected.map(|(style, text, breaks)| (style.to_owned(), text.to_owned(), breaks)));
    let styles = parse(&parts["word/styles.xml"]);
    let find = |id: &str| named(styles.root(), "style").into_iter().find(|s| attr(*s, "styleId") == Some(id)).unwrap();
    for (id, outline, before) in [("Heading1", "0", "6480"), ("Heading2", "1", "6480"), ("Heading3", "2", "3840")] {
        assert_eq!(attr(named(find(id), "outlineLvl")[0], "val"), Some(outline), "{id}");
        assert_eq!(attr(named(find(id), "spacing")[0], "before"), Some(before), "{id}");
        assert_eq!(attr(named(find(id), "jc")[0], "val"), Some("center"), "{id}");
    }
}
