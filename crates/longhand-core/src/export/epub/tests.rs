//! Tests for the EPUB writer.
use std::collections::{BTreeMap, HashSet};
use std::io::{Cursor, Read as _};

use uuid::Uuid;

use super::*;
use crate::Slug;
use crate::export::EpubOptions;
use crate::manuscript::{Block, Book, Chapter, Inline, Note, Scene};
use crate::scene::SceneStatus;

const OPF_NS: &str = "http://www.idpf.org/2007/opf";
const DC_NS: &str = "http://purl.org/dc/elements/1.1/";
const XHTML_NS: &str = "http://www.w3.org/1999/xhtml";
const OPS_NS: &str = "http://www.idpf.org/2007/ops";
const NCX_NS: &str = "http://www.daisy.org/z3986/2005/ncx/";

fn text(s: &str) -> Inline {
    Inline::Text(s.into())
}

fn para(content: Vec<Inline>) -> Block {
    Block::Paragraph(content)
}

fn scene(id: &str, blocks: Vec<Block>) -> Scene {
    Scene { id: Slug::new(id).unwrap(), title: format!("Scene {id}"), status: SceneStatus::Draft, blocks, words: 10 }
}

/// A book using every block and inline kind, with markup-like text
/// everywhere to check the escaping, and notes in two chapters.
fn sample_book() -> Book {
    let one = Chapter {
        id: Slug::new("arrival").unwrap(),
        title: "Arrival & <Departure>".into(),
        scenes: vec![
            scene(
                "dockside",
                vec![
                    Block::Quote(vec![para(vec![text("All the sea's a stage."), Inline::LineBreak, text("— Anon")])]),
                    para(vec![
                        text("The ship came in"),
                        Inline::Note(1),
                        text(". "),
                        Inline::Emphasis(vec![text("Mara")]),
                        text(" waited, "),
                        Inline::Strong(vec![text("very "), Inline::Emphasis(vec![text("still")])]),
                        text(" & \"quiet\" <here>."),
                    ]),
                    Block::Heading { level: 2, content: vec![text("The Letter")] },
                    para(vec![text("It read: "), Inline::Raw("<b>{raw}</b>".into()), Inline::Note(2)]),
                    Block::SceneBreak,
                    para(vec![text("After the break.")]),
                ],
            ),
            scene(
                "harbour",
                vec![
                    Block::Centered(vec![para(vec![Inline::SmallCaps(vec![text("The End")])])]),
                    Block::Raw("| a | b |\n|---|---|\n| <1> | 2 |".into()),
                    Block::Heading { level: 9, content: vec![text("Too deep")] },
                ],
            ),
            scene("empty", Vec::new()),
        ],
    };
    let two = Chapter {
        id: Slug::new("open-water").unwrap(),
        title: String::new(),
        scenes: vec![scene(
            "at-sea",
            vec![para(vec![text("Out at sea"), Inline::Note(3), text(" again"), Inline::Note(3)])],
        )],
    };
    Book {
        id: Uuid::parse_str("6f1c1a8e-2b7d-4a3c-9e5f-0123456789ab").unwrap(),
        title: "Harbour <Lights> & Co".into(),
        author: "Mira Hale".into(),
        byline: "M. K. Hale".into(),
        language: "en-GB".into(),
        scene_break: "~ ❦ ~".into(),
        chapters: vec![one, two],
        notes: vec![
            Note {
                chapter: 0,
                blocks: vec![para(vec![text("A "), Inline::Emphasis(vec![text("real")]), text(" ship.")])],
            },
            Note {
                chapter: 0,
                blocks: vec![Block::Quote(vec![para(vec![text("Quoted note")])]), para(vec![text("Second <para>.")])],
            },
            Note { chapter: 1, blocks: vec![para(vec![text("Twice referenced"), Inline::Note(1)])] },
        ],
    }
}

fn options() -> EpubOptions {
    EpubOptions { cover: None, modified: Some("2026-12-14T09:30:15.75Z".parse().unwrap()) }
}

/// The entries of a zip, in order.
fn unzip(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut file = archive.by_index(i).unwrap();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            (file.name().to_owned(), data)
        })
        .collect()
}

fn files(bytes: &[u8]) -> BTreeMap<String, String> {
    unzip(bytes)
        .into_iter()
        .filter(|(name, _)| !name.ends_with(".jpg") && !name.ends_with(".png"))
        .map(|(name, data)| (name, String::from_utf8(data).unwrap()))
        .collect()
}

