//! Move between differences, verify a particular occurrence and choose
//! which suggestions or comments to add. The project stays untouched.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::import::returned::{Group, Item, Place};

use super::{Preview, description};
use crate::editor::annotations::excerpt;
use crate::picker::{Picker, PickerItem};

fn label(group: Group) -> &'static str {
    match group {
        Group::Edit => "Proposed edits",
        Group::Comment => "Comments",
        Group::Ambiguous => "Check match",
        Group::Conflict => "Conflicts",
        Group::Unmatched => "Unmatched",
        Group::AlreadyApplied => "Already applied",
        Group::Imported => "Previously imported",
    }
}

fn explanation(item: &Item) -> &'static str {
    if item.comment.is_some() && item.places.len() == 1 && matches!(item.group, Group::Conflict | Group::Unmatched) {
        return "This comment will be attached to the passage you chose.";
    }
    match item.group {
        Group::Edit => "Apply or reject the suggestion later in Project review.",
        Group::Comment => "This comment can be added on its own.",
        Group::Ambiguous => "Check the scene, paragraph and surrounding words before confirming a match.",
        Group::Conflict => "The passage changed. Compare all three versions before editing the scene yourself.",
        Group::Unmatched => "There is no safe match. No suggestion will be made.",
        Group::AlreadyApplied => "The draft already contains this change.",
        Group::Imported => "Already added to Project review, including items you closed.",
    }
}

