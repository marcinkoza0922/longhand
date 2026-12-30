//! A thread's form: title (in the header), kind, color, summary, its events
//! in order, and the events that only name it.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::select::{Select, SelectEvent};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::Thread;
use longhand_core::story::records::{THREAD_COLORS, ThreadKind};

use super::{Form, ListField, RecordSheet, Target};
use crate::sheet::{Choice, ChoiceState, choice_state, form_row};
use crate::story::colors::thread_color;

pub struct ThreadForm {
    pub record: Thread,
    pub kind: Entity<ChoiceState>,
    pub color: Entity<ChoiceState>,
    pub summary: Entity<TextareaState>,
}

impl ThreadForm {
    pub fn new(
        record: Thread,
        subscriptions: &mut Vec<Subscription>,
        window: &mut Window,
        cx: &mut Context<RecordSheet>,
    ) -> Self {
        let kinds = ThreadKind::ALL.iter().map(|k| Choice::new(k.label(), Some(k.key().to_owned()))).collect();
        let kind = choice_state(kinds, Some(record.kind.key().to_owned()), window, cx);
        subscriptions.push(cx.subscribe(&kind, |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
            let SelectEvent::Confirm(value) = event;
            let kind = value.clone().flatten().and_then(|v| ThreadKind::ALL.into_iter().find(|k| k.key() == v));
            if let Some(kind) = kind {
                this.modify(cx, |form| {
                    if let Form::Thread(f) = form {
                        f.record.kind = kind;
                    }
                });
            }
        }));

        let mut colors = vec![Choice::new("Automatic", None)];
        colors.extend(
            THREAD_COLORS
                .iter()
                .enumerate()
                .map(|(n, c)| Choice::new(format!("Color {}", n + 1), Some((*c).to_owned()))),
        );
        // A color the palette doesn't have stays selectable, so it isn't lost.
        if let Some(current) = record.color.as_ref().filter(|c| !THREAD_COLORS.contains(&c.as_str())) {
            colors.push(Choice::new(format!("{current} (not a thread color)"), Some(current.clone())));
        }
        let color = choice_state(colors, record.color.clone(), window, cx);
        subscriptions.push(cx.subscribe(&color, |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
            let SelectEvent::Confirm(value) = event;
            let color = value.clone().flatten();
            this.modify(cx, |form| {
                if let Form::Thread(f) = form {
                    f.record.color = color;
                }
            });
        }));

        let summary = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 12)
                .placeholder("What the thread is about")
                .default_value(record.summary.clone())
        });
        subscriptions.push(cx.subscribe(&summary, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.thread_summary_edited(cx);
            }
        }));
        Self { record, kind, color, summary }
    }
}

impl RecordSheet {
    fn thread_summary_edited(&mut self, cx: &mut Context<Self>) {
        let Form::Thread(form) = &self.form else { return };
        let text = form.summary.read(cx).value().trim().to_owned();
        self.modify(cx, |form| {
            if let Form::Thread(f) = form {
                f.record.summary = text;
            }
        });
    }

    /// The events that name the thread but aren't in its list.
    pub(crate) fn naming_only(&self) -> Vec<Slug> {
        let listed = self.ids(ListField::Events);
        self.lookup.naming.iter().filter(|id| !listed.contains(id)).cloned().collect()
    }
}