fn parse(text: &str) -> roxmltree::Document<'_> {
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    roxmltree::Document::parse_with_options(text, options).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

fn find<'a, 'i>(doc: &'a roxmltree::Document<'i>, ns: &str, name: &str) -> Vec<roxmltree::Node<'a, 'i>> {
    doc.descendants().filter(|n| n.has_tag_name((ns, name))).collect()
}

fn texts(nodes: &[roxmltree::Node]) -> Vec<String> {
    nodes.iter().map(|n| n.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect::<String>()).collect()
}

fn epub_type<'a>(node: &roxmltree::Node<'a, '_>) -> Option<&'a str> {
    node.attribute((OPS_NS, "type"))
}

#[test]
fn mimetype_comes_first_stored_without_an_extra_field() {
    let bytes = write(&sample_book(), &options()).unwrap();
    // The local file header of the first entry, read raw (OCF 4.3).
    assert_eq!(&bytes[0..4], b"PK\x03\x04");
    let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    assert_eq!(u16_at(8), 0, "stored, not compressed");
    assert_eq!(u16_at(26), 8, "name length");
    assert_eq!(u16_at(28), 0, "no extra field");
    assert_eq!(&bytes[30..38], b"mimetype");
    assert_eq!(&bytes[38..58], b"application/epub+zip");

    let entries = unzip(&bytes);
    assert_eq!(entries[0].0, "mimetype");
    let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    assert_eq!(archive.by_index(0).unwrap().compression(), CompressionMethod::Stored);
    assert_eq!(archive.by_name("OEBPS/chapter-1.xhtml").unwrap().compression(), CompressionMethod::Deflated);
}

#[test]
fn every_xml_file_is_well_formed() {
    let mut book = sample_book();
    book.title = "Bell\u{7} & <tags> 'n' \"quotes\"".into();
    let options = EpubOptions { cover: Some((vec![0xFF, 0xD8, 0xFF, 0xD9], "image/jpeg".into())), ..options() };
    let bytes = write(&book, &options).unwrap();
    let files = files(&bytes);
    let names: Vec<&str> = files.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "META-INF/container.xml",
            "OEBPS/chapter-1.xhtml",
            "OEBPS/chapter-2.xhtml",
            "OEBPS/content.opf",
            "OEBPS/cover.xhtml",
            "OEBPS/nav.xhtml",
            "OEBPS/style.css",
            "OEBPS/title.xhtml",
            "OEBPS/toc.ncx",
            "mimetype",
        ]
    );
    for (name, text) in &files {
        if name.ends_with(".xml") || name.ends_with(".xhtml") || name.ends_with(".opf") || name.ends_with(".ncx") {
            parse(text);
        }
        if name.ends_with(".xhtml") {
            let doc = parse(text);
            let root = doc.root_element();
            assert!(root.has_tag_name((XHTML_NS, "html")), "{name}");
            assert_eq!(root.attribute("lang"), Some("en-GB"), "{name}");
        }
    }
}

#[test]
fn container_points_at_the_package() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    let doc = parse(&files["META-INF/container.xml"]);
    let rootfile = doc.descendants().find(|n| n.has_tag_name("rootfile")).unwrap();
    assert_eq!(rootfile.attribute("full-path"), Some("OEBPS/content.opf"));
    assert_eq!(rootfile.attribute("media-type"), Some("application/oebps-package+xml"));
    assert!(files.contains_key("OEBPS/content.opf"));
}

#[test]
fn package_metadata() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    let doc = parse(&files["OEBPS/content.opf"]);
    let package = doc.root_element();
    assert!(package.has_tag_name((OPF_NS, "package")));
    assert_eq!(package.attribute("version"), Some("3.0"));
    assert_eq!(package.attribute("unique-identifier"), Some("book-id"));

    let identifier = find(&doc, DC_NS, "identifier");
    assert_eq!(identifier.len(), 1);
    assert_eq!(identifier[0].attribute("id"), Some("book-id"));
    assert_eq!(identifier[0].text(), Some("urn:uuid:6f1c1a8e-2b7d-4a3c-9e5f-0123456789ab"));
    assert_eq!(texts(&find(&doc, DC_NS, "title")), ["Harbour <Lights> & Co"]);
    assert_eq!(texts(&find(&doc, DC_NS, "creator")), ["M. K. Hale"]);
    assert_eq!(texts(&find(&doc, DC_NS, "language")), ["en-GB"]);
    let modified: Vec<_> = find(&doc, OPF_NS, "meta")
        .into_iter()
        .filter(|m| m.attribute("property") == Some("dcterms:modified"))
        .collect();
    assert_eq!(texts(&modified), ["2026-12-14T09:30:15Z"]);
}