impl Preview {
    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let n = self.comparison.items.len();
        if n > 0 {
            self.selected = (self.selected + if forward { 1 } else { n - 1 }) % n;
            cx.notify();
        }
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.choices.remove(&self.selected).is_some() {
            cx.notify();
            return;
        }
        let Some(item) = self.comparison.items.get(self.selected) else { return };
        if item.group == Group::Ambiguous {
            self.choose(item.places.clone(), false, window, cx);
        } else if item.places.len() == 1 {
            self.choices.insert(self.selected, 0);
            cx.notify();
        }
    }

    fn manual(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.comparison.items.get(self.selected).is_some_and(|i| i.comment.is_some() && i.group != Group::Imported) {
            let places = self.selection.iter().cloned().chain(self.comparison.paragraphs()).collect();
            self.choose(places, true, window, cx);
        }
    }

    fn choose(&self, places: Vec<Place>, manual: bool, window: &mut Window, cx: &mut Context<Self>) {
        let rows = places
            .iter()
            .map(|p| PickerItem::new(excerpt(&p.context, 96)).detail(p.label.clone()).search_text(p.context.clone()))
            .collect();
        let this = cx.entity().downgrade();
        let index = self.selected;
        let prompt =
            if manual { "Place comment on selection or paragraph…" } else { "Confirm the matching passage…" };
        Picker::open(
            prompt,
            rows,
            move |i, _, cx| {
                let Some(place) = places.get(i) else { return };
                // The preview can close along with the project.
                this.update(cx, |preview, cx| {
                    if !manual || preview.comparison.place_comment(index, place.clone()) {
                        preview.choices.insert(index, if manual { 0 } else { i });
                        cx.notify();
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }

    fn confirm(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.choices.is_empty() {
            return;
        }
        window.close_dialog(cx);
        // A closed workspace cannot accept the selected notes.
        self.workspace.update(cx, |ws, cx| ws.import_selected(self, window, cx)).ok();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        match key.key.as_str() {
            "left" | "up" => self.step(false, cx),
            "right" | "down" => self.step(true, cx),
            "space" => self.toggle(window, cx),
            "p" => self.manual(window, cx),
            "enter" if key.modifiers.control => self.confirm(window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn tabs(&self, cx: &mut Context<Self>) -> Div {
        let mut tabs = h_flex().gap_1().flex_wrap();
        let mut index = 0;
        for items in self.comparison.items.chunk_by(|a, b| a.group == b.group) {
            let Some(first) = items.first() else { continue };
            let start = index;
            index += items.len();
            let tab = Button::new(("return-group", start))
                .small()
                .label(format!("{} · {}", label(first.group), items.len()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = start;
                    cx.notify();
                }));
            tabs = tabs.child(if (start..index).contains(&self.selected) { tab.outline() } else { tab.ghost() });
        }
        tabs
    }

    fn detail(&self, item: &Item, cx: &mut Context<Self>) -> Div {
        let selected = self.choices.get(&self.selected);
        let place = item.places.get(selected.copied().unwrap_or_default());
        let toggle = match (selected, item.group) {
            (Some(_), _) => "Remove from selection",
            (None, Group::Ambiguous) => "Confirm match…",
            (None, _) => "Select for Project review",
        };
        let muted = cx.theme().muted_foreground;
        let version = |title: &'static str, text: &str| {
            h_flex()
                .gap_3()
                .items_start()
                .child(div().w(px(80.)).flex_none().font_medium().text_color(muted).child(title))
                .child(div().flex_1().min_w_0().child(if text.is_empty() { "—".to_owned() } else { text.to_owned() }))
        };
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(div().font_semibold().child(item.detail.clone()))
                    .child(div().text_xs().text_color(muted).child(format!("{}  {}", item.author, item.date))),
            )
            .when_some(item.comment.as_ref(), |body, comment| body.child(div().font_medium().child(comment.clone())))
            .child(version("Sent", &item.sent))
            .child(version("Returned", &item.returned))
            .child(version(
                "Current",
                place
                    .filter(|_| item.group == Group::Ambiguous)
                    .and_then(|p| p.current(&self.comparison))
                    .unwrap_or(&item.current),
            ))
            .when_some(place, |body, p| {
                body.child(
                    v_flex()
                        .gap_1()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(cx.theme().muted)
                        .child(div().text_xs().font_medium().child(p.label.clone()))
                        .child(p.context.clone()),
                )
            })
            .child(div().text_xs().text_color(muted).child(explanation(item)))
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .when(place.is_some(), |row| {
                        row.child(
                            div().debug_selector(|| "return-select".into()).child(
                                Button::new("return-select")
                                    .small()
                                    .outline()
                                    .label(toggle)
                                    .on_click(cx.listener(|this, _, window, cx| this.toggle(window, cx))),
                            ),
                        )
                    })
                    .when(item.comment.is_some() && item.group != Group::Imported, |row| {
                        row.child(
                            Button::new("return-place")
                                .small()
                                .ghost()
                                .label("Place comment…")
                                .tooltip("P")
                                .on_click(cx.listener(|this, _, window, cx| this.manual(window, cx))),
                        )
                    }),
            )
    }
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let count = self.comparison.items.len();
        let mut body = v_flex()
            .max_h(window.viewport_size().height * 0.52)
            .pr_3()
            .gap_3()
            .child(div().text_color(muted).text_xs().child(description(&self.comparison.draft)))
            .children(self.comparison.warnings.iter().map(|&warning| div().text_xs().child(warning)))
            .child(self.tabs(cx));
        let mut actions = h_flex().gap_2().flex_wrap();
        if let Some(item) = self.comparison.items.get(self.selected) {
            body = body.child(self.detail(item, cx));
            actions = actions
                .child(
                    Button::new("return-back")
                        .small()
                        .ghost()
                        .label("← Previous")
                        .on_click(cx.listener(|this, _, _, cx| this.step(false, cx))),
                )
                .child(format!("{} of {count}", self.selected + 1))
                .child(
                    Button::new("return-next")
                        .small()
                        .ghost()
                        .label("Next →")
                        .on_click(cx.listener(|this, _, _, cx| this.step(true, cx))),
                );
        } else {
            body = body.child("No comments or prose edits found in the returned passages.");
        }
        v_flex()
            .gap_3()
            .text_sm()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key))
            .debug_selector(|| "return-preview".into())
            .child(div().font_medium().child(format!("{}  ·  {}", self.name, self.comparison.draft.name)))
            .child(body.overflow_y_scrollbar().id(("return-detail", self.selected)))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Arrows to move · Space to select · Ctrl+Enter to add to Project review · Prose stays unchanged"),
            )
            .child(
                actions
                    .child(div().flex_1())
                    .child(
                        Button::new("return-cancel")
                            .ghost()
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        div().debug_selector(|| "return-add".into()).child(
                            Button::new("return-add")
                                .primary()
                                .disabled(self.choices.is_empty())
                                .label(format!("Add to Project review ({})", self.choices.len()))
                                .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                        ),
                    ),
            )
    }
}
