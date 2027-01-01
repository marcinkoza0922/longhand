//! EPUB 3 export (`docs/design/import-export/export.md`), written by hand with
//! the `zip` crate: `mimetype` first and stored, `META-INF/container.xml`,
//! the package document, `nav.xhtml` (plus `toc.ncx` for older readers),
//! a small stylesheet, the cover if there is one, a title page, one
//! XHTML file per part (or the like), and one per chapter, whose footnotes
//! are endnotes at its end.

use std::collections::BTreeMap;
// `write!` to a `String` can't fail: its `fmt::Result` is dropped with `.ok()`.
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

use crate::manuscript::{Book, Item};
use crate::media::{self, Target};
use crate::{Error, Result};

mod xhtml;

#[cfg(test)]
pub(super) mod tests;

/// Where the publication's files live inside the zip.
const CONTENT_DIR: &str = "OEBPS";
const PACKAGE_FILE: &str = "content.opf";
const NAV_FILE: &str = "nav.xhtml";
const NCX_FILE: &str = "toc.ncx";
const STYLESHEET: &str = "style.css";
const TITLE_FILE: &str = "title.xhtml";
const COVER_FILE: &str = "cover.xhtml";

const CONTAINER_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">
<rootfiles>
<rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/>
</rootfiles>
</container>
";

/// Book typography: first-line indents, none after a heading, a scene
/// break or a set-off block; the scene break, the title page and centered
/// blocks centered.
///
/// Rules that end in a paragraph come in order of rising specificity, so
/// calibre's Check Book (and stylelint's no-descending-specificity) has
/// nothing to report.
const STYLE_CSS: &str = "\
body { margin: 0 4%; }
h1 { font-size: 1.6em; font-weight: normal; text-align: center; margin: 3em 0 2em; page-break-before: always; }
.page-start { page-break-before: always; break-before: page; }
.continuous h1 { page-break-before: auto; break-before: auto; }
h2, h3, h4, h5, h6 { font-size: 1.1em; text-align: center; margin: 1.5em 0 1em; }
p { margin: 0; text-indent: 1.5em; text-align: justify; }
h1 + p, h2 + p, h3 + p, h4 + p, h5 + p, h6 + p, blockquote + p { text-indent: 0; }
p.break { text-indent: 0; text-align: center; margin: 1em 0; break-after: avoid; page-break-after: avoid; }
blockquote { margin: 1em 2em; }
div.centered { margin: 1em 0; }
section.notes { margin-top: 2em; padding-top: 0.5em; border-top: 1px solid; font-size: 0.9em; }
p.break + p, div.centered + p, blockquote p:first-child { text-indent: 0; }
div.centered p { text-align: center; text-indent: 0; }
section.notes p { text-indent: 0; margin-bottom: 0.4em; }
section.chapter > p:first-child { text-indent: 0; }
.smallcaps { font-variant: small-caps; }
p.raw { text-indent: 0; text-align: left; }
sup { line-height: 0; }
a.noteref, a.backlink { text-decoration: none; }
section.titlepage, section.part { text-align: center; margin-top: 30%; }
section.titlepage h1, section.part h1 { margin: 0 0 1.5em; page-break-before: auto; }
p.byline { text-align: center; text-indent: 0; font-size: 1.2em; }
section.cover { text-align: center; margin: 0; padding: 0; }
section.cover img { max-width: 100%; max-height: 100%; }
.inline-img { width: auto; vertical-align: -0.15em; }
figure.figure { margin: 1em auto; text-align: center; break-inside: avoid; page-break-inside: avoid; }
figure.figure img { max-width: 100%; height: auto; }
figure.spread-page { margin: 0; break-before: page; break-after: page; page-break-before: always; page-break-after: always; text-align: center; }
figure.spread-page img { max-width: 100%; max-height: 92vh; height: auto; }
figure.figure figcaption, figure.spread-page figcaption { font-size: 0.9em; font-style: italic; margin-top: 0.4em; text-align: center; }
section.spread-side { break-before: page; break-after: page; page-break-before: always; page-break-after: always; text-align: center; }
";

/// Prepared manuscript image asset bundled inside the EPUB.
pub(super) struct BundledAsset {
    pub(super) id: String,
    pub(super) href: String,
    pub(super) media_type: &'static str,
    pub(super) bytes: Vec<u8>,
}

fn bundle_assets(book: &Book) -> Vec<BundledAsset> {
    let mut out = Vec::new();
    for (idx, (path, asset)) in book.assets.iter().enumerate() {
        let Ok(transcoded) =
            media::for_target(Path::new(path), &asset.bytes, asset.metrics.kind, Target::Epub, None)
        else {
            continue;
        };
        let n = idx + 1;
        out.push(BundledAsset {
            id: format!("img-{n}"),
            href: format!("media/img-{n}.{}", transcoded.kind.extension()),
            media_type: transcoded.kind.mime(),
            bytes: transcoded.bytes,
        });
    }
    out
}

