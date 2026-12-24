//! Embedding manuscript images, figures, plates and spreads into DOCX
//! packages using `docx-rs::Pic` (PNG bytes; `vendor/docx-rs` hardcodes
//! `.png` for packed image entries).

use std::io::Cursor;
use std::path::Path;

use docx_rs::{AlignmentType, Docx, Paragraph, Pic, Run, SpecialIndentType};
use image::{ImageFormat, ImageReader};

use super::style;
use crate::export::PageSize;
use crate::export::smf;
use crate::manuscript::{Book, Figure, ImageAlign, InlineImage, SpreadSide};
use crate::media::{self, MediaKind, Target};
use crate::num::LossyFrom;

/// 1 twip = 635 EMU (`914_400 / 1440`).
const EMU_PER_TWIP: u32 = 635;
/// 1 pt = 12,700 EMU (`914_400 / 72`).
const EMU_PER_PT: f64 = 12_700.0;
/// Base manuscript font size in points.
const BASE_PT: f64 = 12.0;

/// Prepare PNG bytes and pixel dimensions for `docx_rs::Pic`.
fn png_for_docx(book: &Book, path: &str, target_width_in: Option<f32>) -> Option<(Vec<u8>, u32, u32)> {
    let asset = book.assets.get(path)?;
    let transcoded =
        media::for_target(Path::new(path), &asset.bytes, asset.metrics.kind, Target::DocxOdt, target_width_in).ok()?;
    let png_bytes = match transcoded.kind {
        MediaKind::Png => transcoded.bytes,
        MediaKind::Jpeg => {
            let img = ImageReader::with_format(Cursor::new(&transcoded.bytes), ImageFormat::Jpeg)
                .decode()
                .ok()?;
            let mut out = Cursor::new(Vec::new());
            img.write_to(&mut out, ImageFormat::Png).ok()?;
            out.into_inner()
        }
        MediaKind::Webp | MediaKind::Gif | MediaKind::Bmp | MediaKind::Tiff | MediaKind::Svg => return None,
    };
    let reader = ImageReader::with_format(Cursor::new(&png_bytes), ImageFormat::Png);
    let (w_px, h_px) = reader.into_dimensions().ok()?;
    Some((png_bytes, w_px.max(1), h_px.max(1)))
}

fn twips_to_emu(twips: i32) -> u32 {
    u32::lossy_from(twips.max(1)).saturating_mul(EMU_PER_TWIP)
}

/// Build an inline `Pic` sized to `height_em * 12 pt`, preserving aspect ratio.
pub(super) fn inline_pic(book: &Book, img: &InlineImage) -> Option<Pic> {
    let height_in = (f64::from(img.height_em.clamp(0.5, 4.0)) * BASE_PT) / 72.0;
    let asset = book.assets.get(&img.path)?;
    let aspect = f64::from(asset.metrics.width.max(1)) / f64::from(asset.metrics.height.max(1));
    let width_in = f32::lossy_from(height_in * aspect);
    let (bytes, w_px, h_px) = png_for_docx(book, &img.path, Some(width_in))?;
    let h_emu = f64::from(img.height_em.clamp(0.5, 4.0)) * BASE_PT * EMU_PER_PT;
    let w_emu = h_emu * (f64::from(w_px) / f64::from(h_px));
    Some(Pic::new_with_dimensions(bytes, w_px, h_px).size(u32::lossy_from(w_emu.round().max(1.0)), u32::lossy_from(h_emu.round().max(1.0))))
}

