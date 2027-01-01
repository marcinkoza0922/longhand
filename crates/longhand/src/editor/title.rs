//! A document's title is a separate input in the space above the prose.
//! It follows the first row in the same frame, like the mark gutter.

use gpui_base::input::{MoveDown, MoveUp};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::v_flex;
use gpui_kit::*;
use longhand_core::num::LossyFrom;

use super::{ProseEditor, ProseEditorEvent, prose_font, prose_size};
use crate::scene_title::{field_text, stored};

pub(super) struct Title {
    input: Entity<InputState>,
    value: String,
    parent_title: Option<String>,
}

impl ProseEditor {
    /// Called for documents only. The inspector, binder, or a move between
    /// folders can change either line while the document stays open.
    pub fn sync_title(&mut self, value: &str, parent_title: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(title) = &mut self.title {
            if title.value == value && title.parent_title.as_deref() == parent_title {
                return;
            }
            title.parent_title = parent_title.map(str::to_owned);
            if title.value != value {
                title.value = value.to_owned();
                title.input.update(cx, |input, cx| input.set_value(field_text(value).to_owned(), window, cx));
            }
        } else {
            let input =
                cx.new(|cx| InputState::new(window, cx).placeholder("Title").default_value(field_text(value).to_owned()));
            self._subscriptions.push(cx.subscribe_in(&input, window, Self::on_title));
            self.title = Some(Title { input, value: value.to_owned(), parent_title: parent_title.map(str::to_owned) });
            self.sync_prose_edits(cx);
            self.state.update(cx, |state, cx| state.set_placeholder("Start writing…", window, cx));
        }
        if !self.defer_sync {
            self.sync_spacing(cx);
            cx.notify();
        }
    }

    fn on_title(&mut self, input: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(title) = &mut self.title else { return };
        match event {
            InputEvent::PressEnter { .. } => self.focus(window, cx),
            InputEvent::Change => {
                let text = input.read(cx).value();
                let text = stored(&text);
                if text != title.value {
                    title.value = text.to_owned();
                    cx.emit(ProseEditorEvent::TitleChanged(title.value.clone()));
                }
            }
            InputEvent::Blur => {
                // Trim the field and show the placeholder for an unnamed document.
                let kept = field_text(&title.value);
                if input.read(cx).value().as_ref() != kept {
                    input.update(cx, |input, cx| input.set_value(kept.to_owned(), window, cx));
                }
            }
            InputEvent::Focus => {}
        }
    }

    /// Enough whole rows even with very small type or tight line spacing.
    pub(super) fn title_rows(&self, cx: &App) -> usize {
        let Some(title) = &self.title else { return 0 };
        if self.focus_mode {
            return 0;
        }
        let (size, height) = prose_size(cx);
        let needed = title_height(cx) + px(if title.parent_title.is_some() { 32. } else { 14. });
        usize::lossy_from((needed / (size * height)).ceil()).max(1)
    }

    /// Focus the document title with the caret at its end.
    pub(super) fn focus_title_at_end(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(title) = &self.title else { return };
        title.input.update(cx, |input, cx| {
            let end = input.text().len();
            input.focus(window, cx);
            input.set_selected_range(end..end, cx);
        });
    }

    /// Pressing Up from the first visual row of a document moves into its title.
    pub(super) fn on_title_up(&mut self, _: &MoveUp, window: &mut Window, cx: &mut Context<Self>) {
        if self.inline || self.focus_mode || self.title.is_none() || self.modal.mode != super::modal::Mode::Insert {
            return;
        }
        if !self.text_focused(window, cx) {
            return;
        }
        let cursor = self.cursor(cx);
        if self.text.get(..cursor).is_some_and(|before| before.contains('\n')) {
            return;
        }
        let state = self.state.read(cx);
        let on_first_visual_row = match (state.range_to_bounds(&(cursor..cursor)), state.range_to_bounds(&(0..0))) {
            (Some(cur), Some(first)) => cur.top() <= first.top() + px(1.),
            _ => true,
        };
        if on_first_visual_row {
            cx.stop_propagation();
            self.focus_title_at_end(window, cx);
        }
    }

    pub(super) fn render_title(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let title = self.title.as_ref().filter(|_| !self.focus_mode)?;
        let state = self.state.clone();
        let theme = crate::theme::document::theme(cx);
        let muted = theme.muted_foreground;
        let on_down = cx.listener(|this, _: &MoveDown, window, cx| {
            cx.stop_propagation();
            this.focus_at(0, window, cx);
        });
        let mut heading = v_flex()
            .id("page-heading")
            .w_full()
            .text_color(muted)
            .children(
                title
                    .parent_title
                    .clone()
                    .map(|parent_title| {
                        div().min_h(px(18.)).line_height(relative(1.5)).text_xs().truncate().child(parent_title)
                    }),
            )
            .child(
                div()
                    .debug_selector(|| "scene-title".into())
                    .w_full()
                    .h(title_height(cx))
                    .capture_action(on_down)
                    .child(
                        Input::new(&title.input)
                            .aria_label("Scene title")
                            .caret_color(Some(theme.caret))
                            .selection_color(Some(theme.selection))
                            .appearance(false)
                            .bordered(false)
                            .p_0()
                            .h_full()
                            .font_family(prose_font(cx))
                            .text_size(title_size(cx))
                            .line_height(relative(1.4))
                            .font_weight(FontWeight::BOLD)
                            .text_color(muted),
                    ),
            )
            .into_any_element();
        Some(
            canvas(
                move |bounds, window, cx| {
                    let start = state.read(cx).range_to_bounds(&(0..0))?;
                    let width = (bounds.size.width - (start.left() - bounds.left()) * 2.).max(px(1.));
                    let size = heading.layout_as_root(
                        size(AvailableSpace::Definite(width), AvailableSpace::MinContent),
                        window,
                        cx,
                    );
                    let origin = point(start.left(), start.top() - size.height - px(12.));
                    window.with_content_mask(Some(ContentMask { bounds }), |window| heading.prepaint_at(origin, window, cx));
                    Some(heading)
                },
                |bounds, heading, window, cx| {
                    if let Some(mut heading) = heading {
                        window.with_content_mask(Some(ContentMask { bounds }), |window| heading.paint(window, cx));
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
    }
}

fn title_size(cx: &App) -> Pixels {
    (prose_size(cx).0 * 1.35).clamp(px(18.), px(36.))
}

fn title_height(cx: &App) -> Pixels {
    (title_size(cx) * 1.45).ceil()
}
