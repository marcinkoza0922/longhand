//! Tests for PDF image rendering, spine-slicing math, bleed geometry,
//! missing-asset placeholders and floating verso spread pagination.

use std::collections::BTreeMap;

use longhand_core::export::ManuscriptOptions;
use longhand_core::manuscript::{
    Block, Book, BookAsset, Chapter, Figure, FitMode, ImageAlign, Inline, InlineImage, Placement, PlateImage, Scene,
    SpineMode, SpreadSide, SpreadSpine,
};
use longhand_core::media::{ImageMetrics, MediaKind};

use crate::markup::{PageGeometry, spread_clip_params};
use crate::{Layout, Trim, preview, typst_source};

/// Minimal valid 1×1 PNG (67 bytes).
fn tiny_png() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xde, 0x00, 0x00, 0x00,
        0x0c, 0x49, 0x44, 0x41, 0x54, 0x08, 0xd7, 0x63, 0xf8, 0xcf, 0xc0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18,
        0xdd, 0x8d, 0xb0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ]
}

fn png_asset(path: &str, width: u32, height: u32) -> BookAsset {
    let bytes = tiny_png();
    BookAsset {
        path: path.to_owned(),
        metrics: ImageMetrics { kind: MediaKind::Png, width, height, bytes: bytes.len() as u64 },
        bytes,
    }
}

fn book_with_blocks(blocks: Vec<Block>, assets: Vec<BookAsset>) -> Book {
    let mut map = BTreeMap::new();
    for asset in assets {
        map.insert(asset.path.clone(), asset);
    }
    Book {
        id: uuid::Uuid::nil(),
        title: "Illustrated".into(),
        byline: "A. Author".into(),
        author: "A. Author".into(),
        language: "en".into(),
        scene_break: "* * *".into(),
        divisions: vec![],
        navigation: Default::default(),
        chapters: vec![Chapter {
            id: longhand_core::Slug::new("one").unwrap(),
            title: "One".into(),
            opening: None,
            scenes: vec![Scene {
                id: longhand_core::Slug::new("s1").unwrap(),
                title: "S1".into(),
                status: longhand_core::scene::DocumentStatus::Draft,
                marker: None,
                words: 0,
                blocks,
            }],
        }],
        notes: vec![],
        assets: map,
        missing_assets: vec![],
    }
}

#[test]
fn spread_clip_math_covers_all_spine_modes_and_fits() {
    let geo = PageGeometry {
        trim_w: 5.5,
        trim_h: 8.5,
        bleed: 0.125,
        gutter: 0.2,
        inside: 0.8,
        outside: 0.6,
        top: 0.8,
        bottom: 0.75,
        facing: true,
        recto: true,
        spread_spine: SpineMode::Continuous,
    };
    let cont = spread_clip_params(&geo, 2000, 1000, FitMode::Contain, true, SpreadSpine::Edition);
    assert!((cont.box_w - 5.625).abs() < 1e-6);
    assert!((cont.box_h - 8.75).abs() < 1e-6);
    assert!((cont.dx_verso - cont.dx_recto - cont.box_w).abs() < 1e-6);

    let gutter = spread_clip_params(&geo, 2000, 1000, FitMode::Contain, false, SpreadSpine::Override(SpineMode::Gutter));
    assert!((gutter.box_w - (5.5 - 0.6 - 1.0)).abs() < 1e-6);

    let overlap = spread_clip_params(&geo, 2000, 1000, FitMode::Cover, false, SpreadSpine::Override(SpineMode::Overlap));
    // Overlap uses max(gutter=0.2, 0.125) = 0.2in.
    assert!((overlap.dx_verso - overlap.dx_recto - (overlap.box_w - 0.2)).abs() < 1e-6);
}

