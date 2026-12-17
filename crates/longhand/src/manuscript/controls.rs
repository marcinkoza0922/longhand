//! Shared planning controls, the filter picker and the gaps between matches.

use std::collections::BTreeMap;

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::fields::FieldKind;

use super::cards::{new_scene_button, words};
use super::model::custom::Condition;
use super::model::{Filters, Gap, Heading, Manuscript};
use super::{ClearFilters, FilterScenes, ToggleThreadLegend};
use crate::binder::BinderRef;
use crate::inspector::STATUSES;
use crate::picker::{Picker, PickerItem, Section};
use crate::story::StoryEvent;
use crate::story::colors::thread_color;

fn scene_count(n: usize) -> String {
    if n == 1 { "1 scene".to_owned() } else { format!("{n} scenes") }
}

pub(super) fn gap(gap: Gap, cx: &App) -> Div {
    let label = format!("{} between matches · {}", scene_count(gap.scenes), words(gap.words));
    let rule = || div().flex_1().h(px(1.)).bg(cx.theme().border);
    h_flex()
        .debug_selector(move || format!("planning-gap-{}-{}", gap.scenes, gap.words))
        .w_full()
        .px_4()
        .py_1()
        .gap_3()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(rule())
        .child(label)
        .child(rule())
}

/// What a choice will show, with the other filters left in place.
#[derive(Default)]
struct Choices {
    items: Vec<PickerItem>,
    filters: Vec<Filters>,
    sections: Vec<Section>,
    prompts: BTreeMap<usize, String>,
}

impl Choices {
    fn add(&mut self, section: &str, item: PickerItem, filters: Filters, active: bool) {
        if self.sections.last().is_none_or(|group| group.heading != section) {
            self.sections.push(Section { heading: section.to_owned().into(), items: Vec::new() });
        }
        if let Some(group) = self.sections.last_mut() {
            group.items.push(self.items.len());
        }
        self.items.push(if active { item.keys(Some("✓ Remove".into())) } else { item });
        self.filters.push(filters);
    }
}

impl Manuscript {
    fn field_choices(&self, choices: &mut Choices) {
        let current = &self.planning.filters;
        for (id, condition) in &current.custom {
            let field = self.fields.iter().find(|f| f.id == *id);
            let label = field.map_or_else(|| format!("{id} is missing. Clear its filter"), |f| f.label(condition));
            let mut next = current.clone();
            next.custom.remove(id);
            choices.add("Active field filters", PickerItem::new(label), next, true);
        }
        for field in &self.fields {
            let active = current.custom.get(&field.id);
            let change = |condition: Option<Condition>| {
                let mut next = current.clone();
                if let Some(condition) = condition {
                    next.custom.insert(field.id.clone(), condition);
                } else {
                    next.custom.remove(&field.id);
                }
                next
            };
            let missing = active == Some(&Condition::Missing);
            let item = PickerItem::new("Missing").detail(field.name.clone());
            choices.add(&field.name, item, change((!missing).then_some(Condition::Missing)), missing);
            let prompt = match field.kind {
                FieldKind::Number | FieldKind::Date => Some("Range…"),
                FieldKind::Text | FieldKind::Longtext | FieldKind::List => Some("Contains…"),
                FieldKind::Enum | FieldKind::Bool | FieldKind::Ref | FieldKind::Scene | FieldKind::Section => None,
            };
            if let Some(prompt) = prompt {
                choices.prompts.insert(choices.items.len(), field.id.clone());
                let item = PickerItem::new(prompt).detail(field.name.clone()).keys(Some("Preview".into()));
                choices.add(&field.name, item, current.clone(), false);
            }
            for (value, label) in &field.choices {
                let mut values = match active {
                    Some(Condition::Any(values)) => values.clone(),
                    Some(Condition::Missing | Condition::Contains(_) | Condition::Range { .. }) | None => Vec::new(),
                };
                let selected = values.contains(value);
                if selected {
                    values.retain(|v| v != value);
                } else {
                    if field.kind == FieldKind::Bool {
                        values.clear();
                    }
                    values.push(value.clone());
                }
                let next = change((!values.is_empty()).then_some(Condition::Any(values)));
                let item = PickerItem::new(label.clone()).detail(format!("{} · {value}", field.name));
                choices.add(&field.name, item, next, selected);
            }
        }
    }

