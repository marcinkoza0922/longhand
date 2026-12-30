//! Shared planning controls, the filter dropdown and the gaps between matches.

mod header;
pub(super) use header::{Content, Header, delete_button, details, drill_button, section_add_button};

use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use super::cards::words;
use super::dropdown::{Dropdown, Host, Row};
use super::model::{Filters, Gap, HintFilter, Manuscript};
use longhand_core::structure::CollationHint;
use super::ClearFilters;
use crate::inspector::STATUSES;
use crate::story::StoryEvent;
use crate::story::colors::thread_color;

/// The parent handles dragging across the whole card or row.
pub(super) fn drag_grip(cx: &App) -> Div {
    let foreground = cx.theme().foreground;
    h_flex()
        .flex_none()
        .h_4()
        .justify_center()
        .gap(px(2.))
        .cursor_grab()
        .opacity(0.65)
        .hover(|grip| grip.opacity(1.))
        .children((0..2).map(|_| {
            div().flex().flex_col().gap(px(2.)).children((0..3).map(|_| {
                div().size(px(3.)).rounded_full().bg(foreground)
            }))
        }))
}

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

#[derive(Clone, Copy)]
pub(crate) enum FilterScope {
    Tree,
    Unplaced,
    Threads,
}

impl FilterScope {
    pub fn planning(unplaced: bool) -> Self {
        if unplaced { Self::Unplaced } else { Self::Tree }
    }

    fn count(self, book: &Manuscript, filters: &Filters) -> usize {
        match self {
            Self::Tree => book.match_count(filters),
            Self::Unplaced => book.scenes.iter().filter(|scene| scene.document.is_none() && filters.matches(scene)).count(),
            Self::Threads => book.scenes.iter().filter(|scene| filters.matches(scene)).count(),
        }
    }

    fn label(self, count: usize) -> String {
        match self {
            Self::Threads => scene_count(count),
            Self::Tree | Self::Unplaced if count == 1 => "1 item".into(),
            Self::Tree | Self::Unplaced => format!("{count} items"),
        }
    }
}

/// What a choice will show, with the other filters left in place.
#[derive(Clone)]
enum Filter {
    Apply(Filters),
    Open(&'static str),
}

struct Choices {
    rows: Vec<Row<Filter>>,
    group: Option<&'static str>,
    searching: bool,
}

impl Choices {
    fn group<T: PartialEq>(
        &mut self,
        section: &'static str,
        current: &Filters,
        field: fn(&mut Filters) -> &mut Option<T>,
        items: impl IntoIterator<Item = (T, String, String)>,
    ) {
        if self.group.is_some_and(|group| group != section) {
            return;
        }
        let mut items = items.into_iter().peekable();
        let Some((value, name, key)) = items.next() else { return };
        let mut cleared = current.clone();
        let selected = field(&mut cleared).take();
        let multiple = items.peek().is_some();
        if self.group.is_none() && !self.searching {
            let mut row = Row::new(section, Filter::Open(section));
            row.hint = "›".into();
            row.detail = std::iter::once((value, name, key)).chain(items)
                .find(|(v, _, _)| selected.as_ref() == Some(v))
                .map_or_else(|| "Any".into(), |(_, name, _)| name);
            self.rows.push(row);
            return;
        }
        if multiple {
            let any = Row::new(format!("Any {section}"), Filter::Apply(cleared.clone()))
                .radio(selected.is_none());
            self.rows.push(any);
        }
        for (value, name, key) in std::iter::once((value, name, key)).chain(items) {
            let active = selected.as_ref() == Some(&value);
            let mut next = cleared.clone();
            if multiple || !active {
                *field(&mut next) = Some(value);
            }
            let row = Row::new(name, Filter::Apply(next));
            let mut row = if multiple { row.radio(active) } else { row.checked(active) };
            if self.group.is_none() || !multiple {
                row.detail = section.into();
            }
            row.key = key;
            self.rows.push(row);
        }
    }
}

impl Manuscript {
    /// Include all used POVs and threads, even those with no matches left.
    fn choices(&self, scope: FilterScope, group: Option<&'static str>, searching: bool) -> Vec<Row<Filter>> {
        let mut choices = Choices { rows: Vec::new(), group, searching };
        let current = &self.planning.filters;
        if group.is_none() {
            let next = Filters { missing_synopsis: !current.missing_synopsis, ..current.clone() };
            choices.rows.push(Row::new("Missing synopsis", Filter::Apply(next)).checked(current.missing_synopsis));
        }
        let hints = std::iter::once(HintFilter::Unassigned)
            .chain(CollationHint::ALL.into_iter().map(HintFilter::Assigned));
        choices.group("Hint", current, |f| &mut f.hint, hints.map(|h| (h, h.label().into(), String::new())));
        let mut povs = self.povs();
        // After the last scene using this POV or thread changes, the writer
        // can still remove just that filter.
        if let Some(id) = &current.pov {
            povs.entry(id).or_insert(id.as_str());
        }
        choices.group("POV", current, |f| &mut f.pov,
            povs.into_iter().map(|(id, name)| (id.clone(), name.into(), id.to_string())));
        let threads = self.threads();
        let missing = current.thread.iter().filter(|id| !threads.contains_key(*id))
            .map(|id| (id.clone(), id.to_string(), String::new()));
        let used = threads.iter().map(|(&id, thread)| (id.clone(), thread.title.clone(), id.to_string()));
        choices.group("Thread", current, |f| &mut f.thread, missing.chain(used));
        choices.group("Status", current, |f| &mut f.status,
            STATUSES.into_iter().map(|s| (s, s.label().into(), String::new())));
        // Show the result of adding or replacing a filter before it's picked.
        for row in &mut choices.rows {
            let Filter::Apply(filters) = &row.action else { continue };
            let count = scope.count(self, filters);
            row.hint = if row.is_checked() { format!("{count} if cleared") } else { scope.label(count) };
        }
        choices.rows
    }