/// Append a block figure, plate or spread to `docx`.
pub(super) fn push_figure(
    mut docx: Docx,
    book: &Book,
    page: PageSize,
    figure: &Figure,
    mut render_blocks: impl FnMut(Docx, &[crate::manuscript::Block]) -> Docx,
) -> Docx {
    let max_w = smf::text_width(page);
    let max_h = smf::text_height(page);
    match figure {
        Figure::Block { path, alt, caption, width_pct, align } => {
            let target_w = i32::lossy_from(f64::from(max_w) * (f64::from((*width_pct).clamp(10, 100)) / 100.0));
            let target_w_in = f32::lossy_from(f64::from(target_w) / f64::from(smf::INCH));
            if let Some((bytes, w_px, h_px)) = png_for_docx(book, path, Some(target_w_in)) {
                let (w_tw, h_tw) = smf::fit_twips(w_px, h_px, target_w, max_h);
                let alignment = match align {
                    ImageAlign::Left => AlignmentType::Left,
                    ImageAlign::Center => AlignmentType::Center,
                    ImageAlign::Right => AlignmentType::Right,
                };
                let pic = Pic::new_with_dimensions(bytes, w_px, h_px).size(twips_to_emu(w_tw), twips_to_emu(h_tw));
                docx = docx.add_paragraph(
                    Paragraph::new()
                        .align(alignment)
                        .indent(Some(0), Some(SpecialIndentType::FirstLine(0)), Some(0), None)
                        .add_run(Run::new().add_image(pic)),
                );
                if let Some(cap) = caption.as_deref().filter(|c| !c.trim().is_empty()) {
                    docx = docx.add_paragraph(
                        Paragraph::new()
                            .style(style::CENTERED)
                            .add_run(Run::new().italic().add_text(smf::xml_text(cap))),
                    );
                }
            } else {
                let text = smf::image_placeholder("Illustration", alt, caption.as_deref());
                docx = docx.add_paragraph(Paragraph::new().style(style::CENTERED).add_run(Run::new().add_text(text)));
            }
        }
        Figure::Plate { image, .. } | Figure::PanoramicSpread { image, .. } => {
            let label = match figure {
                Figure::PanoramicSpread { .. } => "Two-page spread",
                Figure::Plate { .. } | Figure::Block { .. } | Figure::PairedSpread { .. } => "Plate",
            };
            docx = push_full_page_image(docx, book, max_w, max_h, label, image);
            docx = docx.add_paragraph(Paragraph::new().page_break_before(true));
        }
        Figure::PairedSpread { verso, recto, .. } => {
            for (i, side) in [verso, recto].into_iter().enumerate() {
                if i > 0 {
                    docx = docx.add_paragraph(Paragraph::new().page_break_before(true));
                }
                match side {
                    SpreadSide::Image(image) => {
                        docx = push_full_page_image(docx, book, max_w, max_h, "Plate", image);
                    }
                    SpreadSide::Text(blocks) => {
                        docx = render_blocks(docx, blocks);
                    }
                }
            }
            docx = docx.add_paragraph(Paragraph::new().page_break_before(true));
        }
    }
    docx
}

fn push_full_page_image(
    docx: Docx,
    book: &Book,
    max_w: i32,
    max_h: i32,
    label: &str,
    image: &crate::manuscript::PlateImage,
) -> Docx {
    let target_w_in = f32::lossy_from(f64::from(max_w) / f64::from(smf::INCH));
    let mut docx = docx;
    if let Some((bytes, w_px, h_px)) = png_for_docx(book, &image.path, Some(target_w_in)) {
        let cap_reserve = if image.caption.as_deref().is_some_and(|c| !c.trim().is_empty()) { 480 } else { 0 };
        let (w_tw, h_tw) = smf::fit_twips(w_px, h_px, max_w, (max_h - cap_reserve).max(smf::INCH));
        let pic = Pic::new_with_dimensions(bytes, w_px, h_px).size(twips_to_emu(w_tw), twips_to_emu(h_tw));
        docx = docx.add_paragraph(
            Paragraph::new()
                .style(style::CENTERED)
                .page_break_before(true)
                .add_run(Run::new().add_image(pic)),
        );
        if let Some(cap) = image.caption.as_deref().filter(|c| !c.trim().is_empty()) {
            docx = docx.add_paragraph(
                Paragraph::new()
                    .style(style::CENTERED)
                    .add_run(Run::new().italic().add_text(smf::xml_text(cap))),
            );
        }
    } else {
        let text = smf::image_placeholder(label, &image.alt, image.caption.as_deref());
        docx = docx.add_paragraph(
            Paragraph::new()
                .style(style::CENTERED)
                .page_break_before(true)
                .add_run(Run::new().add_text(text)),
        );
    }
    docx
}