pub(super) fn render(sheet: &mut RecordSheet, cx: &mut Context<RecordSheet>) -> AnyElement {
    let Form::Thread(form) = &sheet.form else { unreachable!("a thread's sheet") };
    let (kind, color, summary) = (form.kind.clone(), form.color.clone(), form.summary.clone());
    let swatch = thread_color(form.record.color.as_deref(), 0, cx);
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let kind = form_row("Kind", cx).child(div().w(px(220.)).child(Select::new(&kind).small().menu_width(px(220.))));
    let color = form_row("Color", cx).child(
        h_flex()
            .gap_2()
            .child(div().w(px(220.)).child(Select::new(&color).small().menu_width(px(220.))))
            .child(div().size(px(14.)).rounded(px(3.)).bg(swatch)),
    );
    let summary = form_row("Summary", cx).child(div().flex_1().min_w_0().child(Textarea::new(&summary).small()));

    let events = render_events(sheet, cx);
    let naming = sheet.naming_only();
    let others =
        (!naming.is_empty()).then(|| {
            let rows =
                naming.into_iter().enumerate().map(|(n, id)| {
                    let named = sheet.lookup.get(Target::Event, id.as_str()).cloned();
                    let (name, detail) = named.map_or((id.to_string(), String::new()), |n| (n.name, n.detail));
                    let (open, pin) = (id.clone(), id);
                    h_flex()
                        .gap_2()
                        .child(Button::new(("naming-open", n)).ghost().xsmall().label(name).tooltip("Open").on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| this.open(Target::Event, &open, cx)),
                        ))
                        .child(div().text_xs().text_color(muted).child(detail))
                        .child(
                            Button::new(("naming-add", n))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Plus)
                                .tooltip("Add this event to the thread")
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.add_id(ListField::Events, pin.clone(), cx)
                                })),
                        )
                });
            form_row("Unlinked events", cx).child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .pt(px(5.))
                            .text_xs()
                            .text_color(muted)
                            .child("These events name this thread. Add them here to complete the link."),
                    )
                    .children(rows),
            )
        });
    v_flex()
        .gap_2()
        .child(kind)
        .child(color)
        .child(summary)
        .child(form_row("Events", cx).child(events))
        .children(others)
        .into_any_element()
}

/// The thread's events in order: a numbered row each with its date, and
/// buttons to move it up or down or remove it; then Add.
fn render_events(sheet: &mut RecordSheet, cx: &mut Context<RecordSheet>) -> Div {
    let field = ListField::Events;
    let ids = sheet.ids(field);
    let count = ids.len();
    let handles: Vec<FocusHandle> = ids.iter().map(|id| sheet.item_focus(field, id, cx)).collect();
    let theme = cx.theme();
    let (muted, danger) = (theme.muted_foreground, theme.danger);
    let rows = ids.into_iter().zip(handles).enumerate().map(|(n, (id, handle))| {
        let named = sheet.lookup.get(Target::Event, id.as_str()).cloned();
        let found = named.is_some();
        let (name, detail) = named.map_or((format!("{id} (missing)"), String::new()), |n| {
            let detail = if sheet.lookup.naming.contains(&id) { n.detail } else { "Add this thread on the event to link it".into() };
            (n.name, detail)
        });
        let (open, up, down, remove) = (id.clone(), id.clone(), id.clone(), id);
        h_flex()
            .gap_1()
            .child(div().w(px(20.)).flex_none().text_xs().text_color(muted).child(format!("{}.", n + 1)))
            .child(
                Button::new(("event-open", n))
                    .ghost()
                    .xsmall()
                    .label(name)
                    .track_focus(&handle)
                    .when(!found, |this| this.text_color(danger))
                    .tooltip("Open")
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open(Target::Event, &open, cx))),
            )
            .child(div().flex_1().min_w_0().truncate().text_xs().text_color(muted).child(detail))
            .child(
                Button::new(("event-up", n))
                    .ghost()
                    .xsmall()
                    .icon(IconName::ArrowUp)
                    .tab_stop(false)
                    .tooltip(if n == 0 { "It is first already" } else { "Move up" })
                    .disabled(n == 0)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.move_id(field, &up, -1, cx))),
            )
            .child(
                Button::new(("event-down", n))
                    .ghost()
                    .xsmall()
                    .icon(IconName::ArrowDown)
                    .tab_stop(false)
                    .tooltip(if n + 1 == count { "It is last already" } else { "Move down" })
                    .disabled(n + 1 == count)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.move_id(field, &down, 1, cx))),
            )
            .child(
                Button::new(("event-remove", n))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .tab_stop(false)
                    .tooltip("Remove from the thread")
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_id(field, &remove, cx))),
            )
    });
    v_flex()
        .flex_1()
        .min_w_0()
        .children(rows)
        .when(count == 0, |this| {
            this.child(div().pt(px(5.)).text_sm().text_color(muted).child("No events in order yet."))
        })
        .child(
            h_flex().child(
                Button::new("events-add")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .label("Add event…")
                    .tooltip("Choose an event to put in the thread")
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.pick(field, window, cx))),
            ),
        )
}
