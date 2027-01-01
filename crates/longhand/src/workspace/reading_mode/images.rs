//! Rendering manuscript figures, full-page plates, panoramic spreads, and
//! paired spreads inside Reading mode.

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::manuscript::{Block, Figure, FitMode, ImageAlign, Inline, PlateImage, SpreadSide};
use longhand_core::media::{self, MediaKind, Target};

use super::ReadingColors;

/// Decode loaded `BookAsset` entries into GPUI images keyed by `media/...` path.
pub(super) fn decode_assets(
    assets: &BTreeMap<String, longhand_core::manuscript::BookAsset>,
) -> BTreeMap<String, Arc<Image>> {
    let mut out = BTreeMap::new();
    for (path, asset) in assets {
        let (format, data) = match asset.metrics.kind {
            MediaKind::Png => (ImageFormat::Png, asset.bytes.clone()),
            MediaKind::Jpeg => (ImageFormat::Jpeg, asset.bytes.clone()),
            MediaKind::Webp => (ImageFormat::Webp, asset.bytes.clone()),
            MediaKind::Gif => (ImageFormat::Gif, asset.bytes.clone()),
            MediaKind::Svg => (ImageFormat::Svg, asset.bytes.clone()),
            MediaKind::Bmp | MediaKind::Tiff => {
                match media::for_target(
                    std::path::Path::new(path),
                    &asset.bytes,
                    asset.metrics.kind,
                    Target::Typst,
                    None,
                ) {
                    Ok(t) => (ImageFormat::Png, t.bytes),
                    Err(_) => continue,
                }
            }
        };
        out.insert(path.clone(), Arc::new(Image::from_bytes(format, data)));
    }
    out
}

fn image_box(
    assets: &BTreeMap<String, Arc<Image>>,
    path: &str,
    alt: &str,
    fit: FitMode,
    colors: ReadingColors,
) -> AnyElement {
    if let Some(image) = assets.get(path) {
        img(image.clone())
            .size_full()
            .object_fit(match fit {
                FitMode::Contain => ObjectFit::Contain,
                FitMode::Cover => ObjectFit::Cover,
            })
            .into_any_element()
    } else {
        let label = if !alt.is_empty() {
            alt.to_owned()
        } else {
            path.rsplit('/').next().unwrap_or("Missing image").to_owned()
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(colors.border)
            .text_xs()
            .text_color(colors.muted)
            .child(format!("[{label}]"))
            .into_any_element()
    }
}

fn side_text(blocks: &[Block]) -> String {
    let mut parts = Vec::new();
    for block in blocks {
        match block {
            Block::Paragraph(inlines) | Block::Heading { content: inlines, .. } => {
                let mut s = String::new();
                collect_inline_text(inlines, &mut s);
                if !s.is_empty() {
                    parts.push(s);
                }
            }
            Block::Quote(inner) | Block::Centered(inner) => parts.push(side_text(inner)),
            Block::Raw(t) => parts.push(t.clone()),
            Block::VisibleBreak | Block::SceneBreak => parts.push("⁂".to_owned()),
            Block::Image(_) => parts.push("[Image]".to_owned()),
        }
    }
    parts.join("\n\n")
}

fn collect_inline_text(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text(t) | Inline::Raw(t) => out.push_str(t),
            Inline::Emphasis(c)
            | Inline::Strong(c)
            | Inline::SmallCaps(c)
            | Inline::Styled(_, _, c) => collect_inline_text(c, out),
            Inline::Image(img) => out.push_str(&img.alt),
            Inline::LineBreak => out.push(' '),
            Inline::Note(_) => {}
        }
    }
}

fn paired_side(
    assets: &BTreeMap<String, Arc<Image>>,
    side: &SpreadSide,
    colors: ReadingColors,
    wide: bool,
) -> AnyElement {
    match side {
        SpreadSide::Image(PlateImage { path, alt, fit, .. }) => div()
            .when(wide, |d| d.flex_1().min_w_0().h_full())
            .when(!wide, |d| d.w_full().h(px(140.)))
            .overflow_hidden()
            .child(image_box(assets, path, alt, *fit, colors))
            .into_any_element(),
        SpreadSide::Text(blocks) => div()
            .when(wide, |d| d.flex_1().min_w_0().h_full())
            .when(!wide, |d| d.w_full())
            .p_3()
            .overflow_hidden()
            .text_sm()
            .text_color(colors.ink)
            .child(side_text(blocks))
            .into_any_element(),
    }
}

/// Render a `Figure` inside Reading mode's column.
pub(super) fn render_figure(
    figure: &Figure,
    assets: &BTreeMap<String, Arc<Image>>,
    width: Pixels,
    colors: ReadingColors,
) -> AnyElement {
    let wide = width >= px(520.);
    match figure {
        Figure::Block { path, alt, caption, width_pct, align } => {
            let justify = match align {
                ImageAlign::Left => div().justify_start(),
                ImageAlign::Center => div().justify_center(),
                ImageAlign::Right => div().justify_end(),
            };
            let pct = f32::from(*width_pct) / 100.;
            justify
                .w_full()
                .flex()
                .py_2()
                .child(
                    v_flex()
                        .w(relative(pct))
                        .gap_1()
                        .child(
                            div()
                                .w_full()
                                .h(px(180.))
                                .overflow_hidden()
                                .child(image_box(assets, path, alt, FitMode::Contain, colors)),
                        )
                        .when_some(caption.as_ref().filter(|c| !c.is_empty()), |col, cap| {
                            col.child(
                                div()
                                    .text_xs()
                                    .text_color(colors.muted)
                                    .text_center()
                                    .child(cap.clone()),
                            )
                        }),
                )
                .into_any_element()
        }
        Figure::Plate { image, .. } | Figure::PanoramicSpread { image, .. } => v_flex()
            .w_full()
            .py_2()
            .gap_1()
            .child(
                div()
                    .w_full()
                    .h(px(220.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(colors.border)
                    .child(image_box(assets, &image.path, &image.alt, image.fit, colors)),
            )
            .when_some(image.caption.as_ref().filter(|c| !c.is_empty()), |col, cap| {
                col.child(
                    div()
                        .text_xs()
                        .text_color(colors.muted)
                        .text_center()
                        .child(cap.clone()),
                )
            })
            .into_any_element(),
        Figure::PairedSpread { verso, recto, .. } => {
            let container = if wide {
                h_flex()
                    .w_full()
                    .h(px(200.))
                    .border_1()
                    .border_color(colors.border)
                    .overflow_hidden()
                    .child(paired_side(assets, verso, colors, true))
                    .child(div().w(px(1.)).h_full().bg(colors.border))
                    .child(paired_side(assets, recto, colors, true))
                    .into_any_element()
            } else {
                v_flex()
                    .w_full()
                    .gap_2()
                    .border_1()
                    .border_color(colors.border)
                    .overflow_hidden()
                    .child(paired_side(assets, verso, colors, false))
                    .child(div().h(px(1.)).w_full().bg(colors.border))
                    .child(paired_side(assets, recto, colors, false))
                    .into_any_element()
            };
            div().w_full().py_2().child(container).into_any_element()
        }
    }
}
