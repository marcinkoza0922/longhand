//! Pointer feedback shared by the corkboard and outline.

use std::time::Duration;

use gpui_kit::*;

const TRANSITION: Duration = Duration::from_millis(120);

pub(super) fn card(card: Stateful<Div>, accent: Hsla) -> Stateful<Div> {
    card.hover_scale(1.02, TRANSITION).hover(move |style| {
        style.shadow(vec![BoxShadow::new(px(0.), px(0.), accent.opacity(0.36)).blur_radius(px(9.))])
    })
}

pub(super) fn row(row: Stateful<Div>, accent: Hsla, fill: Option<Hsla>) -> Stateful<Div> {
    row.hover(move |style| {
        let glow = BoxShadow::new(px(0.), px(0.), accent.opacity(0.24)).blur_radius(px(6.)).inset();
        let style = style.shadow(vec![glow]);
        if let Some(color) = fill { style.bg(color) } else { style }
    })
}

pub(super) fn preview(preview: Div, window: &Window) -> impl IntoElement {
    let pointer = window.mouse_position();
    let animation = Animation::new(TRANSITION).with_easing(|t| 1. - (1. - t).powi(2));
    preview.with_animation("drag-preview", animation, move |preview, progress| {
        preview.paint_scale(1. - 0.05 * progress, pointer)
    })
}