#[test]
fn book_pdf_renders_all_image_forms_without_error() {
    let blocks = vec![
        Block::Paragraph(vec![
            Inline::Text("Sigil ".into()),
            Inline::Image(InlineImage { path: "media/a.png".into(), alt: "star".into(), height_em: 1.2 }),
            Inline::Text(" here.".into()),
        ]),
        Block::Image(Figure::Block {
            path: "media/a.png".into(),
            alt: "map".into(),
            caption: Some("The harbour".into()),
            width_pct: 60,
            align: ImageAlign::Center,
        }),
        Block::Image(Figure::PanoramicSpread {
            image: PlateImage {
                path: "media/a.png".into(),
                alt: "coast".into(),
                caption: None,
                fit: FitMode::Contain,
                bleed: false,
            },
            placement: Placement::Break,
            spine: SpreadSpine::Edition,
        }),
        Block::Image(Figure::PairedSpread {
            verso: SpreadSide::Image(PlateImage {
                path: "media/a.png".into(),
                alt: "left".into(),
                caption: Some("Left".into()),
                fit: FitMode::Contain,
                bleed: false,
            }),
            recto: SpreadSide::Text(vec![Block::Paragraph(vec![Inline::Text("Right side text.".into())])]),
            placement: Placement::Break,
        }),
    ];
    let book = book_with_blocks(blocks, vec![png_asset("media/a.png", 3600, 1800)]);
    let result = preview(&book, &Layout::Book { trim: Trim::Digest }).unwrap();
    assert!(result.bytes.starts_with(b"%PDF"));
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    assert!(result.count() >= 5);
}

#[test]
fn missing_asset_emits_placeholder_and_warning() {
    let blocks = vec![Block::Image(Figure::Block {
        path: "media/missing.png".into(),
        alt: "Lost map".into(),
        caption: None,
        width_pct: 80,
        align: ImageAlign::Center,
    })];
    let book = book_with_blocks(blocks, vec![]);
    let result = preview(&book, &Layout::Book { trim: Trim::Digest }).unwrap();
    assert!(result.bytes.starts_with(b"%PDF"));
    assert!(result.warnings.iter().any(|w| w.contains("media/missing.png")), "{:?}", result.warnings);
}

#[test]
fn floating_spread_compiles_with_two_pass_layout() {
    let mut blocks = vec![Block::Paragraph(vec![Inline::Text("Opening paragraph.".into())])];
    blocks.push(Block::Image(Figure::PanoramicSpread {
        image: PlateImage {
            path: "media/p.png".into(),
            alt: "Panorama".into(),
            caption: None,
            fit: FitMode::Contain,
            bleed: false,
        },
        placement: Placement::Float,
        spine: SpreadSpine::Edition,
    }));
    blocks.push(Block::Paragraph(vec![Inline::Text("Following paragraph.".into())]));
    let book = book_with_blocks(blocks, vec![png_asset("media/p.png", 200, 100)]);
    let result = preview(&book, &Layout::Book { trim: Trim::Digest }).unwrap();
    assert!(result.bytes.starts_with(b"%PDF"));
}

#[test]
fn manuscript_pdf_uses_placeholders_unless_include_images_is_set() {
    let blocks = vec![Block::Image(Figure::PanoramicSpread {
        image: PlateImage {
            path: "media/s.png".into(),
            alt: "Wide map".into(),
            caption: None,
            fit: FitMode::Contain,
            bleed: false,
        },
        placement: Placement::Break,
        spine: SpreadSpine::Edition,
    })];
    let book = book_with_blocks(blocks, vec![png_asset("media/s.png", 200, 100)]);
    let smf_src = typst_source(&book, &Layout::Manuscript(ManuscriptOptions::default()));
    assert!(smf_src.contains("[Two-page spread: Wide map]"), "{smf_src}");
    let embed_src = typst_source(
        &book,
        &Layout::Manuscript(ManuscriptOptions { include_images: true, ..Default::default() }),
    );
    assert!(embed_src.contains("#lh-plate("), "{embed_src}");
}