pub(super) fn write(book: &Book, options: &super::EpubOptions) -> Result<Vec<u8>> {
    let modified = options.modified.unwrap_or_else(jiff::Timestamp::now);
    let cover = options.cover.as_ref().map(|(bytes, media_type)| {
        let (extension, media_type) = image_type(media_type);
        Cover { bytes, media_type, href: format!("images/cover.{extension}") }
    });
    let assets = bundle_assets(book);
    let asset_hrefs: BTreeMap<String, String> = book
        .assets
        .keys()
        .zip(&assets)
        .map(|(path, bundled)| (path.clone(), bundled.href.clone()))
        .collect();

    let mut zip = Zip::new(modified);
    // OCF: `mimetype` first, stored, with no extra field, so readers can
    // sniff the file type from a fixed offset.
    zip.file("mimetype", b"application/epub+zip", CompressionMethod::Stored)?;
    zip.deflated("META-INF/container.xml", CONTAINER_XML.as_bytes())?;
    zip.deflated(&content(PACKAGE_FILE), package_document(book, modified, cover.as_ref(), &assets).as_bytes())?;
    zip.deflated(&content(NAV_FILE), nav_document(book, cover.is_some()).as_bytes())?;
    zip.deflated(&content(NCX_FILE), ncx_document(book).as_bytes())?;
    zip.deflated(&content(STYLESHEET), STYLE_CSS.as_bytes())?;
    if let Some(cover) = &cover {
        // Images are compressed already.
        zip.file(&content(&cover.href), cover.bytes, CompressionMethod::Stored)?;
        zip.deflated(&content(COVER_FILE), xhtml::cover_page(book, &cover.href).as_bytes())?;
    }
    for asset in &assets {
        zip.file(&content(&asset.href), &asset.bytes, CompressionMethod::Stored)?;
    }
    zip.deflated(&content(TITLE_FILE), xhtml::title_page(book).as_bytes())?;
    for (index, division) in book.divisions.iter().enumerate() {
        zip.deflated(&content(&division_file(index)), xhtml::division_page(book, division).as_bytes())?;
    }
    let notes = xhtml::NoteMap::new(book);
    for index in 0..book.chapters.len() {
        zip.deflated(
            &content(&chapter_file(index)),
            xhtml::chapter_page(book, index, &notes, &asset_hrefs).as_bytes(),
        )?;
    }
    zip.finish()
}

struct Cover<'a> {
    bytes: &'a [u8],
    media_type: String,
    /// Relative to the package document.
    href: String,
}

/// A zip being written in memory, every entry dated `modified`.
struct Zip {
    writer: ZipWriter<Cursor<Vec<u8>>>,
    date: DateTime,
}

impl Zip {
    fn new(modified: jiff::Timestamp) -> Self {
        let utc = jiff::tz::TimeZone::UTC.to_datetime(modified);
        let date = DateTime::from_date_and_time(
            utc.year().try_into().unwrap_or(1980),
            utc.month().unsigned_abs(),
            utc.day().unsigned_abs(),
            utc.hour().unsigned_abs(),
            utc.minute().unsigned_abs(),
            utc.second().unsigned_abs(),
        )
        .unwrap_or_default();
        Self { writer: ZipWriter::new(Cursor::new(Vec::new())), date }
    }

    fn file(&mut self, name: &str, bytes: &[u8], method: CompressionMethod) -> Result<()> {
        let options = SimpleFileOptions::default()
            .compression_method(method)
            .last_modified_time(self.date)
            .unix_permissions(0o644);
        self.writer.start_file(name, options).map_err(zip_error)?;
        self.writer.write_all(bytes).map_err(zip_error)
    }

    fn deflated(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        self.file(name, bytes, CompressionMethod::Deflated)
    }

    fn finish(self) -> Result<Vec<u8>> {
        Ok(self.writer.finish().map_err(zip_error)?.into_inner())
    }
}

fn zip_error(e: impl std::fmt::Display) -> Error {
    Error::serialize("EPUB", e)
}

/// A file's path in the zip, from its path relative to the package document.
fn content(href: &str) -> String {
    format!("{CONTENT_DIR}/{href}")
}

/// The file name of chapter `index` (from 0), relative to the package document.
fn chapter_file(index: usize) -> String {
    format!("chapter-{}.xhtml", index + 1)
}

/// The file name of division `index` (from 0).
fn division_file(index: usize) -> String {
    format!("part-{}.xhtml", index + 1)
}

/// The book's title, or "Untitled": EPUB requires one.
fn title_of(book: &Book) -> String {
    let title = book.title.trim();
    if title.is_empty() { "Untitled".into() } else { title.into() }
}

