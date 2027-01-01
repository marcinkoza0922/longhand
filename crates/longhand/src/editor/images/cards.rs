//! Frame-synced overlay cards for block figures, full-page plates, panoramic
//! spreads, and paired spreads inside the prose editor.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::markdown::images::ImageSpanKind;
use longhand_core::manuscript::{Block, Figure, FitMode, ImageAlign, Inline, Placement, PlateImage, SpreadSide};

use super::super::{SceneEditor, TEXT_PADDING};
use super::{CachedMedia, card_height_px};

fn pill(label: impl Into<SharedString>, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .px_1p5()
        .py(px(1.))
        .rounded(px(4.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background.opacity(0.92))
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(label.into())
}

fn thumbnail(
    cached: Option<&CachedMedia>,
    alt: &str,
    path: &str,
    fit: FitMode,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let label = if !alt.is_empty() {
        alt.to_owned()
    } else {
        path.rsplit('/').next().unwrap_or("Missing image").to_owned()
    };
    match cached {
        Some(CachedMedia::Ready { image, .. }) => img(image.clone())
            .size_full()
            .object_fit(match fit {
                FitMode::Contain => ObjectFit::Contain,
                FitMode::Cover => ObjectFit::Cover,
            })
            .into_any_element(),
        Some(CachedMedia::Loading) => div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.muted)
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(format!("Loading {label}…"))
            .into_any_element(),
        Some(CachedMedia::Missing) | None => div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(theme.danger.opacity(0.45))
            .bg(theme.danger.opacity(0.06))
            .text_xs()
            .text_color(theme.muted_foreground)
            .px_2()
            .child(format!("Missing: {label}"))
            .into_any_element(),
    }
}

fn action_bar(
    index: usize,
    range: std::ops::Range<usize>,
    edit_text_line: Option<usize>,
    editor: WeakEntity<SceneEditor>,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let edit_editor = editor.clone();
    let remove_editor = editor.clone();
    let remove_range = range.clone();
    h_flex()
        .gap_1()
        .px_1()
        .py(px(2.))
        .rounded(px(5.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background.opacity(0.95))
        .when_some(edit_text_line, |bar, line| {
            let text_editor = editor.clone();
            bar.child(
                Button::new(SharedString::from(format!("img-edit-text-{index}")))
                    .xsmall()
                    .ghost()
                    .label("Edit text")
                    .on_click(move |_, window, cx| {
                        text_editor
                            .update(cx, |ed, cx| ed.reveal_spread_text(line, window, cx))
                            .ok();
                    }),
            )
        })
        .child(
            Button::new(SharedString::from(format!("img-edit-{index}")))
                .xsmall()
                .ghost()
                .label("Edit")
                .on_click(move |_, window, cx| {
                    edit_editor
                        .update(cx, |ed, cx| ed.open_image_popover(index, window, cx))
                        .ok();
                }),
        )
        .child(
            Button::new(SharedString::from(format!("img-remove-{index}")))
                .xsmall()
                .ghost()
                .label("Remove")
                .on_click(move |_, window, cx| {
                    remove_editor
                        .update(cx, |ed, cx| ed.remove_image_at(remove_range.clone(), window, cx))
                        .ok();
                }),
        )
}

fn plain_excerpt(blocks: &[Block]) -> String {
    let mut parts = Vec::new();
    for block in blocks {
        match block {
            Block::Paragraph(inlines) | Block::Heading { content: inlines, .. } => {
                let mut s = String::new();
                collect_text(inlines, &mut s);
                if !s.is_empty() {
                    parts.push(s);
                }
            }
            Block::Quote(inner) | Block::Centered(inner) => parts.push(plain_excerpt(inner)),
            Block::Raw(t) => parts.push(t.clone()),
            Block::VisibleBreak | Block::SceneBreak => parts.push("⁂".to_owned()),
            Block::Image(_) => parts.push("[Image]".to_owned()),
        }
    }
    parts.join(" ")
}

fn collect_text(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text(t) | Inline::Raw(t) => out.push_str(t),
            Inline::Emphasis(c)
            | Inline::Strong(c)
            | Inline::SmallCaps(c)
            | Inline::Styled(_, _, c) => collect_text(c, out),
            Inline::Image(img) => out.push_str(&img.alt),
            Inline::LineBreak => out.push(' '),
            Inline::Note(_) => {}
        }
    }
}

