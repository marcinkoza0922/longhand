//! Parsing tests for manuscript images, plates, panoramic spreads and paired spreads.

use crate::manuscript::{Block, Figure, FitMode, ImageAlign, Inline, Placement, SpineMode, SpreadSide, SpreadSpine, parse};

#[test]
fn parses_inline_image_with_height() {
    let content = parse("She pressed the ![Crescent seal](media/crescent.svg){height=1.2em} into wax.");
    assert_eq!(content.blocks.len(), 1);
    let Block::Paragraph(inlines) = &content.blocks[0] else { panic!("expected paragraph") };
    assert!(matches!(
        &inlines[1],
        Inline::Image(img)
            if img.path == "media/crescent.svg"
                && img.alt == "Crescent seal"
                && (img.height_em - 1.2).abs() < 0.001
    ));
}

#[test]
fn parses_block_figure_plate_and_panoramic_spread() {
    let fig = parse("![The docks](media/docks.png){width=65% align=left caption=\"Port Calder, 1182\"}");
    assert!(matches!(
        &fig.blocks[0],
        Block::Image(Figure::Block { path, alt, caption, width_pct, align })
            if path == "media/docks.png"
                && alt == "The docks"
                && caption.as_deref() == Some("Port Calder, 1182")
                && *width_pct == 65
                && *align == ImageAlign::Left
    ));

    let plate = parse("![Frontispiece](media/front.png){.plate fit=cover bleed=yes facing=opening}");
    assert!(matches!(
        &plate.blocks[0],
        Block::Image(Figure::Plate { image, placement, facing_opening })
            if image.path == "media/front.png"
                && image.fit == FitMode::Cover
                && image.bleed
                && *placement == Placement::Float
                && *facing_opening
    ));

    let spread = parse("![Harbour map](media/map.png){.spread placement=break spine=gutter}");
    assert!(matches!(
        &spread.blocks[0],
        Block::Image(Figure::PanoramicSpread { image, placement, spine })
            if image.path == "media/map.png"
                && *placement == Placement::Break
                && *spine == SpreadSpine::Override(SpineMode::Gutter)
    ));
}

#[test]
fn parses_paired_spread_and_rejects_invalid_ones() {
    let md = "::: spread {placement=break}\n![East](media/east.png){fit=cover bleed=yes}\n\n::: right\n### Gazetteer\n\nPort Calder.[^1]\n:::\n:::\n\n[^1]: Founded 1182.";
    let parsed = parse(md);
    assert_eq!(parsed.blocks.len(), 1);
    assert_eq!(parsed.notes.len(), 1);
    let Block::Image(Figure::PairedSpread { verso, recto, placement }) = &parsed.blocks[0] else {
        panic!("expected paired spread, got {:?}", parsed.blocks[0]);
    };
    assert_eq!(*placement, Placement::Break);
    assert!(matches!(verso, SpreadSide::Image(img) if img.path == "media/east.png" && img.fit == FitMode::Cover && img.bleed));
    assert!(matches!(recto, SpreadSide::Text(blocks) if blocks.len() == 2));

    // Only one side: must stay Block::Raw.
    let invalid = "::: spread\n![Only](media/only.png)\n:::";
    assert!(matches!(parse(invalid).blocks.first(), Some(Block::Raw(_))));
}

#[test]
fn malformed_attr_block_stays_literal() {
    let content = parse("![Seal](media/seal.png){unknown=foo}");
    assert!(matches!(&content.blocks[0], Block::Paragraph(inlines) if inlines.len() >= 2));
}