#[test]
fn modified_defaults_to_now() {
    let files = files(&write(&sample_book(), &EpubOptions::default()).unwrap());
    let doc = parse(&files["OEBPS/content.opf"]);
    let meta = find(&doc, OPF_NS, "meta").into_iter().find(|m| m.attribute("property") == Some("dcterms:modified"));
    let value = meta.unwrap().text().unwrap().to_owned();
    let year = jiff::Timestamp::now().strftime("%Y").to_string();
    assert!(value.starts_with(&year) && value.ends_with('Z') && value.len() == 20, "{value}");
}

#[test]
fn manifest_and_spine() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    let doc = parse(&files["OEBPS/content.opf"]);
    let items = find(&doc, OPF_NS, "item");
    let ids: Vec<&str> = items.iter().map(|i| i.attribute("id").unwrap()).collect();
    assert_eq!(ids, ["nav", "ncx", "style", "title-page", "chapter-1", "chapter-2"]);
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len(), "unique ids");
    for item in &items {
        let href = item.attribute("href").unwrap();
        assert!(files.contains_key(&format!("OEBPS/{href}")), "{href} is in the zip");
    }
    let nav = items.iter().find(|i| i.attribute("id") == Some("nav")).unwrap();
    assert_eq!(nav.attribute("properties"), Some("nav"));
    assert_eq!(nav.attribute("href"), Some("nav.xhtml"));
    let ncx = items.iter().find(|i| i.attribute("id") == Some("ncx")).unwrap();
    assert_eq!(ncx.attribute("media-type"), Some("application/x-dtbncx+xml"));

    let spine = find(&doc, OPF_NS, "spine");
    assert_eq!(spine[0].attribute("toc"), Some("ncx"));
    let order: Vec<&str> = find(&doc, OPF_NS, "itemref").iter().map(|i| i.attribute("idref").unwrap()).collect();
    assert_eq!(order, ["title-page", "chapter-1", "chapter-2"]);
    // No cover: none of its traces.
    assert!(!files.contains_key("OEBPS/cover.xhtml"));
    assert!(!files["OEBPS/content.opf"].contains("cover"));
}

#[test]
fn a_cover_is_an_image_and_the_first_page() {
    let png = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
    let options = EpubOptions { cover: Some((png.clone(), "image/png".into())), ..options() };
    let bytes = write(&sample_book(), &options).unwrap();
    let entries = unzip(&bytes);
    let image = entries.iter().find(|(name, _)| name == "OEBPS/images/cover.png").unwrap();
    assert_eq!(image.1, png);
    let files = files(&bytes);

    let doc = parse(&files["OEBPS/content.opf"]);
    let items = find(&doc, OPF_NS, "item");
    let image = items.iter().find(|i| i.attribute("properties") == Some("cover-image")).unwrap();
    assert_eq!(image.attribute("href"), Some("images/cover.png"));
    assert_eq!(image.attribute("media-type"), Some("image/png"));
    let legacy = find(&doc, OPF_NS, "meta").into_iter().find(|m| m.attribute("name") == Some("cover")).unwrap();
    assert_eq!(legacy.attribute("content"), image.attribute("id"));
    let order: Vec<&str> = find(&doc, OPF_NS, "itemref").iter().map(|i| i.attribute("idref").unwrap()).collect();
    assert_eq!(order, ["cover", "title-page", "chapter-1", "chapter-2"]);
    let cover_item = items.iter().find(|i| i.attribute("id") == Some("cover")).unwrap();
    assert_eq!(cover_item.attribute("href"), Some("cover.xhtml"));

    let cover = parse(&files["OEBPS/cover.xhtml"]);
    let img = find(&cover, XHTML_NS, "img");
    assert_eq!(img[0].attribute("src"), Some("images/cover.png"));
    assert_eq!(img[0].attribute("alt"), Some("Harbour <Lights> & Co"));

    let nav = parse(&files["OEBPS/nav.xhtml"]);
    let landmarks: Vec<_> = find(&nav, XHTML_NS, "a").into_iter().filter_map(|a| epub_type(&a)).collect();
    assert_eq!(landmarks, ["cover", "titlepage", "toc", "bodymatter"]);
}