/// The book's language, or `und` (undetermined): EPUB requires one.
fn language_of(book: &Book) -> String {
    let lang = book.language.trim();
    if lang.is_empty() { "und".into() } else { lang.into() }
}

/// A chapter's title for the contents, or "Chapter N" if it has none.
fn chapter_title(book: &Book, index: usize) -> String {
    let title = book.chapters.get(index).map_or("", |c| c.navigation());
    if title.is_empty() { format!("Chapter {}", index + 1) } else { title.into() }
}

/// An image's file extension and its media type, spelled as EPUB wants
/// it (`image/jpg` is a common misspelling of `image/jpeg`).
fn image_type(media_type: &str) -> (&'static str, String) {
    let media_type = media_type.trim().to_ascii_lowercase();
    let known = match media_type.as_str() {
        "image/jpeg" | "image/jpg" => Some(("jpg", "image/jpeg")),
        "image/png" => Some(("png", "image/png")),
        "image/webp" => Some(("webp", "image/webp")),
        "image/gif" => Some(("gif", "image/gif")),
        "image/svg+xml" => Some(("svg", "image/svg+xml")),
        _ => None,
    };
    match known {
        Some((extension, media_type)) => (extension, media_type.into()),
        None => ("img", media_type),
    }
}

/// `content.opf`: the metadata, every file of the publication, and the
/// reading order.
fn package_document(book: &Book, modified: jiff::Timestamp, cover: Option<&Cover>, assets: &[BundledAsset]) -> String {
    let esc = xhtml::esc;
    let lang = esc(&language_of(book));
    let mut opf = String::new();
    write!(
        opf,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"book-id\" xml:lang=\"{lang}\">\n\
         <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\
         <dc:identifier id=\"book-id\">urn:uuid:{}</dc:identifier>\n\
         <dc:title>{}</dc:title>\n",
        book.id,
        esc(&title_of(book)),
    ).ok();
    if !book.byline.trim().is_empty() {
        writeln!(opf, "<dc:creator id=\"creator\">{}</dc:creator>", esc(book.byline.trim())).ok();
    }
    writeln!(opf, "<dc:language>{lang}</dc:language>").ok();
    writeln!(opf, "<meta property=\"dcterms:modified\">{}</meta>", modified_date(modified)).ok();
    if cover.is_some() {
        // EPUB 2's way of naming the cover, which some readers still use.
        opf.push_str("<meta name=\"cover\" content=\"cover-image\"/>\n");
    }
    opf.push_str("</metadata>\n<manifest>\n");

    let item = |opf: &mut String, id: &str, href: &str, media_type: &str, properties: Option<&str>| {
        let properties = properties.map(|p| format!(" properties=\"{p}\"")).unwrap_or_default();
        writeln!(opf, "<item id=\"{id}\" href=\"{}\" media-type=\"{}\"{properties}/>", esc(href), esc(media_type)).ok();
    };
    item(&mut opf, "nav", NAV_FILE, "application/xhtml+xml", Some("nav"));
    item(&mut opf, "ncx", NCX_FILE, "application/x-dtbncx+xml", None);
    item(&mut opf, "style", STYLESHEET, "text/css", None);
    if let Some(cover) = cover {
        item(&mut opf, "cover-image", &cover.href, &cover.media_type, Some("cover-image"));
        item(&mut opf, "cover", COVER_FILE, "application/xhtml+xml", None);
    }
    item(&mut opf, "title-page", TITLE_FILE, "application/xhtml+xml", None);
    let entries = entries(book, false);
    for entry in &entries {
        item(&mut opf, &entry.id, &entry.href, "application/xhtml+xml", None);
    }
    for asset in assets {
        item(&mut opf, &asset.id, &asset.href, asset.media_type, None);
    }

    opf.push_str("</manifest>\n<spine toc=\"ncx\">\n");
    if cover.is_some() {
        opf.push_str("<itemref idref=\"cover\"/>\n");
    }
    opf.push_str("<itemref idref=\"title-page\"/>\n");
    for entry in &entries {
        writeln!(opf, "<itemref idref=\"{}\"/>", entry.id).ok();
    }
    opf.push_str("</spine>\n</package>\n");
    opf
}

