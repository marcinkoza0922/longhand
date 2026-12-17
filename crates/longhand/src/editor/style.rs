//! How prose looks: the hidden markers' inline tokens and highlight styles,
//! and the prose font, size, paragraph spacing and column width from
//! `[prose]` and the current layout.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::InlineTokenContext;
use gpui_kit::component::theme::Theme;
use gpui_kit::*;
use longhand_core::markdown::SpanKind;
use longhand_core::num::LossyFrom;

use super::TEXT_PADDING;
use crate::ui_state::Spacing;

/// Prose of typical letter frequencies, to measure a font's average
/// character width by: the measure counts characters, spaces included.
const MEASURE_SAMPLE: &str = "It was the best of times, it was the worst of times, it was the age of wisdom, \
                              it was the age of foolishness; she said nothing, and the harbour lights went out.";

pub(super) const TOKEN_MARKER: &str = "md-marker";
pub(super) const TOKEN_QUOTE: &str = "md-quote";
pub(super) const TOKEN_BREAK: &str = "md-scene-break";
pub(super) const TOKEN_FOOTNOTE: &str = "md-footnote";

/// How a hidden marker is drawn in place of its text.
pub(super) fn render_token(token: &InlineTokenContext, _: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    match token.token().id().as_ref() {
        TOKEN_BREAK => div()
            .w(token.available_width())
            .h(token.line_height())
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme.muted_foreground)
            .child("⁂")
            .into_any_element(),
        TOKEN_QUOTE => div()
            .w(px(18.))
            .h(token.line_height())
            .py(px(3.))
            .child(div().h_full().w(px(3.)).rounded(px(1.5)).bg(theme.border))
            .into_any_element(),
        TOKEN_FOOTNOTE => div()
            .px(px(1.))
            .text_xs()
            .text_color(theme.blue)
            .child(token.token().label().clone())
            .into_any_element(),
        // Markers take no space; layout gives every token at least 1 px.
        _ => div().w(px(0.)).into_any_element(),
    }
}

pub(crate) fn style_for(kind: SpanKind, theme: &Theme) -> Option<HighlightStyle> {
    let muted = HighlightStyle { color: Some(theme.muted_foreground), ..Default::default() };
    Some(match kind {
        SpanKind::Emphasis => HighlightStyle { font_style: Some(FontStyle::Italic), ..Default::default() },
        SpanKind::Strong | SpanKind::Heading => {
            HighlightStyle { font_weight: Some(FontWeight::BOLD), ..Default::default() }
        }
        SpanKind::Marker | SpanKind::SceneBreak | SpanKind::FootnoteDef => muted,
        SpanKind::FootnoteRef => HighlightStyle { color: Some(theme.blue), ..Default::default() },
        SpanKind::BlockQuote => return None,
    })
}

/// Rows between paragraphs, kept from a
/// tenth of a row to three rows.
pub(crate) fn paragraph_spacing(cx: &App) -> f32 {
    let spacing = Spacing::get(cx).paragraph_spacing
        .unwrap_or_else(|| cx.try_global::<crate::config::Config>().map_or(0.5, |c| c.prose.paragraph_spacing));
    if spacing.is_finite() { spacing.clamp(0.1, 3.) } else { 0.5 }
}

/// The system serif option prefers installed families over the bundled face.
const PROSE_FONTS: &[&str] = &["Noto Serif", "Literata", "Libertinus Serif", "Liberation Serif", "DejaVu Serif"];

/// The prose font: `[prose] font`, else `LONGHAND_PROSE_FONT`, else the
/// bundled book face.
pub(crate) fn prose_font(cx: &App) -> SharedString {
    use crate::assets::{BOOK_FONT, SYSTEM_SERIF};
    static ENV: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let configured = cx.global::<crate::config::Config>().prose.font.as_deref().filter(|f| !f.is_empty());
    let font = configured.or_else(|| ENV.get_or_init(|| {
        std::env::var("LONGHAND_PROSE_FONT").ok().filter(|f| !f.is_empty())
    }).as_deref());
    match font {
        None => return BOOK_FONT.into(),
        Some(SYSTEM_SERIF) => {}
        Some(name) => return name.to_owned().into(),
    }
    static FONT: std::sync::OnceLock<Option<SharedString>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        let installed = cx.text_system().all_font_names();
        PROSE_FONTS.iter().find(|f| installed.iter().any(|i| i == *f)).map(|f| SharedString::from(*f))
    })
    .clone()
    .unwrap_or_else(|| BOOK_FONT.into())
}

/// `[prose]` size, with the zoom, and line height, with sane bounds.
pub(crate) fn prose_size(cx: &App) -> (Pixels, f32) {
    let prose = &cx.global::<crate::config::Config>().prose;
    let line_height = Spacing::get(cx).line_height.unwrap_or(prose.line_height);
    (px(prose.size.clamp(8., 72.) * crate::zoom::Zoom::get(cx).factor()), line_height.clamp(1., 3.))
}

/// Choose the automatic line length at 100% so zoom scales the page with
/// the text. Leave room for panels in fullscreen and less desk in focus mode.
fn measure(focus_mode: bool, average: f32, window: &Window, cx: &App) -> f32 {
    let config = cx.global::<crate::config::Config>();
    let layout = Spacing::get(cx).measure.or(config.prose.measure);
    let automatic = |share: f32| {
        let text = f32::from(window.viewport_size().width) * share - 2. * TEXT_PADDING;
        text * crate::zoom::Zoom::get(cx).factor() / average
    };
    let usual = layout.unwrap_or(70.);
    let length = if focus_mode {
        config.focus.measure.unwrap_or_else(|| automatic(0.75).clamp(120., 170.)).max(usual)
    } else if layout.is_none() && (window.is_fullscreen() || window.is_maximized()) {
        automatic(0.55).clamp(70., 140.)
    } else {
        usual
    };
    length.clamp(20., 200.)
}

/// The width of the prose column, padding included: [`measure`] characters
/// of the prose font at the size it's drawn. A character's width is the
/// average advance over [`MEASURE_SAMPLE`], as the font draws it; half the
/// size if the font can't be measured.
pub(crate) fn prose_column_width(focus_mode: bool, window: &Window, cx: &App) -> Pixels {
    type Cache = std::collections::HashMap<(SharedString, u32), f32>;
    thread_local!(static AVERAGE: std::cell::RefCell<Cache> = Default::default());
    let (size, _) = prose_size(cx);
    let font = prose_font(cx);
    let key = (font.clone(), f32::from(size).to_bits());
    let average = AVERAGE.with(|cache| {
        *cache.borrow_mut().entry(key).or_insert_with(|| {
            let text_system = cx.text_system();
            let id = text_system.resolve_font(&gpui_kit::font(font.clone()));
            let total: f32 = MEASURE_SAMPLE
                .chars()
                .map(|c| text_system.advance(id, size, c).map_or(0., |a| f32::from(a.width)))
                .sum();
            let average = total / f32::lossy_from(MEASURE_SAMPLE.chars().count());
            if average > 0. { average } else { f32::from(size) * 0.5 }
        })
    });
    px((measure(focus_mode, average, window, cx) * average).round() + 2. * TEXT_PADDING)
}
