//! Zoom in the workspace (`docs/design/ui/page-and-panels.md#zoom`): the
//! commands, `Ctrl` with the wheel over the prose, and the status bar's
//! button. [`crate::zoom`] holds the zoom itself, which the project's UI
//! state keeps.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::*;

use super::Workspace;
use crate::zoom::Zoom;

/// Pixels of a smooth (touchpad) scroll that zoom by one level.
const PIXELS_PER_STEP: f32 = 50.;

actions!(
    workspace,
    [
        /// Show the text larger on screen. Its own size, in Settings, stays.
        ZoomIn,
        /// Show the text smaller on screen.
        ZoomOut,
        /// Show the text at its own size again.
        ResetZoom,
    ]
);

impl Workspace {
    /// The commands, while there is prose open to zoom.
    pub(super) fn zoom_actions(&self, root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        if self.prose_editor(cx).is_none() {
            return root;
        }
        root.on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.set_zoom(Zoom::get(cx).larger(), cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.set_zoom(Zoom::get(cx).smaller(), cx)))
            .on_action(cx.listener(|this, _: &ResetZoom, _, cx| this.set_zoom(Zoom::default(), cx)))
    }

    pub(super) fn set_zoom(&mut self, zoom: Zoom, cx: &mut Context<Self>) {
        let before = Zoom::get(cx);
        if zoom == before {
            return;
        }
        cx.set_global(zoom);
        // The page widens with its text, so lines break where they did and
        // the same text stays at the top.
        let ratio = f64::from(zoom.percent()) / f64::from(before.percent());
        for editor in self.prose_editors(cx) {
            editor.update(cx, |editor, cx| editor.scale_scroll(ratio, cx));
        }
        for pane in self.panes() {
            if let Some(open) = &pane.open {
                match &open.doc {
                    super::Doc::Entity(sheet)
                    | super::Doc::Note(super::doc::NoteDoc::Fields { sheet, .. }) => {
                        sheet.update(cx, |sheet, cx| sheet.scale_scroll(ratio, cx));
                    }
                    super::Doc::Scene(_)
                    | super::Doc::Note(super::doc::NoteDoc::Text(_))
                    | super::Doc::Research(_)
                    | super::Doc::Editorial(_)
                    | super::Doc::Timeline(_)
                    | super::Doc::Knowledge(_)
                    | super::Doc::Findings(_)
                    | super::Doc::Record(_)
                    | super::Doc::Calendar(_)
                    | super::Doc::Manual(_)
                    | super::Doc::Settings(_)
                    | super::Doc::History(_)
                    | super::Doc::Progress(_)
                    | super::Doc::Manuscript(_)
                    | super::Doc::Import(_) => {}
                }
            }
        }
        self.persist_ui_state(cx);
        cx.refresh_windows();
    }

    /// `content`, the open document, where `Ctrl` with the wheel zooms if it
    /// has prose.
    pub(super) fn zoomable(&self, content: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        if self.prose_editor(cx).is_none() {
            return content;
        }
        let this = cx.entity().downgrade();
        let scrolled = self.zoom_scrolled.clone();
        // Before the editor sees the event, which would scroll it.
        let wheel = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture
                        || !event.modifiers.secondary(cx)
                        || !hitbox.should_handle_scroll(window)
                    {
                        return;
                    }
                    cx.stop_propagation();
                    let steps = wheel_steps(&event.delta, &scrolled);
                    if steps != 0 {
                        // Gone with its window.
                        this.update(cx, |this, cx| {
                            let zoom = Zoom::get(cx);
                            this.set_zoom(if steps > 0 { zoom.larger() } else { zoom.smaller() }, cx);
                        })
                        .ok();
                    }
                });
            },
        );
        div()
            .relative()
            .size_full()
            .child(wheel.absolute().top_0().left_0().size_full())
            .child(content)
            .into_any_element()
    }

    /// The zoom, while it isn't 100%; a click goes back to that.
    pub(super) fn render_zoom(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let zoom = Zoom::get(cx);
        (zoom != Zoom::default() && self.prose_editor(cx).is_some()).then(|| {
            div().debug_selector(|| "zoom".into()).child(
                Button::new("zoom")
                    .ghost()
                    .xsmall()
                    .label(format!("{}%", zoom.percent()))
                    .tooltip(crate::keys::tooltip("Show the text at its own size again", &ResetZoom, cx))
                    .on_click(|_, window, cx| window.dispatch_action(ResetZoom.boxed_clone(), cx)),
            )
        })
    }
}

/// Which way a wheel event zooms (in when positive), if it does: each notch
/// of a wheel, and every [`PIXELS_PER_STEP`] of a smooth scroll, added up in
/// `scrolled`.
fn wheel_steps(delta: &ScrollDelta, scrolled: &Rc<Cell<f32>>) -> i8 {
    let direction = |by: f32| if by > 0. { 1 } else { -1 };
    match delta {
        ScrollDelta::Lines(lines) if lines.y == 0. => 0,
        ScrollDelta::Lines(lines) => direction(lines.y),
        ScrollDelta::Pixels(pixels) => {
            let total = scrolled.get() + f32::from(pixels.y);
            if total.abs() < PIXELS_PER_STEP {
                scrolled.set(total);
                return 0;
            }
            scrolled.set(0.);
            direction(total)
        }
    }
}
