//! The document form's Time field: typed as text or chosen in a panel
//! (`crate::date_panel`), with the date it resolves to under it.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::TimeSpec;

use super::{Colors, Inspector, InspectorEvent, DocumentInfo, Subject, TimeShown, field_with_tooltip};
use crate::date_panel;
use crate::story::time_text;

impl Inspector {
    /// Put the document's time in its field, unless the writer is typing one
    /// that means the same (or, with `keep_focused`, typing at all).
    pub(super) fn load_time(&mut self, info: &DocumentInfo, reset: bool, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.time.read(cx);
        let (focused, text) = (input.focus_handle(cx).is_focused(window), input.value());
        let same = parse_time(&text, info).is_ok_and(|spec| same_time(spec.as_ref(), info.meta.time.as_ref()));
        if reset || !(focused || same) {
            let text = info
                .meta
                .time
                .as_ref()
                .map(|time| time_text::format(time, |id| is_document(id, info)))
                .unwrap_or_default();
            self.time.update(cx, |input, cx| input.set_value(text, window, cx));
            self.time_error = None;
        }
    }

    pub(super) fn on_time_event(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, InputEvent::Focus) {
            return;
        }
        let Subject::Document(info) = &self.subject else { return };
        let text = self.time.read(cx).value();
        self.draft = None;
        match parse_time(&text, info) {
            Ok(spec) => {
                self.time_error = None;
                // Keys Longhand doesn't know survive the edit.
                let extra = info.meta.time.as_ref().map(|t| t.extra.clone()).unwrap_or_default();
                let spec = spec.map(|spec| TimeSpec { extra, ..spec });
                if !same_time(spec.as_ref(), info.meta.time.as_ref()) {
                    if matches!(event, InputEvent::Change) {
                        self.draft = Some(super::editing::Draft::Time(spec.map(Box::new)));
                    } else {
                        self.apply(|meta| meta.time = spec, cx);
                    }
                }
            }
            Err(_) if matches!(event, InputEvent::Blur) => {
                self.reset_time(window, cx);
                self.time_error = Some("Invalid time. Kept the previous value.".into());
            }
            Err(message) => {
                self.time_error = Some(message.into());
            }
        }
        cx.notify();
    }

    pub(super) fn reset_time(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Subject::Document(info) = &self.subject else { return };
        let value = info.meta.time.as_ref()
            .map(|t| time_text::format(t, |id| is_document(id, info)))
            .unwrap_or_default();
        self.time.update(cx, |input, cx| input.set_value(value, window, cx));
        self.time_error = None;
    }

    /// Put a time in the document's field, as if it was typed there.
    pub fn set_time(&mut self, time: &TimeSpec, window: &mut Window, cx: &mut Context<Self>) {
        let Subject::Document(info) = &self.subject else { return };
        let text = time_text::format(time, |id| is_document(id, info));
        self.time.update(cx, |input, cx| input.replace_all(text, window, cx));
        self.on_time_event(&self.time.clone(), &InputEvent::Blur, window, cx);
    }

    /// The form's Time field: the text, and under it the resolved date or
    /// what's wrong.
    pub(super) fn render_time_field(&mut self, info: &DocumentInfo, c: Colors, cx: &mut Context<Self>) -> Div {
        let note = self.time_error.clone().map(|e| (e, c.danger));
        let (shown, tip) = match (&self.time_error, &info.time) {
            (Some(_), _) => (None, None),
            (None, TimeShown::Undated) => (
                None,
                Some("Not on the Timeline yet. Set a date or relative time for continuity checks."),
            ),
            (None, TimeShown::Own(date)) => (Some(h_flex().child(date.clone())), None),
            (None, TimeShown::FromEvents(date)) => (
                Some(
                    h_flex()
                        .flex_wrap()
                        .gap_x_1()
                        .child(date.clone())
                        .child(div().text_color(c.muted).child("(from events)")),
                ),
                None,
            ),
            (None, TimeShown::Wrong(why)) => (
                Some(
                    h_flex()
                        .items_start()
                        .gap_1()
                        .text_color(c.danger)
                        .child(Icon::new(IconName::CircleAlert).xsmall().mt(px(1.)))
                        .child(div().flex_1().min_w_0().child(why.clone())),
                ),
                None,
            ),
        };
        let control = v_flex()
            .gap_0p5()
            .child(date_panel::field(
                &self.time,
                "Place on timeline",
                "scene-time-choose",
                cx.listener(|_, _, _, cx| {
                    cx.emit(InspectorEvent::ChooseTime);
                }),
            ))
            .children(shown.map(|s| div().debug_selector(|| "scene-time-shown".into()).text_xs().child(s)));
        field_with_tooltip("Place on timeline", tip, control, note, c)
    }
}

/// The time typed in the field: `None` when empty.
fn parse_time(text: &str, info: &DocumentInfo) -> Result<Option<TimeSpec>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    time_text::parse(text, &info.calendars, |id| is_document(id, info)).map(Some)
}

/// Whether a bare id in a relative time is a scene: a scene has it.
fn is_document(id: &str, info: &DocumentInfo) -> bool {
    Slug::new(id).is_ok_and(|id| info.scenes.contains(&id))
}

/// Whether two times say the same, ignoring keys Longhand doesn't know.
fn same_time(a: Option<&TimeSpec>, b: Option<&TimeSpec>) -> bool {
    let known = |t: &TimeSpec| TimeSpec { extra: Default::default(), ..t.clone() };
    a.map(known) == b.map(known)
}
