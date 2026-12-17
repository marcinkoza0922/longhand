//! Shared planning controls, the filter dropdown and the gaps between matches.

use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu};
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::fields::FieldKind;

use super::cards::{new_scene_button, words};
use super::dropdown::{Dropdown, Host, Kind, Row};
use super::model::custom::Condition;
use super::model::{Filters, Gap, Heading, Manuscript};
use super::{ClearFilters, FilterScenes, ToggleThreadLegend};
use crate::binder::BinderRef;
use crate::inspector::STATUSES;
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
#[derive(Clone)]
enum Filter {
    Apply(Filters),
    Prompt(String),
}

#[derive(Default)]
struct Choices(Vec<Row<Filter>>);

impl Choices {
    fn add(&mut self, section: &str, name: impl Into<String>, key: &str, filters: Filters, active: bool) {
        let mut row = Row::new(name, Filter::Apply(filters)).checked(active);
        row.detail = section.into();
        row.key = key.into();
        row.separator = self.0.last().is_some_and(|last| last.detail != row.detail);
        self.0.push(row);
    }
}

impl Manuscript {
    fn field_choices(&self, choices: &mut Choices) {
        let current = &self.planning.filters;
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
            choices.add(&field.name, "Missing", &field.id, change((!missing).then_some(Condition::Missing)), missing);
            let prompt = match field.kind {
                FieldKind::Number | FieldKind::Date => Some("Range…"),
                FieldKind::Text | FieldKind::Longtext | FieldKind::List => Some("Contains…"),
                FieldKind::Enum | FieldKind::Bool | FieldKind::Ref | FieldKind::Scene | FieldKind::Section => None,
            };
            if let Some(prompt) = prompt {
                let mut row = Row::new(prompt, Filter::Prompt(field.id.clone()));
                row.detail.clone_from(&field.name);
                row.hint = "Preview".into();
                choices.0.push(row);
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
                choices.add(&field.name, label.clone(), value, next, selected);
            }
        }
    }

    /// Include all used POVs and threads, even those with no matches left.
    fn choices(&self) -> Choices {
        let mut choices = Choices::default();
        let current = &self.planning.filters;
        let mut next = current.clone();
        next.missing_synopsis = !current.missing_synopsis;
        choices.add("", "Missing synopsis", "", next, current.missing_synopsis);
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
            choices.add("POV", name, id.as_str(), next, active);
        }
        let threads = self.threads();
        if let Some(id) = &current.thread
            && !threads.contains_key(id)
        {
            let next = Filters { thread: None, ..current.clone() };
            choices.add("Thread", id.to_string(), "", next, true);
        }
        for (id, thread) in threads {
            let mut next = current.clone();
            next.toggle_thread(id);
            choices.add("Thread", thread.title.clone(), id.as_str(), next, current.thread.as_ref() == Some(id));
        }
        for status in STATUSES {
            let mut next = current.clone();
            let active = current.status == Some(status);
            next.status = (!active).then_some(status);
            choices.add("Status", status.label(), "", next, active);
        }
        self.field_choices(&mut choices);
        // Show the result of adding or replacing a filter before it's picked.
        for row in &mut choices.0 {
            if let Filter::Apply(filters) = &row.action {
                let count = self.scenes.iter().filter(|scene| filters.matches(scene)).count();
                row.hint = if row.checked == Some(true) { format!("{count} if cleared") } else { scene_count(count) };
            }
        }
        choices
    }

    pub(super) fn filter_menu<V: Host + EventEmitter<StoryEvent>>(
        &self,
        menu: &Dropdown,
        cx: &mut Context<V>,
    ) -> AnyElement {
        let n = self.scenes.iter().filter(|scene| self.planning.filters.matches(scene)).count();
        let title = format!("{} · One POV, thread and status each", scene_count(n));
        menu.render(
            Some(title),
            self.choices().0,
            |this, choice, window, cx| match choice {
                Filter::Apply(filters) => cx.emit(StoryEvent::FilterScenes(filters)),
                Filter::Prompt(id) => {
                    this.dismiss(window, cx);
                    cx.emit(StoryEvent::FilterField(id));
                }
            },
            cx,
        )
    }

    fn active_filters(&self) -> Vec<(String, Filters)> {
        let filters = &self.planning.filters;
        let mut names = Vec::new();
        if let Some(id) = &filters.pov {
            let name = self.povs().get(id).copied().unwrap_or(id.as_str());
            names.push((format!("POV {name}"), Filters { pov: None, ..filters.clone() }));
        }
        if let Some(id) = &filters.thread {
            let title = self.threads().get(id).map_or(id.as_str(), |thread| &thread.title);
            names.push((format!("Thread “{title}”"), Filters { thread: None, ..filters.clone() }));
        }
        if let Some(status) = filters.status {
            names.push((status.label().to_owned(), Filters { status: None, ..filters.clone() }));
        }
        if filters.missing_synopsis {
            names.push(("Missing synopsis".to_owned(), Filters { missing_synopsis: false, ..filters.clone() }));
        }
        for (id, condition) in &filters.custom {
            let field = self.fields.iter().find(|f| f.id == *id);
            let mut next = filters.clone();
            next.custom.remove(id);
            names.push((
                field.map_or_else(|| format!("{id} is missing. Clear its filter"), |f| f.label(condition)),
                next,
            ));
        }
        names
    }

    /// Keep the result count and Clear within reach even in a narrow pane.
    fn filter_bar<V: EventEmitter<StoryEvent> + Focusable>(
        &self,
        focus: &FocusHandle,
        cx: &mut Context<V>,
    ) -> Option<AnyElement> {
        let filters = &self.planning.filters;
        if !filters.active() {
            return None;
        }
        let n = self.scenes.iter().filter(|scene| filters.matches(scene)).count();
        let count = if n == 0 { "No matches".to_owned() } else { format!("{n} of {}", scene_count(self.scenes.len())) };
        let hover = cx.theme().list_hover;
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
                    h_flex()
                        .id("filter-summary")
                        .flex_1()
                        .min_w_0()
                        .max_h(px(72.))
                        .flex_wrap()
                        .overflow_y_scroll()
                        .gap_1()
                        .children(self.active_filters().into_iter().enumerate().map(|(ix, (label, next))| {
                            let name = label.clone();
                            h_flex()
                                .id(("remove-filter", ix))
                                .debug_selector(move || format!("remove-filter-{name}"))
                                .flex_none()
                                .max_w_full()
                                .gap_1()
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .bg(cx.theme().list_active)
                                .cursor_pointer()
                                .hover(|s| s.bg(hover))
                                .tooltip(crate::keys::tip(format!("Remove filter · {label}")))
                                .child(div().max_w(px(160.)).truncate().child(label))
                                .child("×")
                                .on_click(cx.listener(move |view, _, window, cx| {
                                    view.focus_handle(cx).focus(window, cx);
                                    cx.emit(StoryEvent::FilterScenes(next.clone()));
                                }))
                        })),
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
        .dropdown_caret(matches!(id, "filter-scenes" | "columns" | "card-details"))
        .label(label)
        .tooltip(crate::keys::tooltip(tip, &action, cx))
        .on_click(move |_, window, cx| {
            focus.focus(window, cx);
            focus.dispatch_action(&action, window, cx);
        });
    div().debug_selector(move || id.into()).flex_none().child(button).into_any_element()
}

