//! Typst markup for inline images, block figures, full-page plates,
//! panoramic spreads and paired spreads, plus the pure-Rust spine-slicing
//! math shared by rendering and tests.

use longhand_core::manuscript::{
    Figure, FitMode, ImageAlign, InlineImage, PlateImage, SpineMode, SpreadSide, SpreadSpine,
};
use longhand_core::media::MediaKind;
use longhand_core::num::LossyFrom as _;

use super::{Writer, lit};

/// Page geometry (in inches) used for bleed plates and panoramic spread slicing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PageGeometry {
    pub trim_w: f64,
    pub trim_h: f64,
    pub bleed: f64,
    pub gutter: f64,
    pub inside: f64,
    pub outside: f64,
    pub top: f64,
    pub bottom: f64,
    pub facing: bool,
    pub recto: bool,
    pub spread_spine: SpineMode,
}

impl Default for PageGeometry {
    fn default() -> Self {
        Self {
            trim_w: 5.5,
            trim_h: 8.5,
            bleed: 0.0,
            gutter: 0.0,
            inside: 0.8,
            outside: 0.6,
            top: 0.8,
            bottom: 0.75,
            facing: true,
            recto: true,
            spread_spine: SpineMode::Continuous,
        }
    }
}

/// Computed clip-box and image-placement lengths (in inches) for a panoramic
/// two-page spread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SpreadClip {
    pub box_w: f64,
    pub box_h: f64,
    pub draw_w: f64,
    pub draw_h: f64,
    pub dx_verso: f64,
    pub dx_recto: f64,
    pub dy: f64,
}

/// Compute exact clip-box and image-offset lengths (in inches) for a panoramic
/// spread sliced across verso and recto pages.
pub(crate) fn spread_clip_params(
    geo: &PageGeometry,
    img_w: u32,
    img_h: u32,
    fit: FitMode,
    bleed: bool,
    spine: SpreadSpine,
) -> SpreadClip {
    let mode = match spine {
        SpreadSpine::Edition => geo.spread_spine,
        SpreadSpine::Override(m) => m,
    };
    let (box_w, box_h) = if bleed {
        (geo.trim_w + geo.bleed, geo.trim_h + 2.0 * geo.bleed)
    } else {
        let inner_pad = match mode {
            SpineMode::Gutter => geo.inside + geo.gutter,
            SpineMode::Continuous | SpineMode::Overlap => 0.0,
        };
        (
            (geo.trim_w - geo.outside - inner_pad).max(0.5),
            (geo.trim_h - geo.top - geo.bottom).max(0.5),
        )
    };
    let (total_w, recto_shift) = match mode {
        SpineMode::Overlap => {
            let ov = geo.gutter.max(0.125);
            ((2.0 * box_w - ov).max(box_w), box_w - ov)
        }
        SpineMode::Continuous | SpineMode::Gutter => (2.0 * box_w, box_w),
    };
    let iw = f64::from(img_w.max(1));
    let ih = f64::from(img_h.max(1));
    let scale = match fit {
        FitMode::Contain => (total_w / iw).min(box_h / ih),
        FitMode::Cover => (total_w / iw).max(box_h / ih),
    };
    let draw_w = iw * scale;
    let draw_h = ih * scale;
    let pad_x = (total_w - draw_w) / 2.0;
    let pad_y = (box_h - draw_h) / 2.0;
    SpreadClip {
        box_w,
        box_h,
        draw_w,
        draw_h,
        dx_verso: pad_x,
        dx_recto: pad_x - recto_shift,
        dy: pad_y,
    }
}

/// Format an inch measurement for Typst markup.
fn inches(v: f64) -> String {
    format!("{v:.4}in")
}

/// Whether `figure` is a floating spread (panoramic or paired with `Placement::Float`).
pub(crate) fn is_floating_spread(figure: &Figure) -> bool {
    match figure {
        Figure::PanoramicSpread { placement, .. } | Figure::PairedSpread { placement, .. } => {
            *placement == longhand_core::manuscript::Placement::Float
        }
        Figure::Block { .. } | Figure::Plate { .. } => false,
    }
}

/// Placeholder label for Standard Manuscript Format when images aren't embedded.
fn smf_placeholder_text(label: &str, alt: &str, caption: Option<&str>) -> String {
    let desc = caption.filter(|c| !c.trim().is_empty()).unwrap_or(alt).trim();
    if desc.is_empty() { format!("[{label}]") } else { format!("[{label}: {desc}]") }
}

fn side_summary(side: &SpreadSide) -> String {
    match side {
        SpreadSide::Image(img) => {
            let desc = img.caption.as_deref().filter(|c| !c.trim().is_empty()).unwrap_or(&img.alt).trim();
            if desc.is_empty() { "image".to_owned() } else { desc.to_owned() }
        }
        SpreadSide::Text(_) => "text".to_owned(),
    }
}