    /// Include all used POVs and threads, even those with no matches left.
    fn choices(&self) -> Choices {
        let mut choices = Choices::default();
        let current = &self.planning.filters;
        if current.active() {
            choices.add("Scenes", PickerItem::new("Clear filters"), Filters::default(), false);
        }
        let mut next = current.clone();
        next.missing_synopsis = !current.missing_synopsis;
        choices.add("Scenes", PickerItem::new("Missing synopsis"), next, current.missing_synopsis);
        let mut povs = self.povs();
        // After the last scene using this POV or thread changes, the writer
        // can still remove just that filter.
        if let Some(id) = &current.pov {
            povs.entry(id).or_insert(id.as_str());
        }
        for (id, name) in povs {
            let mut next = current.clone();
            let active = current.pov.as_ref() == Some(id);
            next.pov = (!active).then(|| id.clone());
            choices.add("POV", PickerItem::new(name.to_owned()).detail(format!("POV · {id}")), next, active);
        }
        let threads = self.threads();
        if let Some(id) = &current.thread
            && !threads.contains_key(id)
        {
            let next = Filters { thread: None, ..current.clone() };
            choices.add("Thread", PickerItem::new(id.to_string()).detail("Thread"), next, true);
        }
        for (id, thread) in threads {
            let mut next = current.clone();
            next.toggle_thread(id);
            let item = PickerItem::new(thread.title.clone()).detail(format!("Thread · {id}"));
            choices.add("Thread", item, next, current.thread.as_ref() == Some(id));
        }
        for status in STATUSES {
            let mut next = current.clone();
            let active = current.status == Some(status);
            next.status = (!active).then_some(status);
            choices.add("Status", PickerItem::new(status.label()).detail("Status"), next, active);
        }
        self.field_choices(&mut choices);
        // Show the result of adding or replacing a filter before it's picked.
        for (item, filters) in choices.items.iter_mut().zip(&choices.filters) {
            if item.keys.is_none() {
                let count = self.scenes.iter().filter(|scene| filters.matches(scene)).count();
                item.keys = Some(scene_count(count).into());
            }
        }
        choices
    }

    pub(super) fn pick_filter<V: EventEmitter<StoryEvent>>(&self, window: &mut Window, cx: &mut Context<V>) {
        let Choices { items, filters, sections, prompts } = self.choices();
        let view = cx.entity().downgrade();
        let pick = move |ix: usize, _: &mut Window, cx: &mut App| {
            let Some(filters) = filters.get(ix).cloned() else { return };
            // The view may have closed with the window.
            let event = match prompts.get(&ix) {
                Some(id) => StoryEvent::FilterField(id.clone()),
                None => StoryEvent::FilterScenes(filters),
            };
            view.update(cx, |_, cx| cx.emit(event)).ok();
        };
        Picker::open("Filter scenes by POV, thread, status, synopsis or planning field…", items, pick, window, cx)
            .update(cx, |picker, _| {
                picker.set_sections(sections);
                picker.set_help("planning.md#filtering-scenes");
            });
    }

    fn summary(&self) -> String {
        let filters = &self.planning.filters;
        let mut names = Vec::new();
        if let Some(id) = &filters.pov {
            let name = self.povs().get(id).copied().unwrap_or(id.as_str());
            names.push(format!("POV {name}"));
        }
        if let Some(id) = &filters.thread {
            let title = self.threads().get(id).map_or(id.as_str(), |thread| &thread.title);
            names.push(format!("Thread “{title}”"));
        }
        if let Some(status) = filters.status {
            names.push(status.label().to_owned());
        }
        if filters.missing_synopsis {
            names.push("Missing synopsis".to_owned());
        }
        for (id, condition) in &filters.custom {
            let field = self.fields.iter().find(|f| f.id == *id);
            names.push(field.map_or_else(|| format!("{id} is missing. Clear its filter"), |f| f.label(condition)));
        }
        names.join(" · ")
    }

    /// Keep the result count and Clear within reach even in a narrow pane.
    pub(super) fn filter_bar(&self, focus: &FocusHandle, cx: &App) -> Option<AnyElement> {
        let filters = &self.planning.filters;
        if !filters.active() {
            return None;
        }
        let n = self.scenes.iter().filter(|scene| filters.matches(scene)).count();
        let count = if n == 0 { "No matches".to_owned() } else { format!("{n} of {}", scene_count(self.scenes.len())) };
        let summary = self.summary();
        Some(
            h_flex()
                .debug_selector(move || format!("planning-matches-{n}"))
                .w_full()
                .flex_none()
                .gap_3()
                .px_3()
                .py_1()
                .border_b_1()
                .border_color(cx.theme().border)
                .text_xs()
                .child(div().flex_none().child(count))
                .child(
                    div()
                        .id("filter-summary")
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(cx.theme().muted_foreground)
                        .tooltip(crate::keys::tip(summary.clone()))
                        .child(summary),
                )
                .child(button("clear-filters", "Clear", "Clear all scene filters", ClearFilters, false, focus, cx))
                .into_any_element(),
        )
    }