#[test]
fn navigation_lists_the_chapters() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    let doc = parse(&files["OEBPS/nav.xhtml"]);
    let navs = find(&doc, XHTML_NS, "nav");
    let toc = navs.iter().find(|n| epub_type(n) == Some("toc")).unwrap();
    let links: Vec<_> = toc.descendants().filter(|n| n.has_tag_name((XHTML_NS, "a"))).collect();
    let hrefs: Vec<&str> = links.iter().map(|a| a.attribute("href").unwrap()).collect();
    assert_eq!(hrefs, ["chapter-1.xhtml", "chapter-2.xhtml"]);
    assert_eq!(texts(&links), ["Arrival & <Departure>", "Chapter 2"]);

    let landmarks = navs.iter().find(|n| epub_type(n) == Some("landmarks")).unwrap();
    let kinds: Vec<_> = landmarks.descendants().filter_map(|a| epub_type(&a)).collect();
    assert_eq!(kinds, ["landmarks", "titlepage", "toc", "bodymatter"]);

    let ncx = parse(&files["OEBPS/toc.ncx"]);
    let uid = find(&ncx, NCX_NS, "meta").into_iter().find(|m| m.attribute("name") == Some("dtb:uid")).unwrap();
    assert_eq!(uid.attribute("content"), Some("urn:uuid:6f1c1a8e-2b7d-4a3c-9e5f-0123456789ab"));
    let points = find(&ncx, NCX_NS, "navPoint");
    assert_eq!(texts(&points), ["Arrival & <Departure>", "Chapter 2"]);
    let order: Vec<_> = points.iter().map(|p| p.attribute("playOrder").unwrap()).collect();
    assert_eq!(order, ["1", "2"]);
    let sources: Vec<_> =
        find(&ncx, NCX_NS, "content").iter().map(|c| c.attribute("src").unwrap().to_owned()).collect();
    assert_eq!(sources, ["chapter-1.xhtml", "chapter-2.xhtml"]);
}

#[test]
fn a_book_without_chapters_is_still_valid() {
    let book = Book {
        chapters: Vec::new(),
        notes: Vec::new(),
        title: String::new(),
        language: String::new(),
        ..sample_book()
    };
    let files = files(&write(&book, &options()).unwrap());
    let opf = parse(&files["OEBPS/content.opf"]);
    assert_eq!(texts(&find(&opf, DC_NS, "title")), ["Untitled"]);
    assert_eq!(texts(&find(&opf, DC_NS, "language")), ["und"]);
    let nav = parse(&files["OEBPS/nav.xhtml"]);
    let hrefs: Vec<_> = find(&nav, XHTML_NS, "a").iter().map(|a| a.attribute("href").unwrap().to_owned()).collect();
    assert_eq!(hrefs, ["title.xhtml", "title.xhtml", "nav.xhtml#toc"]);
    let ncx = parse(&files["OEBPS/toc.ncx"]);
    assert_eq!(find(&ncx, NCX_NS, "navPoint").len(), 1);
}

#[test]
fn title_page() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    let doc = parse(&files["OEBPS/title.xhtml"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "h1")), ["Harbour <Lights> & Co"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "p")), ["M. K. Hale"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "title")), ["Harbour <Lights> & Co"]);
}

