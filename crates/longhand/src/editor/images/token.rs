//! Inline image token rendering for the prose editor.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::InlineTokenContext;
use gpui_kit::*;
use longhand_core::markdown::images::{ImageSpanKind, find_images};
use longhand_core::num::LossyFrom;

use super::super::SceneEditor;
use super::super::style::{TOKEN_INLINE_IMAGE, prose_size, render_token};
use super::CachedMedia;

/// Build the token renderer that handles inline images alongside standard Markdown tokens.
pub(crate) fn render_token_with_images(
    editor: WeakEntity<SceneEditor>,
) -> impl Fn(&InlineTokenContext, &mut Window, &mut App) -> AnyElement + 'static {
    move |token, window, cx| {
        if token.token().id().as_ref() != TOKEN_INLINE_IMAGE {
            return render_token(token, window, cx);
        }
        render_inline_image_token(token, &editor, cx)
    }
}

fn render_inline_image_token(
    token: &InlineTokenContext,
    editor: &WeakEntity<SceneEditor>,
    cx: &mut App,
) -> AnyElement {
    let raw = token.token().text().as_ref();
    let parsed = find_images(raw).into_iter().next();
    let (path, alt, height_em) = match parsed.map(|s| s.kind) {
        Some(ImageSpanKind::Inline(img)) => (img.path, img.alt, img.height_em),
        Some(ImageSpanKind::Figure(longhand_core::manuscript::Figure::Block { path, alt, .. })) => {
            (path, alt, 1.0)
        }
        _ => (String::new(), token.token().label().to_string(), 1.0),
    };
    let (prose_px, _) = prose_size(cx);
    let h = px((f32::from(prose_px) * height_em).clamp(10., 96.));
    let cached = editor
        .upgrade()
        .and_then(|e| e.read(cx).images.cached(&path).cloned());
    let theme = cx.theme();
    let display_alt = if !alt.is_empty() {
        alt.clone()
    } else {
        path.rsplit('/').next().unwrap_or("image").to_owned()
    };
    let editor_click = editor.clone();
    let click_path = path.clone();

    let inner = match cached {
        Some(CachedMedia::Ready { image, metrics }) if metrics.width > 0 && metrics.height > 0 => {
            let ratio = f32::lossy_from(metrics.width) / f32::lossy_from(metrics.height);
            let w = px((f32::from(h) * ratio).clamp(8., 320.));
            div()
                .flex()
                .items_center()
                .justify_center()
                .h(h)
                .w(w)
                .child(img(image).size_full().object_fit(ObjectFit::Contain))
                .into_any_element()
        }
        Some(CachedMedia::Ready { image, .. }) => div()
            .flex()
            .items_center()
            .justify_center()
            .h(h)
            .w(h)
            .child(img(image).size_full().object_fit(ObjectFit::Contain))
            .into_any_element(),
        Some(CachedMedia::Loading) => div()
            .px_1p5()
            .h(h)
            .flex()
            .items_center()
            .rounded(px(3.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.muted)
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(display_alt)
            .into_any_element(),
        Some(CachedMedia::Missing) | None => div()
            .px_1p5()
            .h(h)
            .flex()
            .items_center()
            .gap_1()
            .rounded(px(3.))
            .border_1()
            .border_color(theme.danger.opacity(0.45))
            .bg(theme.danger.opacity(0.08))
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(display_alt)
            .into_any_element(),
    };

    div()
        .id(SharedString::from(format!("inline-img-{path}")))
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            let p = click_path.clone();
            editor_click
                .update(cx, |editor, cx| {
                    if let Some(idx) = editor
                        .images
                        .spans
                        .iter()
                        .position(|s| !s.kind.is_block() && s.kind.primary_path() == Some(p.as_str()))
                    {
                        editor.open_image_popover(idx, window, cx);
                    }
                })
                .ok();
        })
        .child(inner)
        .into_any_element()
}