    pub(super) fn legend<V: EventEmitter<StoryEvent> + Focusable>(&self, cx: &mut Context<V>) -> AnyElement {
        let threads = self.threads();
        let hover = cx.theme().list_hover;
        h_flex()
            .id("thread-legend")
            .debug_selector(|| "thread-legend".into())
            .flex_none()
            .overflow_x_scroll()
            .w_full()
            .gap_2()
            .px_3()
            .py_1()
            .text_xs()
            .border_b_1()
            .border_color(cx.theme().border)
            .when(threads.is_empty(), |row| row.child("No scenes have threads yet."))
            .children(threads.into_iter().map(|(id, thread)| {
                let color = thread_color(thread.color.as_deref(), thread.index, cx);
                let active = self.planning.filters.thread.as_ref() == Some(id);
                let mut next = self.planning.filters.clone();
                next.toggle_thread(id);
                h_flex()
                    .id(("legend", thread.index))
                    .debug_selector(|| format!("legend-{id}"))
                    .flex_none()
                    .gap_1p5()
                    .px_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|s| s.bg(hover))
                    .when(active, |this| this.bg(cx.theme().list_active))
                    .child(div().size(px(8.)).rounded_full().bg(color))
                    .child(thread.title.clone())
                    .tooltip(crate::keys::tip(format!(
                        "{} · {id}",
                        if active { "Remove filter" } else { "Filter by thread" }
                    )))
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.focus_handle(cx).focus(window, cx);
                        cx.emit(StoryEvent::FilterScenes(next.clone()));
                    }))
            }))
            .into_any_element()
    }
}

fn button(
    id: &'static str,
    label: &'static str,
    tip: &str,
    action: impl Action,
    selected: bool,
    focus: &FocusHandle,
    cx: &App,
) -> AnyElement {
    let focus = focus.clone();
    let button = Button::new(id)
        .xsmall()
        .outline()
        .selected(selected)
        .label(label)
        .tooltip(crate::keys::tooltip(tip, &action, cx))
        .on_click(move |_, window, cx| {
            focus.focus(window, cx);
            focus.dispatch_action(&action, window, cx);
        });
    div().debug_selector(move || id.into()).flex_none().child(button).into_any_element()
}

pub(super) fn header<V: EventEmitter<StoryEvent> + Focusable>(
    title: AnyElement,
    book: &Manuscript,
    compact: Option<bool>,
    legend: bool,
    focus: &FocusHandle,
    cx: &mut Context<V>,
) -> Div {
    let layout = match compact {
        Some(on) => button("compact", "Compact", "Toggle compact cards", super::ToggleCompactCards, on, focus, cx),
        None => button("columns", "Columns…", "Choose outline columns", super::ChooseColumns, false, focus, cx),
    };
    v_flex()
        .flex_none()
        .w_full()
        .child(
            crate::story::toolbar::header(cx)
                .child(title)
                .children(
                    book.scope.clone().map(|scope| div().min_w_0().max_w(px(185.)).truncate().text_sm().child(scope)),
                )
                .child(new_scene_button(focus, cx))
                .child(button(
                    "filter-scenes",
                    "Filter…",
                    "Filter scenes",
                    FilterScenes,
                    book.planning.filters.active(),
                    focus,
                    cx,
                ))
                .child(layout)
                .when(compact.is_some() && book.fields.iter().any(|f| f.scene), |bar| {
                    bar.child(button(
                        "card-details",
                        "Card details…",
                        "Choose fields on cards",
                        super::ChooseCardDetails,
                        false,
                        focus,
                        cx,
                    ))
                })
                .child(button(
                    "toggle-legend",
                    "Legend",
                    "Show thread names and colors",
                    ToggleThreadLegend,
                    legend,
                    focus,
                    cx,
                )),
        )
        .children(book.filter_bar(focus, cx))
        .when(legend, |this| this.child(book.legend(cx)))
}

/// Section answers stay below the heading even when the card grid narrows.
pub(super) fn details<V: EventEmitter<StoryEvent>>(heading: &Heading, cx: &mut Context<V>) -> Vec<AnyElement> {
    let Some(id) = &heading.section else { return Vec::new() };
    heading
        .details
        .iter()
        .map(|(key, name, value)| {
            let label = format!("{name} · {value}");
            let target = BinderRef::Section(id.clone());
            let key = key.clone();
            div()
                .id(SharedString::from(format!("detail-{id}-{key}")))
                .debug_selector(|| format!("detail-{id}-{key}"))
                .px_4()
                .w_full()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .truncate()
                .cursor_pointer()
                .hover(|s| s.underline())
                .tooltip(crate::keys::tip(label.clone()))
                .child(label.replace('\n', " "))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(StoryEvent::EditField { target: target.clone(), key: key.clone() });
                }))
                .into_any_element()
        })
        .collect()
}