#[test]
fn chapter_prose() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    let page = &files["OEBPS/chapter-1.xhtml"];
    let doc = parse(page);
    let body = find(&doc, XHTML_NS, "body")[0];
    assert_eq!(epub_type(&body), Some("bodymatter"));
    assert_eq!(texts(&find(&doc, XHTML_NS, "title")), ["Arrival & <Departure>"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "h1")), ["Arrival & <Departure>"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "h2")), ["The Letter"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "h6")), ["Too deep"], "levels are clamped to 6");

    let quote = find(&doc, XHTML_NS, "blockquote");
    let quotes: Vec<String> = texts(&quote).iter().map(|t| t.trim().to_owned()).collect();
    assert_eq!(quotes, ["All the sea's a stage.— Anon", "Quoted note"], "the epigraph, and one in a note");
    assert_eq!(find(&doc, XHTML_NS, "br").len(), 1 + 2, "a line break, and the raw table's two");
    assert_eq!(texts(&find(&doc, XHTML_NS, "em")), ["Mara", "still", "real"]);
    assert_eq!(texts(&find(&doc, XHTML_NS, "strong")), ["very still"]);
    let small_caps: Vec<_> =
        find(&doc, XHTML_NS, "span").into_iter().filter(|s| s.attribute("class") == Some("smallcaps")).collect();
    assert_eq!(texts(&small_caps), ["The End"]);
    let centered: Vec<_> =
        find(&doc, XHTML_NS, "div").into_iter().filter(|s| s.attribute("class") == Some("centered")).collect();
    assert_eq!(texts(&centered).iter().map(|t| t.trim()).collect::<Vec<_>>(), ["The End"]);

    // Text and raw syntax arrive as text, never as markup.
    assert!(page.contains("&amp; &quot;quiet&quot; &lt;here&gt;."));
    assert!(page.contains("It read: &lt;b&gt;{raw}&lt;/b&gt;"));
    assert!(find(&doc, XHTML_NS, "b").is_empty());
    let raw: Vec<_> = find(&doc, XHTML_NS, "p").into_iter().filter(|p| p.attribute("class") == Some("raw")).collect();
    assert_eq!(texts(&raw), ["| a | b ||---|---|| <1> | 2 |"]);

    // The written scene break and the one between scenes, but none for
    // the empty scene.
    let breaks: Vec<_> =
        find(&doc, XHTML_NS, "p").into_iter().filter(|p| p.attribute("class") == Some("break")).collect();
    assert_eq!(texts(&breaks), ["~ ❦ ~", "~ ❦ ~"]);
    assert!(breaks.iter().all(|b| b.attribute("role") == Some("separator")));

    // A chapter without a title has no heading, only a document title.
    let two = parse(&files["OEBPS/chapter-2.xhtml"]);
    assert!(find(&two, XHTML_NS, "h1").is_empty());
    assert_eq!(texts(&find(&two, XHTML_NS, "title")), ["Chapter 2"]);
}

#[test]
fn footnotes_are_endnotes_linked_both_ways() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    for (name, expected_notes) in [("OEBPS/chapter-1.xhtml", vec![1, 2]), ("OEBPS/chapter-2.xhtml", vec![3])] {
        let doc = parse(&files[name]);
        let ids: HashSet<&str> = doc.descendants().filter_map(|n| n.attribute("id")).collect();

        let refs: Vec<_> = find(&doc, XHTML_NS, "a").into_iter().filter(|a| epub_type(a) == Some("noteref")).collect();
        for r in &refs {
            let target = r.attribute("href").unwrap().strip_prefix('#').unwrap();
            assert!(ids.contains(target), "{name}: {target} exists");
            assert_eq!(r.parent().unwrap().tag_name().name(), "sup");
        }

        let section = doc.descendants().find(|n| epub_type(n) == Some("endnotes")).unwrap();
        assert_eq!(section.attribute("role"), Some("doc-endnotes"));
        let asides: Vec<_> = section.children().filter(|n| n.has_tag_name((XHTML_NS, "aside"))).collect();
        let numbers: Vec<usize> =
            asides.iter().map(|a| a.attribute("id").unwrap().strip_prefix("fn").unwrap().parse().unwrap()).collect();
        assert_eq!(numbers, expected_notes);
        for aside in &asides {
            assert_eq!(epub_type(aside), Some("footnote"));
            let back = aside.descendants().find(|n| n.attribute("role") == Some("doc-backlink")).unwrap();
            let target = back.attribute("href").unwrap().strip_prefix('#').unwrap();
            assert!(ids.contains(target), "{name}: back link {target} exists");
            let n = aside.attribute("id").unwrap().strip_prefix("fn").unwrap();
            assert_eq!(target, format!("fnref{n}"));
        }
    }

    let one = parse(&files["OEBPS/chapter-1.xhtml"]);
    let notes = one.descendants().find(|n| epub_type(n) == Some("endnotes")).unwrap();
    let text: String = notes.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect();
    assert!(text.contains("1. A real ship."), "{text}");
    assert!(text.contains("Quoted note") && text.contains("Second <para>."), "{text}");
    assert_eq!(notes.descendants().filter(|n| n.has_tag_name((XHTML_NS, "blockquote"))).count(), 1);

    // Note 3 is referenced twice: the ids stay unique, and the note's
    // own reference to note 1 is shown but not linked.
    let two = &files["OEBPS/chapter-2.xhtml"];
    assert!(two.contains("id=\"fnref3\"") && two.contains("id=\"fnref3-2\""));
    assert!(two.contains("Twice referenced<sup>1</sup>"));
}

