//! A chisel-tip pointer with the contact point at the bottom left.
//! Draw above the text without intercepting the editor's selection events.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::EditorState;
use gpui_kit::*;

use super::{ink, pen};

// Separate masks keep the outline legible on both light and dark pages.
const HALO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28">
<path d="M1 27v-6l4-4v-3L18 1l9 9-13 13h-3l-4 4z" stroke="black" stroke-width="2"/></svg>"#;
const BODY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28">
<path d="M1 27v-6l4-4v-3L18 1l9 9-13 13h-3l-4 4z"/></svg>"#;
const INK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28">
<path d="M8 14 18 4l6 6-10 10zM3 25v-3l4-4 3 3-4 4z"/></svg>"#;

pub(crate) fn marker(editor: Option<Entity<EditorState>>) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            let area = editor
                .as_ref()
                .and_then(|e| e.read(cx).text_bounds())
                .map_or(bounds, |text| text.intersect(&bounds));
            let hitbox = window.insert_hitbox(area, HitboxBehavior::Normal);
            if area.contains(&window.mouse_position()) {
                // Keep the hitbox clipped to the page, but let the pen extend
                // above its first line and over the edge of a scrolled sheet.
                let target = hitbox.clone();
                let mut pointer =
                    canvas(|_, _, _| (), move |_, (), window, cx| paint_marker(&target, window, cx)).into_any_element();
                pointer.layout_as_root(AvailableSpace::min_size(), window, cx);
                window.defer_draw(pointer, Point::default(), 0, None);
            }
            hitbox
        },
        |_, hitbox, window, _| {
            let view = window.current_view();
            let hovered = hitbox.is_hovered(window);
            let id = hitbox.id;
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
                if phase.capture() && (hovered || id.is_hovered(window)) {
                    cx.notify(view);
                }
            });
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

fn paint_marker(hitbox: &Hitbox, window: &mut Window, cx: &App) {
    if !hitbox.is_hovered(window) {
        return;
    }
    let tip = window.mouse_position();
    let edge = px(18.);
    #[cfg(target_os = "linux")]
    let (style, offset) = (CursorStyle::Hidden, point(px(-1.), px(1.) - edge));
    #[cfg(not(target_os = "linux"))]
    let (style, offset) = (CursorStyle::Crosshair, point(px(3.), -edge - px(3.)));
    let bounds = Bounds::new(tip + offset, size(edge, edge));
    for (path, mask, color) in [
        ("marker-halo", HALO, white()),
        ("marker-body", BODY, black()),
        ("marker-ink", INK, ink(pen(cx), cx.theme())),
    ] {
        if window
            .paint_svg(bounds, path.into(), Some(mask), TransformationMatrix::unit(), color, cx)
            .is_err()
        {
            window.set_cursor_style(CursorStyle::Crosshair, hitbox);
            return;
        }
    }
    window.set_cursor_style(style, hitbox);
}
