//! Tests for manuscript image and two-page spread export across EPUB 3,
//! SMF placeholders, DOCX, ODT and Markdown.

use std::collections::BTreeMap;
use std::io::{Cursor, Read as _};

use zip::ZipArchive;

use super::{EpubOptions, ManuscriptOptions, copy_markdown_media, docx, epub, markdown, odt, smf};
use crate::manuscript::{
    Block, Book, BookAsset, Chapter, Figure, FitMode, ImageAlign, Inline, InlineImage, Placement, PlateImage, Scene,
    SpreadSide, SpreadSpine,
};
use crate::media::{ImageMetrics, MediaKind};

fn tiny_png() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xde, 0x00, 0x00, 0x00,
        0x0c, 0x49, 0x44, 0x41, 0x54, 0x08, 0xd7, 0x63, 0xf8, 0xcf, 0xc0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18,
        0xdd, 0x8d, 0xb0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ]
}

fn sample_image_book(include_asset: bool) -> Book {
    let mut assets = BTreeMap::new();
    if include_asset {
        let bytes = tiny_png();
        assets.insert(
            "media/map.png".to_owned(),
            BookAsset {
                path: "media/map.png".to_owned(),
                metrics: ImageMetrics { kind: MediaKind::Png, width: 200, height: 100, bytes: bytes.len() as u64 },
                bytes,
            },
        );
    }
    Book {
        id: uuid::Uuid::nil(),
        title: "Atlas".into(),
        byline: "M. Writer".into(),
        author: "M. Writer".into(),
        language: "en".into(),
        scene_break: "* * *".into(),
        divisions: vec![],
        navigation: Default::default(),
        chapters: vec![Chapter {
            id: crate::Slug::new("one").unwrap(),
            title: "One".into(),
            opening: None,
            scenes: vec![Scene {
                id: crate::Slug::new("s1").unwrap(),
                title: "S1".into(),
                status: crate::scene::DocumentStatus::Draft,
                marker: None,
                words: 0,
                blocks: vec![
                    Block::Paragraph(vec![
                        Inline::Text("Look ".into()),
                        Inline::Image(InlineImage {
                            path: "media/map.png".into(),
                            alt: "crest".into(),
                            height_em: 1.5,
                        }),
                        Inline::Text(" here.".into()),
                    ]),
                    Block::Image(Figure::Block {
                        path: "media/map.png".into(),
                        alt: "fig".into(),
                        caption: Some("Harbour".into()),
                        width_pct: 65,
                        align: ImageAlign::Left,
                    }),
                    Block::Image(Figure::Plate {
                        image: PlateImage {
                            path: "media/map.png".into(),
                            alt: "plate".into(),
                            caption: None,
                            fit: FitMode::Cover,
                            bleed: true,
                        },
                        placement: Placement::Break,
                        facing_opening: true,
                    }),
                    Block::Image(Figure::PanoramicSpread {
                        image: PlateImage {
                            path: "media/map.png".into(),
                            alt: "coast".into(),
                            caption: None,
                            fit: FitMode::Contain,
                            bleed: false,
                        },
                        placement: Placement::Float,
                        spine: SpreadSpine::Override(crate::manuscript::SpineMode::Gutter),
                    }),
                    Block::Image(Figure::PairedSpread {
                        verso: SpreadSide::Image(PlateImage {
                            path: "media/map.png".into(),
                            alt: "left".into(),
                            caption: Some("Left caption".into()),
                            fit: FitMode::Contain,
                            bleed: false,
                        }),
                        recto: SpreadSide::Text(vec![Block::Paragraph(vec![Inline::Text("Facing note.".into())])]),
                        placement: Placement::Break,
                    }),
                ],
            }],
        }],
        notes: vec![],
        assets,
        missing_assets: vec![],
    }
}

