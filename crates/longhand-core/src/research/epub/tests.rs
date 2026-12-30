//! Exercise the package, reading order and text from complete in-memory EPUBs.
use super::*;
use std::io::Write as _;

fn book(nav: &str, chapter: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut file = |path: &str, data: &[u8]| {
        zip.start_file(path, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(data).unwrap();
    };
    file("mimetype", b"application/epub+zip");
    file(
        "META-INF/container.xml",
        br#"<container><rootfiles><rootfile full-path="OPS/package.opf"/></rootfiles></container>"#,
    );
    file("OPS/package.opf", br#"<package xmlns="http://www.idpf.org/2007/opf">
        <manifest>
        <item id="two" href="book/two.xhtml" media-type="application/xhtml+xml"/>
        <item id="extra" href="appendix.xhtml" media-type="application/xhtml+xml"/>
        <item id="one" href="book/part%201.xhtml" media-type="application/xhtml+xml"/>
        <item id="nav" href="../nav/nav.xhtml" properties="nav" media-type="application/xhtml+xml"/>
        <item id="toc" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
        </manifest>
        <spine toc="toc"><itemref idref="one"/><itemref idref="extra" linear="no"/><itemref idref="two"/></spine>
        </package>"#);
    file("OPS/book/part 1.xhtml", chapter.as_bytes());
    file(
        "OPS/book/two.xhtml",
        b"<body><h1>Last</h1>Arrival <b>at <i>night</i></b>.</body>",
    );
    file(
        if nav.contains("ncx") {
            "OPS/toc.ncx"
        } else {
            "nav/nav.xhtml"
        },
        nav.as_bytes(),
    );
    let mut bytes = Cursor::new(Vec::new());
    image::RgbImage::new(4, 5)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    file("OPS/cover.png", &bytes.into_inner());
    zip.finish().unwrap().into_inner()
}

#[test]
fn epub3_contents_find_and_emphasis_follow_visible_text() {
    let data = book(
        r#"<!DOCTYPE html><html xmlns:epub="http://www.idpf.org/2007/ops">
           <nav epub:type="landmarks"><a href="../OPS/book/two.xhtml">Ignore</a></nav>
           <nav epub:type="toc"><a href="../OPS/book/part%201.xhtml">The <b>port</b></a>
           <a href="../OPS/book/part%201.xhtml#f%C3%A9rry">Crossing</a></nav></html>"#,
        r#"<html><head><title>Ignore</title></head><body><h1>One</h1><script>Ignore</script>
           <p hidden="">Ignore</p><p id="férry">The <em>fÉrry</em>&nbsp;  crossing &amp; arrival.</p>
           <img src="../cover.png" alt="The map"/><img src="https://example.org/map.png" alt="Off-site"/>
           </body></html>"#,
    );
    let cancel = AtomicBool::new(false);
    let mut book = Book::read(&data, &cancel).unwrap();
    assert_eq!(book.sections().len(), 2);
    assert_eq!(book.sections()[0].title(), "The port");
    let paragraphs = book.sections()[0].paragraphs();
    assert_eq!(paragraphs[0].text(), "One");
    assert_eq!(paragraphs[1].text(), "The fÉrry crossing & arrival.");
    assert_eq!(
        paragraphs[1].emphasis().collect::<Vec<_>>(),
        [(4..10, false, true)]
    );
    assert_eq!(paragraphs[2].image(), Some("OPS/cover.png"));
    assert_eq!(paragraphs[3].image(), None);
    assert_eq!(book.take_pictures()["OPS/cover.png"].dimensions(), (4, 5));
    assert_eq!(book.contents()[1].label(), "Crossing");
    assert_eq!(book.contents()[1].paragraph(), 1);
    assert_eq!(book.contents()[2].label(), "Last");
    assert_eq!(
        book.sections()[1].paragraphs()[1].emphasis().last(),
        Some((11..16, true, true))
    );
    assert!(book.find("Ignore", &cancel).is_err());
    assert_eq!(book.find(" ARRIVAL ", &cancel).unwrap().len(), 2);
    let found = book.find("Férry   CROSSING", &cancel).unwrap();
    assert_eq!(
        (found[0].section(), found[0].paragraph(), found[0].found()),
        (0, 1, Some(4..19))
    );
}

#[test]
fn epub2_ncx_and_missing_navigation() {
    let cancel = AtomicBool::new(false);
    let ncx = r#"<!DOCTYPE ncx PUBLIC "ncx" "http://example.com/ncx.dtd"><ncx><navMap>
        <navPoint><navLabel><text>Destination</text></navLabel><content src="book/two.xhtml"/></navPoint>
        </navMap></ncx>"#;
    let parsed = Book::read(&book(ncx, "<p>First</p>"), &cancel).unwrap();
    assert_eq!(parsed.sections()[1].title(), "Destination");
    let parsed = Book::read(&book("malformed", "<h2>First</h2>"), &cancel).unwrap();
    assert_eq!(parsed.contents()[0].label(), "First");
    assert_eq!(parsed.contents()[1].label(), "Last");
}

#[test]
fn epub_rejects_invalid_sources_and_limits_expansion() {
    let cancel = AtomicBool::new(false);
    assert!(Book::read(b"not a zip", &cancel).is_err());
    let large = book("", &"a".repeat(MAX_PART + 1));
    assert!(Book::read(&large, &cancel).is_err());
    assert!(Book::read(&book("", "Text"), &AtomicBool::new(true)).is_err());
    for href in [
        "../../abc",
        "%2e%2e/%2e%2e/abc",
        "/etc/passwd",
        "file:///a",
        "//host",
        "C:\\a",
    ] {
        assert!(package::resolve("book/ch.xhtml", href).is_none());
    }
}
