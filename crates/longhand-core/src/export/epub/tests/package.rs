//! EPUB tests for the package around the pages: the mimetype entry,
//! well-formed XML, the container, the package metadata, manifest and
//! spine, the cover, and the stylesheet.
use std::collections::HashSet;

use super::*;

#[test]
fn visible_break_uses_a_fallback_with_blank_edition_spacing() {
    let mut book = sample_book();
    book.scene_break.clear();
    book.chapters[0].scenes[0].blocks.insert(1, Block::VisibleBreak);
    let pages = files(&write(&book, &options()).unwrap());
    assert!(pages["OEBPS/chapter-1.xhtml"].contains("role=\"separator\">*</p>"));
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
fn stylesheet() {
    let files = files(&write(&sample_book(), &options()).unwrap());
    let css = &files["OEBPS/style.css"];
    assert!(css.contains("text-indent: 1.5em"));
    assert!(css.contains("h1 + p") && css.contains("p.break + p"));
    assert!(css.contains("font-variant: small-caps"));
    assert!(css.contains("blockquote { margin"));
    assert!(css.contains("p.break { text-indent: 0; text-align: center"));
}

#[test]
fn cover_media_types_are_spelled_as_epub_wants() {
    assert_eq!(image_type(" Image/JPG "), ("jpg", "image/jpeg".to_owned()));
    assert_eq!(image_type("image/webp"), ("webp", "image/webp".to_owned()));
    assert_eq!(image_type("image/avif"), ("img", "image/avif".to_owned()));
}