fn read_zip_text(bytes: &[u8], name: &str) -> String {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut file = zip.by_name(name).unwrap();
    let mut out = String::new();
    file.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn epub_bundles_media_and_renders_all_forms() {
    let bytes = epub(&sample_image_book(true), &EpubOptions::default()).unwrap();
    let opf = read_zip_text(&bytes, "OEBPS/content.opf");
    assert!(opf.contains(r#"id="img-1" href="media/img-1.png" media-type="image/png""#), "{opf}");
    let ch = read_zip_text(&bytes, "OEBPS/chapter-1.xhtml");
    assert!(ch.contains("class=\"inline-img\""), "{ch}");
    assert!(ch.contains("class=\"figure\""), "{ch}");
    assert!(ch.contains("class=\"spread-page\""), "{ch}");
    assert!(ch.contains("class=\"spread-side\""), "{ch}");
    assert!(ch.contains("Facing note."), "{ch}");

    let missing_bytes = epub(&sample_image_book(false), &EpubOptions::default()).unwrap();
    let missing_ch = read_zip_text(&missing_bytes, "OEBPS/chapter-1.xhtml");
    assert!(missing_ch.contains("[Missing image:"), "{missing_ch}");
}

#[test]
fn smf_placeholder_mode_emits_bracketed_placeholders() {
    let book = sample_image_book(true);
    let paras = smf::body_with_images(&book, false, false);
    let texts: Vec<String> = paras
        .iter()
        .filter_map(|p| match &p.content {
            smf::Content::OwnedText(s) => Some(s.clone()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"[Illustration: Harbour]".to_owned()), "{texts:?}");
    assert!(texts.contains(&"[Plate: plate]".to_owned()), "{texts:?}");
    assert!(texts.contains(&"[Two-page spread: coast]".to_owned()), "{texts:?}");
    assert!(texts.contains(&"[Two-page spread: Left caption / text]".to_owned()), "{texts:?}");
}

#[test]
fn docx_and_odt_embed_images_when_enabled() {
    let book = sample_image_book(true);
    for draft in [true, false] {
        let opts = ManuscriptOptions { include_images: true, draft, ..Default::default() };
        let docx_bytes = docx(&book, &opts).unwrap();
        let doc_xml = read_zip_text(&docx_bytes, "word/document.xml");
        assert!(doc_xml.contains("<w:drawing>"), "DOCX missing <w:drawing>");

        let odt_bytes = odt(&book, &opts).unwrap();
        let manifest = read_zip_text(&odt_bytes, "META-INF/manifest.xml");
        assert!(manifest.contains("Pictures/img-1.png"), "{manifest}");
        let content = read_zip_text(&odt_bytes, "content.xml");
        assert!(content.contains("draw:frame"), "{content}");
        assert!(content.contains("xlink:href=\"Pictures/img-1.png\""), "{content}");
    }
}

#[test]
fn markdown_exports_all_five_forms_and_copies_media() {
    let book = sample_image_book(true);
    let md = markdown(&book);
    assert!(md.contains("![crest](media/map.png){height=1.5em}"), "{md}");
    assert!(md.contains("![fig](media/map.png){width=65% align=left caption=Harbour}"), "{md}");
    assert!(md.contains("![plate](media/map.png){.plate fit=cover bleed=yes placement=break facing=opening}"), "{md}");
    assert!(md.contains("![coast](media/map.png){.spread spine=gutter}"), "{md}");
    assert!(md.contains("::: spread {placement=break}"), "{md}");
    assert!(md.contains("Facing note."), "{md}");

    let temp = tempfile::tempdir().unwrap();
    let md_path = temp.path().join("book.md");
    copy_markdown_media(&book, &md_path).unwrap();
    copy_markdown_media(&book, &md_path).unwrap();
    assert_eq!(std::fs::read(temp.path().join("media/map.png")).unwrap(), tiny_png());
}

#[test]
fn markdown_copy_preflights_missing_assets_and_conflicts_without_replacing_files() {
    let mut book = sample_image_book(true);
    let temp = tempfile::tempdir().unwrap();
    let md = temp.path().join("book.md");
    let media = temp.path().join("media");
    book.missing_assets.push("media/waves.png".into());
    assert!(copy_markdown_media(&book, &md).unwrap_err().to_string().contains("waves.png"));
    assert!(!media.exists());
    book.missing_assets.clear();
    let mut first = book.assets["media/map.png"].clone();
    first.path = "media/a.png".into();
    book.assets.insert(first.path.clone(), first);
    std::fs::create_dir(&media).unwrap();
    std::fs::write(media.join("map.png"), "Unrelated").unwrap();
    assert!(copy_markdown_media(&book, &md).unwrap_err().to_string().contains("media/map.png"));
    assert_eq!(std::fs::read(media.join("map.png")).unwrap(), b"Unrelated");
    assert_eq!(std::fs::read_dir(&media).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn markdown_copy_rejects_a_linked_media_directory() {
    let temp = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(other.path(), temp.path().join("media")).unwrap();
    assert!(copy_markdown_media(&sample_image_book(true), &temp.path().join("book.md")).is_err());
    assert!(!other.path().join("map.png").exists());
}