pub(super) struct Header {
    pub width: Pixels,
    pub compact: Option<bool>,
    pub legend: bool,
    pub popup: Option<(Kind, AnyElement)>,
}

impl Header {
    pub(super) fn render<V: EventEmitter<StoryEvent> + Focusable>(
        self,
        book: &Manuscript,
        focus: &FocusHandle,
        cx: &mut Context<V>,
    ) -> Div {
        let Self { width, compact, legend, mut popup } = self;
        let details = compact.is_some();
        let narrow = width < px(if details { 500. } else { 380. });
        let small = width < px(345.);
        let mut attach = |button: AnyElement, kind: Kind| {
            let menu = popup.take_if(|(k, _)| *k == kind);
            div().relative().flex_none().child(button).children(menu.map(|(_, menu)| menu)).into_any_element()
        };
        let filter = attach(
            button("filter-scenes", "Filter", "Filter scenes", FilterScenes, book.planning.filters.active(), focus, cx),
            Kind::Filters,
        );
        let layout = match compact {
            Some(on) => button("compact", "Compact", "Toggle compact cards", super::ToggleCompactCards, on, focus, cx),
            None => attach(
                button("columns", "Columns", "Choose outline columns", super::ChooseColumns, false, focus, cx),
                Kind::Columns,
            ),
        };
        let extras = if narrow {
            let context = focus.clone();
            let more =
                Button::new("planning-more").xsmall().outline().label("More").dropdown_caret(true).dropdown_menu(
                    move |menu: PopupMenu, _, _| {
                        menu.action_context(context.clone())
                            .when(small, |m| m.menu("New scene", Box::new(crate::workspace::NewScene)))
                            .when(details, |m| m.menu("Card details", Box::new(super::ChooseCardDetails)))
                            .menu_with_check("Thread legend", legend, Box::new(ToggleThreadLegend))
                    },
                );
            attach(more.into_any_element(), Kind::Details)
        } else {
            h_flex()
                .flex_none()
                .gap_2()
                .when(details, |this| {
                    this.child(attach(
                        button(
                            "card-details",
                            "Card details",
                            "Choose fields on cards",
                            super::ChooseCardDetails,
                            false,
                            focus,
                            cx,
                        ),
                        Kind::Details,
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
                ))
                .into_any_element()
        };
        v_flex()
            .flex_none()
            .w_full()
            .child(
                h_flex()
                    .flex_none()
                    .flex_wrap()
                    .w_full()
                    .px_2()
                    .py_1p5()
                    .gap_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .children(
                        book.scope
                            .clone()
                            .map(|scope| div().min_w_0().max_w(px(185.)).truncate().text_sm().child(scope)),
                    )
                    .when(!small, |this| this.child(new_scene_button(focus, cx)))
                    .child(filter)
                    .child(layout)
                    .child(extras),
            )
            .children(book.filter_bar(focus, cx))
            .when(legend, |this| this.child(book.legend(cx)))
    }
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
