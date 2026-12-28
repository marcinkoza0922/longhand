//! Issues column budgets and per-view divider preferences.
use super::*;
use gpui_kit::component::ActiveTheme as _;

const HANDLE: f32 = 1.;
#[derive(Default)]
pub(super) struct Preferences {
    medium: Option<f32>,
    wide: Option<f32>,
    detail: Option<f32>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Layout {
    pub list: Pixels,
    pub detail: Option<Pixels>,
    pub narrow: bool,
    rem: Pixels,
    available: f32,
}

impl Preferences {
    pub fn layout(&self, width: Pixels, rem: Pixels) -> Layout {
        let total = width / rem;
        let available = (width - px(HANDLE)) / rem;
        let mut layout = Layout {
            rem,
            available,
            narrow: width < rem * 38.1 || available < 38.,
            ..Layout::default()
        };
        if layout.narrow {
            return layout;
        }
        let wide = available - px(HANDLE) / rem;
        if width >= rem * 84. && wide >= 68. {
            layout.available = wide;
            let list = self.wide.unwrap_or(22.).clamp(16., 28_f32.min(wide - 52.));
            layout.list = rem * list;
            layout.detail = Some(rem * self.detail.unwrap_or(28.).clamp(22., wide - list - 30.));
        } else {
            layout.list = rem
                * self
                    .medium
                    .unwrap_or(total * 0.38)
                    .clamp(16., 28_f32.min(available - 22.));
        }
        layout
    }

    fn resize(&mut self, layout: Layout, detail: bool, delta: f32) {
        let list = layout.list / layout.rem;
        if let Some(width) = layout.detail {
            let current = width / layout.rem;
            if detail {
                self.detail = Some((current + delta).clamp(22., layout.available - list - 30.));
            } else {
                self.wide =
                    Some((list + delta).clamp(16., 28_f32.min(layout.available - current - 30.)));
            }
        } else if !layout.narrow && !detail {
            self.medium = Some((list + delta).clamp(16., 28_f32.min(layout.available - 22.)));
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct DividerDrag {
    detail: bool,
    layout: Layout,
    start: Pixels,
}

struct Divider(EntityId);

impl Render for Divider {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl IssuesView {
    pub(super) fn divider(&self, detail: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let layout = self.layout;
        let owner = cx.entity_id();
        let border = cx.theme().border;
        let accent = cx.theme().primary;
        div()
            .w(px(HANDLE))
            .h_full()
            .flex_none()
            .relative()
            .bg(border)
            .child(
                div()
                    .id(if detail {
                        "source-divider"
                    } else {
                        "list-divider"
                    })
                    .absolute()
                    .debug_selector(move || if detail { "source-divider" } else { "list-divider" }.into())
                    .left(px(-2.))
                    .w(px(5.))
                    .h_full()
                    .cursor(CursorStyle::ResizeLeftRight)
                    .hover(move |d| d.bg(accent))
                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, _, _| {
                        this.divider_drag = Some(DividerDrag {
                            detail,
                            layout,
                            start: event.position.x,
                        });
                    }))
                    .on_drag(Divider(owner), |drag, _, _, cx| cx.new(|_| Divider(drag.0)))
                    .on_drag_move(cx.listener(
                        move |this, event: &DragMoveEvent<Divider>, _, cx| {
                            if event.drag(cx).0 == owner
                                && let Some(drag) = this.divider_drag
                                && drag.detail == detail
                            {
                                let delta = (event.event.position.x - drag.start) / drag.layout.rem;
                                this.preferences.resize(drag.layout, detail, delta);
                                cx.notify();
                            }
                        },
                    )),
            )
    }
}

#[::core::prelude::v1::test]
fn thresholds_and_preferences() {
    for rem in [px(16.), px(24.)] {
        let mut prefs = Preferences::default();
        let at = |prefs: &Preferences, width| prefs.layout(rem * width, rem);
        assert!(at(&prefs, 38.).narrow);
        assert!(!at(&prefs, 38.1).narrow);
        assert!(at(&prefs, 83.99).detail.is_none());
        let wide = at(&prefs, 84.);
        assert_eq!(wide.detail, Some(rem * 28.));
        prefs.resize(wide, false, 100.);
        assert!((at(&prefs, 84.).list - (rem * 26. - px(2.))).abs() < px(0.01));
        prefs.resize(at(&prefs, 100.), true, 100.);
        let preferred = at(&prefs, 100.).detail;
        assert!(at(&prefs, 84.).detail < preferred);
        prefs.resize(at(&prefs, 50.), false, -100.);
        assert_eq!(at(&prefs, 50.).list, rem * 16.);
        assert_eq!(at(&prefs, 100.).detail, preferred);
    }
}