/// `dcterms:modified` wants UTC to the second: `2026-12-14T09:30:00Z`.
fn modified_date(modified: jiff::Timestamp) -> String {
    modified.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// One line of the contents.
struct Entry {
    /// How many entries it is nested in.
    depth: usize,
    /// Its id in the manifest.
    id: String,
    href: String,
    title: String,
}

/// The book's parts and chapters in reading order, the chapters nested in
/// the parts.
fn entries(book: &Book, navigation: bool) -> Vec<Entry> {
    let mut divisions = book.divisions.iter().enumerate();
    let mut chapters = book.chapters.iter().enumerate();
    let items = if navigation { book.navigation_contents() } else { book.contents() };
    items.into_iter()
        .filter_map(|(depth, item)| {
            Some(match item {
            Item::Division(division) => {
                let (index, _) = divisions.find(|(_, d)| std::ptr::eq(*d, division))?;
                let title = division.title.trim();
                let title = if title.is_empty() { format!("Part {}", index + 1) } else { title.to_owned() };
                Entry { depth, id: format!("part-{}", index + 1), href: division_file(index), title }
            }
            Item::Chapter(chapter) => {
                let (index, _) = chapters.find(|(_, c)| std::ptr::eq(*c, chapter))?;
                let title = chapter_title(book, index);
                Entry { depth, id: format!("chapter-{}", index + 1), href: chapter_file(index), title }
            }
            })
        })
        .collect()
}

/// The contents: every part and chapter, or the title page if there are
/// none (a navigation list can't be empty).
fn toc_entries(book: &Book) -> Vec<Entry> {
    let entries = entries(book, true);
    if entries.is_empty() {
        return vec![Entry { depth: 0, id: "title-page".into(), href: TITLE_FILE.into(), title: title_of(book) }];
    }
    entries
}

/// `nav.xhtml`: the table of contents and the landmarks.
fn nav_document(book: &Book, has_cover: bool) -> String {
    let esc = xhtml::esc;
    let mut body = String::from("<nav epub:type=\"toc\" id=\"toc\">\n<h1>Contents</h1>\n<ol>\n");
    let toc = toc_entries(book);
    let next_depths = toc.iter().skip(1).map(|e| e.depth).chain([0]);
    for (entry, next) in toc.iter().zip(next_depths) {
        write!(body, "<li><a href=\"{}\">{}</a>", esc(&entry.href), esc(&entry.title)).ok();
        if next > entry.depth {
            body.push_str("\n<ol>\n");
        } else {
            body.push_str("</li>\n");
            body.push_str(&"</ol>\n</li>\n".repeat(entry.depth - next));
        }
    }
    body.push_str(
        "</ol>\n</nav>\n<nav epub:type=\"landmarks\" id=\"landmarks\" hidden=\"hidden\">\n<h2>Landmarks</h2>\n<ol>\n",
    );
    if has_cover {
        writeln!(body, "<li><a epub:type=\"cover\" href=\"{COVER_FILE}\">Cover</a></li>").ok();
    }
    writeln!(body, "<li><a epub:type=\"titlepage\" href=\"{TITLE_FILE}\">Title page</a></li>").ok();
    writeln!(body, "<li><a epub:type=\"toc\" href=\"{NAV_FILE}#toc\">Contents</a></li>").ok();
    if let Some(first) = entries(book, false).first() {
        writeln!(body, "<li><a epub:type=\"bodymatter\" href=\"{}\">Start of content</a></li>", first.href).ok();
    }
    body.push_str("</ol>\n</nav>\n");
    xhtml::page(&language_of(book), &title_of(book), None, &body)
}

/// `toc.ncx`: the contents again, for EPUB 2 readers.
fn ncx_document(book: &Book) -> String {
    let esc = xhtml::esc;
    let toc = toc_entries(book);
    let mut ncx = String::new();
    write!(
        ncx,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\" xml:lang=\"{}\">\n\
         <head>\n\
         <meta name=\"dtb:uid\" content=\"urn:uuid:{}\"/>\n\
         <meta name=\"dtb:depth\" content=\"{}\"/>\n\
         <meta name=\"dtb:totalPageCount\" content=\"0\"/>\n\
         <meta name=\"dtb:maxPageNumber\" content=\"0\"/>\n\
         </head>\n\
         <docTitle><text>{}</text></docTitle>\n",
        esc(&language_of(book)),
        book.id,
        toc.iter().map(|e| e.depth).max().unwrap_or(0) + 1,
        esc(&title_of(book)),
    ).ok();
    if !book.byline.trim().is_empty() {
        writeln!(ncx, "<docAuthor><text>{}</text></docAuthor>", esc(book.byline.trim())).ok();
    }
    ncx.push_str("<navMap>\n");
    let next_depths = toc.iter().skip(1).map(|e| e.depth).chain([0]);
    for ((i, entry), next) in toc.iter().enumerate().zip(next_depths) {
        write!(
            ncx,
            "<navPoint id=\"nav-{n}\" playOrder=\"{n}\"><navLabel><text>{}</text></navLabel><content src=\"{}\"/>",
            esc(&entry.title),
            esc(&entry.href),
            n = i + 1,
        ).ok();
        // One that the next is in stays open.
        if next <= entry.depth {
            ncx.push_str(&"</navPoint>".repeat(entry.depth - next + 1));
        }
        ncx.push('\n');
    }
    ncx.push_str("</navMap>\n</ncx>\n");
    ncx
}