impl Writer<'_> {
    pub(super) fn inline_image(&mut self, img: &InlineImage) {
        if self.manuscript && !self.include_images {
            let text = smf_placeholder_text("Image", &img.alt, None);
            self.out.push_str(&format!("#{};", lit(&text)));
            return;
        }
        if !self.book.assets.contains_key(&img.path) {
            self.missing_assets.insert(img.path.clone());
            self.out.push_str(&format!("#lh-missing-inline({})", lit(&img.alt)));
            return;
        }
        let h = f64::from(img.height_em.clamp(0.5, 4.0));
        self.out.push_str(&format!(
            "#box(height: {h:.2}em, baseline: 15%, image({}, height: 100%))",
            lit(&img.path)
        ));
    }

    pub(super) fn figure(&mut self, figure: &Figure) {
        if self.manuscript && !self.include_images {
            self.smf_figure_placeholder(figure);
            return;
        }
        match figure {
            Figure::Block { path, alt, caption, width_pct, align } => {
                if !self.book.assets.contains_key(path) {
                    self.missing_assets.insert(path.clone());
                    self.out.push_str(&format!("#lh-missing({}, {})", lit(alt), lit(path)));
                    return;
                }
                let text_w = (self.geo.trim_w - self.geo.inside - self.geo.outside - self.geo.gutter).max(0.5);
                let printed_w = text_w * f64::from((*width_pct).clamp(10, 100)) / 100.0;
                self.check_dpi(path, printed_w);
                let align = match align {
                    ImageAlign::Left => "left",
                    ImageAlign::Center => "center",
                    ImageAlign::Right => "right",
                };
                let cap = caption.as_deref().map_or_else(|| "none".to_owned(), lit);
                self.out.push_str(&format!(
                    "#lh-figure({}, width: {}%, align: {align}, caption: {cap})",
                    lit(path),
                    (*width_pct).clamp(10, 100),
                ));
            }
            Figure::Plate { image, .. } => {
                self.emit_plate(image, true);
            }
            Figure::PanoramicSpread { image, spine, .. } => {
                self.emit_panoramic_spread(image, *spine);
            }
            Figure::PairedSpread { verso, recto, .. } => {
                self.emit_paired_spread(verso, recto);
            }
        }
    }

    /// Emit a chapter-opening verso plate before `#pagebreak(to: "odd")`.
    pub(super) fn emit_facing_opening_plate(&mut self, image: &PlateImage) {
        self.line("\n#pagebreak(to: \"even\", weak: true)");
        self.emit_plate(image, false);
    }

    pub(super) fn emit_plate(&mut self, image: &PlateImage, break_before: bool) {
        if break_before {
            self.line("#pagebreak(weak: true)");
        }
        self.line("#metadata(none) <lh-plate>");
        if !self.book.assets.contains_key(&image.path) {
            self.missing_assets.insert(image.path.clone());
            self.line(&format!("#lh-missing({}, {})", lit(&image.alt), lit(&image.path)));
            self.line("#pagebreak()");
            return;
        }
        let printed_w = if image.bleed && !self.manuscript {
            self.geo.trim_w + self.geo.bleed
        } else {
            (self.geo.trim_w - self.geo.inside - self.geo.outside - self.geo.gutter).max(0.5)
        };
        self.check_dpi(&image.path, printed_w);
        let fit = match image.fit {
            FitMode::Contain => "\"contain\"",
            FitMode::Cover => "\"cover\"",
        };
        if image.bleed && !self.manuscript {
            self.line(&format!(
                "#lh-plate-bleed({}, fit: {fit})",
                lit(&image.path)
            ));
        } else {
            let cap = image.caption.as_deref().map_or_else(|| "none".to_owned(), lit);
            self.line(&format!(
                "#lh-plate({}, fit: {fit}, caption: {cap})",
                lit(&image.path)
            ));
        }
        self.line("#pagebreak()");
    }

    pub(super) fn emit_panoramic_spread(&mut self, image: &PlateImage, spine: SpreadSpine) {
        if !self.geo.facing {
            self.warnings.push("Two-page spreads print as single pages while Facing pages is off.".to_owned());
            self.emit_plate(image, true);
            return;
        }
        let Some(asset) = self.book.assets.get(&image.path) else {
            self.missing_assets.insert(image.path.clone());
            self.line("#pagebreak(to: \"even\", weak: true)");
            self.line("#metadata(none) <lh-spread>");
            self.line(&format!("#lh-missing({}, {})", lit(&image.alt), lit(&image.path)));
            self.line("#pagebreak()");
            return;
        };
        let clip = spread_clip_params(
            &self.geo,
            asset.metrics.width,
            asset.metrics.height,
            image.fit,
            image.bleed,
            spine,
        );
        self.check_dpi(&image.path, clip.draw_w);
        self.line("#pagebreak(to: \"even\", weak: true)");
        for (is_verso, dx) in [(true, clip.dx_verso), (false, clip.dx_recto)] {
            self.line("#metadata(none) <lh-spread>");
            let (ox, oy) = if image.bleed {
                let dx_place = if is_verso {
                    -self.geo.bleed - self.geo.outside
                } else {
                    -(self.geo.inside + self.geo.gutter)
                };
                (dx_place, -self.geo.bleed - self.geo.top)
            } else {
                let mode = match spine {
                    SpreadSpine::Edition => self.geo.spread_spine,
                    SpreadSpine::Override(m) => m,
                };
                let dx_place = match (mode, is_verso) {
                    (SpineMode::Gutter, _) => 0.0,
                    (SpineMode::Continuous | SpineMode::Overlap, true) => 0.0,
                    (SpineMode::Continuous | SpineMode::Overlap, false) => -(self.geo.inside + self.geo.gutter),
                };
                (dx_place, 0.0)
            };
            self.line(&format!(
                "#lh-spread-half({}, box-w: {}, box-h: {}, draw-w: {}, draw-h: {}, dx: {}, dy: {}, place-x: {}, place-y: {})",
                lit(&image.path),
                inches(clip.box_w),
                inches(clip.box_h),
                inches(clip.draw_w),
                inches(clip.draw_h),
                inches(dx),
                inches(clip.dy),
                inches(ox),
                inches(oy),
            ));
            self.line("#pagebreak()");
        }
    }

    fn check_dpi(&mut self, path: &str, printed_width_in: f64) {
        if self.manuscript || printed_width_in <= 0.0 {
            return;
        }
        let Some(asset) = self.book.assets.get(path) else { return };
        if asset.metrics.kind == MediaKind::Svg {
            return;
        }
        let dpi = f64::from(asset.metrics.width) / printed_width_in;
        if dpi < 300.0 {
            let rounded = u32::lossy_from(dpi.round().max(0.0));
            let level = if dpi < 150.0 { "Caution: " } else { "" };
            self.warnings.push(format!(
                "{level}`{path}` prints at {rounded} DPI in {} (300 DPI recommended for print).",
                self.edition_name
            ));
        }
    }

    fn emit_paired_spread(&mut self, verso: &SpreadSide, recto: &SpreadSide) {
        let idx = self.paired_count;
        self.paired_count += 1;
        let id = format!("{idx}");
        if self.geo.facing {
            self.line("#pagebreak(to: \"even\", weak: true)");
        } else {
            self.line("#pagebreak(weak: true)");
        }
        self.line(&format!("#metadata({}) <lh-paired-start>", lit(&id)));
        self.line("#metadata(none) <lh-spread>");
        self.emit_spread_side(verso);
        self.line("#pagebreak()");
        self.line(&format!("#metadata({}) <lh-paired-mid>", lit(&id)));
        self.line("#metadata(none) <lh-spread>");
        self.emit_spread_side(recto);
        self.line(&format!("#metadata({}) <lh-paired-end>", lit(&id)));
        self.line("#pagebreak()");
    }

    fn emit_spread_side(&mut self, side: &SpreadSide) {
        match side {
            SpreadSide::Image(img) => {
                if !self.book.assets.contains_key(&img.path) {
                    self.missing_assets.insert(img.path.clone());
                    self.line(&format!("#lh-missing({}, {})", lit(&img.alt), lit(&img.path)));
                    return;
                }
                let printed_w = if img.bleed && !self.manuscript {
                    self.geo.trim_w + self.geo.bleed
                } else {
                    (self.geo.trim_w - self.geo.inside - self.geo.outside - self.geo.gutter).max(0.5)
                };
                self.check_dpi(&img.path, printed_w);
                let fit = match img.fit {
                    FitMode::Contain => "\"contain\"",
                    FitMode::Cover => "\"cover\"",
                };
                if img.bleed && !self.manuscript {
                    self.line(&format!("#lh-plate-bleed({}, fit: {fit})", lit(&img.path)));
                } else {
                    let cap = img.caption.as_deref().map_or_else(|| "none".to_owned(), lit);
                    self.line(&format!("#lh-plate({}, fit: {fit}, caption: {cap})", lit(&img.path)));
                }
            }
            SpreadSide::Text(blocks) => {
                self.line("#block(width: 100%, height: 100%)[");
                self.line("#set par(first-line-indent: 0pt)");
                self.blocks(blocks);
                self.line("]");
            }
        }
    }

    fn smf_figure_placeholder(&mut self, figure: &Figure) {
        match figure {
            Figure::Block { alt, caption, .. } => {
                let text = smf_placeholder_text("Illustration", alt, caption.as_deref());
                self.line(&format!("#lh-centered({})", lit(&text)));
            }
            Figure::Plate { image, .. } => {
                let text = smf_placeholder_text("Plate", &image.alt, image.caption.as_deref());
                self.line(&format!("#lh-centered({})", lit(&text)));
            }
            Figure::PanoramicSpread { image, .. } => {
                let text = smf_placeholder_text("Two-page spread", &image.alt, image.caption.as_deref());
                self.line(&format!("#lh-centered({})", lit(&text)));
            }
            Figure::PairedSpread { verso, recto, .. } => {
                let text = format!("[Two-page spread: {} / {}]", side_summary(verso), side_summary(recto));
                self.line(&format!("#lh-centered({})", lit(&text)));
                for side in [verso, recto] {
                    if let SpreadSide::Text(blocks) = side {
                        self.blocks(blocks);
                    }
                }
            }
        }
    }
}