fn spread_side_view(side: &SpreadSide, editor: &SceneEditor, cx: &App) -> AnyElement {
    let theme = cx.theme();
    match side {
        SpreadSide::Image(PlateImage { path, alt, fit, .. }) => div()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(theme.muted.opacity(0.4))
            .child(thumbnail(editor.images.cached(path), alt, path, *fit, cx))
            .into_any_element(),
        SpreadSide::Text(blocks) => {
            let excerpt = plain_excerpt(blocks);
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .p_3()
                .overflow_hidden()
                .bg(theme.background)
                .text_sm()
                .text_color(theme.foreground)
                .child(if excerpt.is_empty() {
                    "Empty text side".to_owned()
                } else {
                    excerpt
                })
                .into_any_element()
        }
    }
}

/// Build frame-synced overlay cards for every concealed block image in the editor.
pub(crate) fn render_image_cards(
    editor: &SceneEditor,
    editor_weak: WeakEntity<SceneEditor>,
    cx: &App,
) -> Option<AnyElement> {
    let has_blocks = editor
        .images
        .spans
        .iter()
        .any(|s| s.kind.is_block() && editor.images.revealed_spread != Some(s.lines.start));
    if !has_blocks {
        return None;
    }
    let state = editor.state.clone();
    let theme = cx.theme();
    let border = theme.border;
    let card_bg = theme.muted.opacity(0.32);
    let muted_fg = theme.muted_foreground;
    let mut entries: Vec<(std::ops::Range<usize>, f32, AnyElement)> = Vec::new();
    for (index, span) in editor.images.spans.iter().enumerate() {
        if !span.kind.is_block() || editor.images.revealed_spread == Some(span.lines.start) {
            continue;
        }
        let approx_h = card_height_px(&span.kind, 520., &editor.images);
        let edit_editor = editor_weak.clone();
        let card = match &span.kind {
            ImageSpanKind::Inline(_) => continue,
            ImageSpanKind::Figure(Figure::Block { path, alt, caption, width_pct, align }) => {
                let justify = match align {
                    ImageAlign::Left => div().justify_start(),
                    ImageAlign::Center => div().justify_center(),
                    ImageAlign::Right => div().justify_end(),
                };
                let pct = f32::from(*width_pct) / 100.;
                let card_inner = v_flex()
                    .w(relative(pct))
                    .h_full()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border)
                    .bg(card_bg)
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        edit_editor
                            .update(cx, |ed, cx| ed.open_image_popover(index, window, cx))
                            .ok();
                    })
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(thumbnail(editor.images.cached(path), alt, path, FitMode::Contain, cx))
                            .child(
                                div()
                                    .absolute()
                                    .top_1p5()
                                    .right_1p5()
                                    .child(action_bar(index, span.range.clone(), None, editor_weak.clone(), cx)),
                            ),
                    )
                    .when_some(caption.as_ref().filter(|c| !c.is_empty()), |box_el, cap| {
                        box_el.child(
                            div()
                                .px_2()
                                .py_1()
                                .text_xs()
                                .text_color(muted_fg)
                                .text_center()
                                .truncate()
                                .child(cap.clone()),
                        )
                    });
                justify.w_full().h_full().flex().child(card_inner).into_any_element()
            }
            ImageSpanKind::Figure(Figure::Plate { image, facing_opening, .. }) => {
                let badge = if *facing_opening { "Facing opening" } else { "Plate" };
                v_flex()
                    .w_full()
                    .h_full()
                    .items_center()
                    .child(
                        div()
                            .relative()
                            .h_full()
                            .w(px(190.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(border)
                            .bg(card_bg)
                            .overflow_hidden()
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                edit_editor
                                    .update(cx, |ed, cx| ed.open_image_popover(index, window, cx))
                                    .ok();
                            })
                            .child(thumbnail(
                                editor.images.cached(&image.path),
                                &image.alt,
                                &image.path,
                                image.fit,
                                cx,
                            ))
                            .child(div().absolute().top_1p5().left_1p5().child(pill(badge, cx)))
                            .child(
                                div()
                                    .absolute()
                                    .top_1p5()
                                    .right_1p5()
                                    .child(action_bar(index, span.range.clone(), None, editor_weak.clone(), cx)),
                            ),
                    )
                    .into_any_element()
            }
            ImageSpanKind::Figure(Figure::PanoramicSpread { image, placement, .. }) => {
                let badge = match placement {
                    Placement::Float => "Spread · Float",
                    Placement::Break => "Spread · Break",
                };
                div()
                    .relative()
                    .w_full()
                    .h_full()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border)
                    .bg(card_bg)
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        edit_editor
                            .update(cx, |ed, cx| ed.open_image_popover(index, window, cx))
                            .ok();
                    })
                    .child(thumbnail(
                        editor.images.cached(&image.path),
                        &image.alt,
                        &image.path,
                        image.fit,
                        cx,
                    ))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(relative(0.5))
                            .w(px(1.))
                            .bg(border),
                    )
                    .child(div().absolute().top_1p5().left_1p5().child(pill(badge, cx)))
                    .child(
                        div()
                            .absolute()
                            .top_1p5()
                            .right_1p5()
                            .child(action_bar(index, span.range.clone(), None, editor_weak.clone(), cx)),
                    )
                    .into_any_element()
            }
            ImageSpanKind::Figure(Figure::PairedSpread { verso, recto, placement }) => {
                let has_text = matches!(verso, SpreadSide::Text(_)) || matches!(recto, SpreadSide::Text(_));
                let badge = match placement {
                    Placement::Float => "Paired · Float",
                    Placement::Break => "Paired · Break",
                };
                div()
                    .relative()
                    .w_full()
                    .h_full()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border)
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        edit_editor
                            .update(cx, |ed, cx| ed.open_image_popover(index, window, cx))
                            .ok();
                    })
                    .child(
                        h_flex()
                            .size_full()
                            .child(spread_side_view(verso, editor, cx))
                            .child(div().w(px(1.)).h_full().bg(border))
                            .child(spread_side_view(recto, editor, cx)),
                    )
                    .child(div().absolute().top_1p5().left_1p5().child(pill(badge, cx)))
                    .child(div().absolute().top_1p5().right_1p5().child(action_bar(
                        index,
                        span.range.clone(),
                        has_text.then_some(span.lines.start),
                        editor_weak.clone(),
                        cx,
                    )))
                    .into_any_element()
            }
        };
        entries.push((span.range.clone(), approx_h, card));
    }

    Some(
        canvas(
            move |bounds, window, cx| {
                let mut laid_out = Vec::new();
                for (range, approx_h, mut card) in entries {
                    let Some(start_b) = state.read(cx).range_to_bounds(&(range.start..range.start)) else {
                        continue;
                    };
                    let width = (bounds.size.width - px(2. * TEXT_PADDING)).max(px(120.));
                    let height = px(approx_h);
                    if start_b.top() + height < bounds.top() || start_b.top() > bounds.bottom() {
                        continue;
                    }
                    card.layout_as_root(
                        size(AvailableSpace::Definite(width), AvailableSpace::Definite(height)),
                        window,
                        cx,
                    );
                    let origin = point(bounds.left() + px(TEXT_PADDING), start_b.top());
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        card.prepaint_at(origin, window, cx);
                    });
                    laid_out.push(card);
                }
                laid_out
            },
            |bounds, cards, window, cx| {
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    for mut card in cards {
                        card.paint(window, cx);
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element(),
    )
}
