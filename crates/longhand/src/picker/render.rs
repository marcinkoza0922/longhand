//! Drawing a picker: its rows, under headings when it has them, the row that
//! makes something new, and what it says when there is nothing to list.

use std::rc::Rc;

use gpui_kit::component::button::Button;
use gpui_kit::component::command::{Command, CommandGroup, CommandItem};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, IndexPath, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Match, PickToSide, Picker, PickerItem, PromptCreate};
use crate::fuzzy;

impl Picker {
    fn row(&self, m: &Match, muted: Hsla, highlight: Hsla) -> CommandItem {
        let creates = m.item == self.items.len();
        let mut item = match (self.items.get(m.item), &self.create) {
            (Some(item), _) => item.clone(),
            (None, Some(create)) => PickerItem::new(create.row(&self.query)),
            (None, None) => PickerItem::new(""),
        };
        if m.snippet.is_some() {
            item.detail = m.snippet.clone();
        }
        // Why it can't be used here says more than what it is.
        if item.dimmed && item.note.is_some() {
            item.detail = item.note.clone();
        }
        let ranges = fuzzy::highlight_ranges(&item.label, &m.positions, item.label.len());
        CommandItem::new().label(item.label.clone()).child(move |_, _| {
            let style =
                HighlightStyle { color: Some(highlight), font_weight: Some(FontWeight::BOLD), ..Default::default() };
            let label = StyledText::new(item.label.clone()).with_highlights(ranges.iter().map(|r| (r.clone(), style)));
            h_flex()
                .w_full()
                .items_center()
                .gap_3()
                .when(item.dimmed, |this| this.opacity(0.5))
                .when(creates, |this| this.child(Icon::new(IconName::Plus).small().text_color(muted)))
                .when(!creates, |this| {
                    this.children(item.icon.clone().map(|path| Icon::empty().path(path).small().text_color(muted)))
                })
                .child(
                    div()
                        .min_w_0()
                        .when(!creates, |this| this.flex_none())
                        .when_some(item.font_family.clone(), |this, fam| this.font_family(fam))
                        .truncate()
                        .child(label),
                )
                .children(item.detail.clone().map(|d| div().flex_1().min_w_0().truncate().text_color(muted).child(d)))
                .when(item.detail.is_none(), |this| this.child(div().flex_1()))
                .children(item.keys.clone().map(|k| Kbd::label(k).flex_none()))
        })
    }
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(row) = self.initial_row.take() {
            let state = self.state.clone();
            window.defer(cx, move |window, cx| {
                state.update(cx, |state, cx| {
                    if state.query(cx).is_empty() {
                        state.set_selected_index(Some(IndexPath::new(row)), window, cx);
                    }
                });
            });
        }
        let theme = cx.theme();
        let (muted, highlight, border) = (theme.muted_foreground, theme.blue, theme.border);
        let this = cx.entity().downgrade();
        let on_query = {
            let this = this.clone();
            move |query: &str, window: &mut Window, cx: &mut App| {
                this.update(cx, |picker, cx| {
                    picker.set_query(query);
                    // The selection is back on the first row, which is now
                    // another item: GPUI Kit doesn't count that as a move.
                    picker.preview(IndexPath::new(0), window, cx);
                    cx.notify();
                })
                .ok();
            }
        };
        let on_select = {
            let this = this.clone();
            move |index: IndexPath, window: &mut Window, cx: &mut App| {
                this.update(cx, |picker, cx| picker.preview(index, window, cx)).ok();
            }
        };
        let on_confirm = Rc::new(move |index: IndexPath, window: &mut Window, cx: &mut App| {
            this.update(cx, |picker, cx| {
                let to_side = window.modifiers().secondary(cx);
                picker.pick(index, to_side, window, cx)
            }).ok();
        });
        let nothing = if self.items.is_empty() { "Nothing here yet." } else { "Nothing found." };
        let mut command = Command::new(&self.state)
            .when(self.on_preview.is_some(), |this| this.on_select(on_select))
            .filterable(false)
            .bordered(false)
            .large()
            .placeholder(self.placeholder.clone())
            .max_h(px(420.))
            .empty(move |_, _, _| div().w_full().py_6().text_center().text_color(muted).child(nothing))
            .on_query(on_query)
            .on_confirm(move |index, window, cx| on_confirm(index, window, cx));
        for group in &self.groups {
            let rows = group.rows.iter().map(|m| self.row(m, muted, highlight));
            command = match &group.heading {
                Some(heading) => command.group(CommandGroup::new().label(heading.clone()).items(rows)),
                None => command.items(rows),
            };
        }
        // Until something is typed, there is no row that creates: say that
        // typing a name makes one.
        if let Some(create) = &self.create
            && (self.query.is_empty() || self.on_create.is_some())
        {
            let hint = self.query.is_empty().then(|| create.hint());
            let button = self.on_create.as_ref().map(|_| format!("{}…", create.label));
            let keys = button.as_ref().and_then(|_| crate::keys::keys(&PromptCreate, cx));
            command = command.footer(move |_, _, _| {
                h_flex()
                    .debug_selector(|| "picker-create-hint".into())
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(border)
                    .text_sm()
                    .text_color(muted)
                    .child(div().flex_1().children(hint.clone()))
                    .when_some(button.clone(), |row, label| {
                        row.child(
                            div().debug_selector(|| "picker-create".into()).child(
                                Button::new("picker-create")
                                    .small()
                                    .outline()
                                    .label(label)
                                    .children(keys.clone().map(Kbd::label))
                                    .on_click(|_, window, cx| window.dispatch_action(Box::new(PromptCreate), cx)),
                            ),
                        )
                    })
            });
        }
        if self.on_side.is_some() || !self.sections.is_empty() {
            // The query input isn't on the dispatch path yet on first render.
            let side = (self.on_side.is_some() && !self.groups.is_empty())
                .then(|| crate::keys::keys(&PickToSide, cx)).flatten();
            let escape = if self.query.is_empty() { "Esc closes" } else { "Esc clears search" };
            let hint = side.map_or_else(|| escape.to_owned(), |key| format!("{key} opens to the side   ·   {escape}"));
            command = command.footer(move |_, _, _| {
                div()
                    .debug_selector(|| "picker-side-hint".into())
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(border)
                    .text_sm()
                    .text_color(muted)
                    .child(div().debug_selector({
                        let label = hint.clone();
                        move || format!("picker-hint-{label}")
                    }).child(hint.clone()))
            });
        }
        div()
            .key_context("Picker")
            .on_action(cx.listener(Self::on_help))
            .when(self.on_create.is_some(), |this| this.on_action(cx.listener(Self::prompt_create)))
            .when(self.on_side.is_some(), |this| this.on_action(cx.listener(Self::on_pick_to_side)))
            .child(command)
    }
}