#[test]
fn ids_are_unique_in_every_page() {
    let options = EpubOptions { cover: Some((vec![1], "image/jpeg".into())), ..options() };
    let files = files(&write(&sample_book(), &options).unwrap());
    for (name, text) in &files {
        if name.ends_with(".xhtml") || name.ends_with(".opf") || name.ends_with(".ncx") {
            let doc = parse(text);
            let ids: Vec<&str> = doc.descendants().filter_map(|n| n.attribute("id")).collect();
            let unique: HashSet<_> = ids.iter().collect();
            assert_eq!(unique.len(), ids.len(), "{name}: {ids:?}");
        }
    }
}

#[test]
fn notes_with_odd_placement_are_never_lost() {
    let mut book = sample_book();
    // Note 3 claims a chapter the book doesn't have; note 1 is referenced
    // in chapter 1 but claims chapter 2; a reference to note 9 has no note.
    book.notes[2].chapter = 7;
    book.notes[0].chapter = 1;
    book.chapters[1].scenes[0].blocks.push(para(vec![text("Dangling"), Inline::Note(9)]));
    let files = files(&write(&book, &options()).unwrap());
    let one = &files["OEBPS/chapter-1.xhtml"];
    let two = &files["OEBPS/chapter-2.xhtml"];
    assert!(one.contains("href=\"chapter-2.xhtml#fn1\" id=\"fnref1\""), "{one}");
    assert!(
        two.contains("<a role=\"doc-backlink\" class=\"backlink\" href=\"chapter-1.xhtml#fnref1\">1.</a>"),
        "{two}"
    );
    assert!(two.contains("id=\"fn3\""));
    assert!(two.contains("Dangling<sup>9</sup>"));
    parse(one);
    parse(two);
}

#[test]
fn stylesheet() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    let css = &files["OEBPS/style.css"];
    assert!(css.contains("text-indent: 1.5em"));
    assert!(css.contains("h1 + p") && css.contains("p.break + p"));
    assert!(css.contains("font-variant: small-caps"));
    assert!(css.contains("blockquote { margin"));
    assert!(css.contains("p.break { text-indent: 0; text-align: center"));
}

/// Validates an EPUB with `epubcheck`, when it's installed: `epubcheck` on
/// the path, or `java -jar $EPUBCHECK_JAR`. Run with
/// `cargo nextest run -p longhand-core --run-ignored all epubcheck`.
#[test]
#[ignore = "needs epubcheck"]
fn epubcheck_accepts_it() {
    let command = || {
        if let Ok(jar) = std::env::var("EPUBCHECK_JAR") {
            let mut c = std::process::Command::new("java");
            c.arg("-jar").arg(jar);
            Some(c)
        } else if std::process::Command::new("epubcheck").arg("--version").output().is_ok() {
            Some(std::process::Command::new("epubcheck"))
        } else {
            None
        }
    };
    if command().is_none() {
        eprintln!("epubcheck isn't installed (nor EPUBCHECK_JAR set); skipping");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let cases = [
        ("plain.epub", options()),
        ("cover.epub", EpubOptions { cover: Some((tiny_png(), "image/png".into())), ..options() }),
    ];
    for (name, options) in cases {
        let path = dir.path().join(name);
        std::fs::write(&path, write(&sample_book(), &options).unwrap()).unwrap();
        let out = command().unwrap().arg(&path).output().unwrap();
        let report = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "{name}:\n{report}");
        assert!(!report.contains("WARNING"), "{name}:\n{report}");
    }
}

/// A valid 1×1 PNG.
fn tiny_png() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00,
        0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xFF, 0xFF, 0xFF, 0x7F, 0x00, 0x09, 0xFB, 0x03, 0xFD,
        0x2A, 0x86, 0xE3, 0x8A, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}

#[test]
fn cover_media_types_are_spelled_as_epub_wants() {
    assert_eq!(image_type(" Image/JPG "), ("jpg", "image/jpeg".to_owned()));
    assert_eq!(image_type("image/webp"), ("webp", "image/webp".to_owned()));
    assert_eq!(image_type("image/avif"), ("img", "image/avif".to_owned()));
}