    pub(crate) fn filter_menu<V: Host + EventEmitter<StoryEvent>>(
        &self,
        scope: FilterScope,
        menu: &Dropdown,
        cx: &mut Context<V>,
    ) -> AnyElement {
        let n = scope.count(self, &self.planning.filters);
        let group = if let super::dropdown::Kind::Field(field) = menu.kind { Some(field) } else { menu.filter_group };
        let title = format!("{} · {}", group.unwrap_or("Filter"), scope.label(n));
        menu.render(
            Some(title),
            self.choices(scope, group, menu.searching(cx)),
            |view, choice, window, cx| match choice {
                Filter::Open(group) => view.filter_group(Some(group), window, cx),
                Filter::Apply(filters) => {
                    if view.dropdown().as_ref().is_some_and(|menu| matches!(menu.kind, super::dropdown::Kind::Field(_))) {
                        view.dismiss(window, cx);
                    } else if view.dropdown().as_ref().is_some_and(|menu| menu.filter_group.is_some()) {
                        view.filter_group(None, window, cx);
                    }
                    cx.emit(StoryEvent::FilterScenes(filters));
                }
            },
            cx,
        )
    }

    fn active_filters(&self) -> Vec<(String, Filters)> {
        let filters = &self.planning.filters;
        let mut names = Vec::new();
        if let Some(hint) = filters.hint {
            names.push((format!("Hint {}", hint.label()), Filters { hint: None, ..filters.clone() }));
        }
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
        names
    }

    /// Keep the result count and Clear within reach even in a narrow pane.
    pub(crate) fn filter_bar<V: EventEmitter<StoryEvent> + Focusable>(
        &self,
        scope: FilterScope,
        focus: &FocusHandle,
        cx: &mut Context<V>,
    ) -> Option<AnyElement> {
        let filters = &self.planning.filters;
        if !filters.active() {
            return None;
        }
        let n = scope.count(self, filters);
        let count = if n == 0 { "No matches".to_owned() } else { format!("{n} of {}", scope.label(scope.count(self, &Filters::default()))) };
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
                        .flex_1()
                        .min_w_0()
                        .max_h(px(72.))
                        .flex_wrap()
                        .pr_3()
                        .gap_1()
                        .children(self.active_filters().into_iter().enumerate().map(|(ix, (label, next))| {
                            let name = label.clone();
                            let keyboard = next.clone();
                            let handle = cx.focus_handle().tab_stop(true);
                            h_flex()
                                .id(("remove-filter", ix))
                                .track_focus(&handle)
                                .focus(|chip|chip.border_1().border_color(cx.theme().ring))
                                .on_key_down(cx.listener(move |view,event:&KeyDownEvent,window,cx|{
                                    if matches!(event.keystroke.key.as_str(),"enter"|"space"|"delete"|"backspace"){
                                        cx.stop_propagation();
                                        view.focus_handle(cx).focus(window,cx);
                                        cx.emit(StoryEvent::FilterScenes(keyboard.clone()));
                                    }
                                }))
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
                        }))
                        .overflow_y_scrollbar()
                        .id("filter-summary"),
                )
                .child(button("clear-filters", "Clear", "Clear all filters", ClearFilters, false, focus, cx))
                .into_any_element(),
        )
    }

    pub(super) fn legend<V: EventEmitter<StoryEvent> + Focusable>(&self, cx: &mut Context<V>) -> AnyElement {
        let threads = self.threads();
        let hover = cx.theme().list_hover;
        div()
            .debug_selector(|| "thread-legend".into())
            .flex_none()
            .w_full()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .id("thread-legend")
                    .w_full()
                    .h(px(30.))
                    .items_center()
                    .gap_2()
                    .px_3()
                    .text_xs()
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
                            .items_center()
                            .gap_1p5()
                            .px_1p5()
                            .py_0p5()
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
                    .overflow_x_scrollbar(),
            )
            .into_any_element()
    }
}

pub(crate) fn button(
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
        .dropdown_caret(matches!(id, "filter-scenes" | "columns" | "thread-lanes"))
        .label(label)
        .tooltip(crate::keys::tooltip(tip, &action, cx))
        .on_click(move |_, window, cx| {
            focus.focus(window, cx);
            focus.dispatch_action(&action, window, cx);
        });
    div().debug_selector(move || id.into()).flex_none().child(button).into_any_element()
}
