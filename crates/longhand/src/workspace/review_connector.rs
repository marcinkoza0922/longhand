//! Paint the active Review preview across the editor and inspector.

use super::Workspace;
use gpui_base::input::RangeLocation;
use gpui_kit::*;

impl Workspace {
    pub(super) fn review_connector(&self, cx: &App) -> Option<impl IntoElement> {
        let (key, weak) = self.review_hover.as_ref()?;
        let editor = weak.upgrade()?;
        if self
            .annotated_editor(cx)
            .or_else(|| self.prose_editor(cx))
            .as_ref()
            != Some(&editor)
        {
            return None;
        }
        let inspector = self.inspector.clone();
        let key = key.clone();
        // Read both children at paint time so scrolling either pane updates
        // the connector even when the workspace itself hasn't rerendered.
        Some(
            canvas(
                |_, _, _| (),
                move |_, (), window, cx| {
                    let Some((start, color)) = inspector.read(cx).preview_origin(&key) else {
                        return;
                    };
                    let editor = editor.read(cx);
                    let ranges = editor.review_highlights(cx);
                    let Some(range) = ranges.first() else { return };
                    let state = editor.state().read(cx);
                    if let (Some(viewport), Some(location)) =
                        (state.text_bounds(), state.range_location(range))
                    {
                        paint_connector(start, color, viewport, location, window);
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
    }
}

fn paint_connector(
    start: Point<Pixels>,
    color: Hsla,
    viewport: Bounds<Pixels>,
    location: RangeLocation,
    window: &mut Window,
) {
    let mut line = PathBuilder::stroke(px(1.5));
    line.move_to(start);
    match location {
        RangeLocation::Visible(fragment) => {
            let end = point(fragment.right(), fragment.center().y);
            let rail = (viewport.right() - px(12.)).max(end.x).min(start.x);
            let half = (end.y - start.y) * 0.5;
            let bend = half.clamp(px(-24.), px(24.));
            line.cubic_bezier_to(
                point(rail, start.y + bend),
                point(rail, start.y),
                point(rail, start.y),
            );
            line.line_to(point(rail, end.y - bend));
            line.cubic_bezier_to(end, point(rail, end.y), point(rail, end.y));
            let dot = Bounds::centered_at(end, size(px(5.), px(5.)));
            window.paint_quad(fill(dot, color.opacity(0.55)).corner_radii(px(2.5)));
        }
        RangeLocation::Above(x) | RangeLocation::Below(x) => {
            let up = matches!(location, RangeLocation::Above(_));
            let y = if up {
                viewport.top() + px(5.)
            } else {
                viewport.bottom() - px(5.)
            };
            let offset = if up { px(7.) } else { px(-7.) };
            let tip = point(
                x.clamp(viewport.left() + px(5.), viewport.right() - px(5.)),
                y,
            );
            let base = tip + point(px(0.), offset);
            let rail = viewport.right() - px(12.);
            let bend = if up { px(24.) } else { px(-24.) };
            line.cubic_bezier_to(
                point(rail, start.y - bend),
                point(rail, start.y),
                point(rail, start.y),
            );
            line.line_to(point(rail, base.y + bend));
            line.cubic_bezier_to(base, point(rail, base.y), point(tip.x, base.y + offset));
            line.line_to(tip);
            let mut arrow = PathBuilder::fill();
            arrow.add_polygon(
                &[
                    tip,
                    base + point(px(-4.), px(0.)),
                    base + point(px(4.), px(0.)),
                ],
                true,
            );
            if let Ok(path) = arrow.build() {
                window.paint_path(path, color.opacity(0.65));
            }
        }
    }
    if let Ok(path) = line.build() {
        window.paint_path(path, color.opacity(0.35));
    }
}
