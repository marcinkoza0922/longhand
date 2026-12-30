//! Searchable, non-modal planning menus. Keep the search and keyboard position
//! across changes while deriving the checks and counts from the live view.

use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::radio::Radio;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::outline::Column;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Filters,
    Field(&'static str),
    Details,
    Options,
    Columns,
    Content,
    Heading(Column),
}

pub(crate) struct Dropdown {
    pub kind: Kind,
    filter_group: Option<&'static str>,
    pub(super) viewport: Size<Pixels>,
    focus: FocusHandle,
    search: Entity<InputState>,
    _subscription: Subscription,
    _blur: Subscription,
    scroll: ScrollHandle,
    selected: usize,
    navigating: bool,
}

pub(crate) trait Host: Focusable + Sized + 'static {
    fn dropdown(&mut self) -> &mut Option<Dropdown>;

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dropdown().take().is_some() {
            cx.notify();
        }
        self.focus_handle(cx).focus(window, cx);
    }

    fn filter_group(&mut self, group: Option<&'static str>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.dropdown() {
            menu.filter_group = group;
            menu.selected = 0;
            menu.navigating = false;
            menu.scroll.set_offset(point(px(0.), px(0.)));
            menu.search.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.focus(window, cx);
            });
            cx.notify();
        }
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dropdown().as_ref().is_some_and(|menu| menu.filter_group.is_some()) {
            self.filter_group(None, window, cx);
        } else {
            self.dismiss(window, cx);
        }
    }

    fn show(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = match kind {
            Kind::Filters => "Find a filter…",
            Kind::Field(_) => "Find a value…",
            Kind::Content | Kind::Details => "Find a field…",
            Kind::Options => "Find an option…",
            Kind::Columns => "Find a column…",
            Kind::Heading(_) => "Find an action…",
        };
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let focus = cx.focus_handle();
        let blur = cx.on_focus_out(&focus, window, |this, _, _, cx| {
            // A workspace shortcut can switch views without an outside click.
            *this.dropdown() = None;
            cx.notify();
        });
        let subscription = cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(menu) = this.dropdown()
            {
                menu.selected = 0;
                menu.navigating = false;
                menu.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
        });
        search.read(cx).focus_handle(cx).focus(window, cx);
        *self.dropdown() = Some(Dropdown {
            kind,
            filter_group: None,
            viewport: window.viewport_size(),
            focus,
            search,
            _subscription: subscription,
            _blur: blur,
            scroll: ScrollHandle::new(),
            selected: 0,
            navigating: false,
        });
        cx.notify();
    }
}

enum Choice {
    Action,
    Check(bool),
    Radio(bool),
}

pub(crate) struct Row<T> {
    pub name: String,
    pub detail: String,
    pub key: String,
    pub hint: String,
    choice: Choice,
    pub disabled: bool,
    pub separator: bool,
    pub action: T,
}

impl<T> Row<T> {
    pub fn new(name: impl Into<String>, action: T) -> Self {
        Self {
            name: name.into(),
            action,
            detail: String::new(),
            key: String::new(),
            hint: String::new(),
            choice: Choice::Action,
            disabled: false,
            separator: false,
        }
    }

    pub fn is_checked(&self) -> bool {
        matches!(self.choice, Choice::Check(true))
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.choice = Choice::Check(checked);
        self
    }

    pub fn radio(mut self, selected: bool) -> Self {
        self.choice = Choice::Radio(selected);
        self
    }
}

type Pick<V, T> = fn(&mut V, T, &mut Window, &mut Context<V>);

impl Dropdown {
    pub fn field(&self) -> Option<&'static str> {
        if let Kind::Field(field) = self.kind { Some(field) } else { self.filter_group }
    }

    pub fn searching(&self, cx: &App) -> bool {
        !self.search.read(cx).value().trim().is_empty()
    }

    fn activate<V: Host, T>(
        view: &mut V,
        action: T,
        selected: usize,
        pick: Pick<V, T>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        if let Some(menu) = view.dropdown() {
            menu.selected = selected;
            menu.navigating = true;
            menu.search.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            });
            pick(view, action, window, cx);
        }
    }

    fn row<V: Host, T: Clone + 'static>(
        &self,
        ix: usize,
        row: &Row<T>,
        active: bool,
        pick: Pick<V, T>,
        cx: &mut Context<V>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (muted, hover, selected) = (theme.muted_foreground, theme.list_hover, theme.list_active);
        let name = row.name.clone();
        let label = h_flex()
            .gap_2()
            .min_w_0()
            .flex_1()
            .child(div().min_w_0().truncate().child(name.clone()))
            .when(!row.detail.is_empty(), |this| {
                this.child(div().min_w_0().truncate().text_xs().text_color(muted).child(row.detail.clone()))
            })
            .child(div().flex_1())
            .when(!row.hint.is_empty(), |this| {
                this.child(div().flex_none().text_color(muted).text_xs().child(row.hint.clone()))
            });
        let element = h_flex()
            .id(("planning-row", ix))
            .debug_selector(move || format!("planning-choice-{name}"))
            .w_full()
            .flex_none()
            .rounded_sm()
            .when(row.separator, |this| this.mt_1().border_t_1().border_color(theme.border))
            .when(!row.disabled, |this| this.cursor_pointer().hover(|s| s.bg(hover)))
            .when(active && !row.disabled, |this| this.bg(selected));
        let action = row.action.clone();
        let choose = move |this: &mut V, window: &mut Window, cx: &mut Context<V>| {
            Self::activate(this, action.clone(), ix, pick, window, cx);
        };
        match row.choice {
            Choice::Radio(selected) => element.child(
                Radio::new(("planning-radio", ix))
                    .checked(selected)
                    .disabled(row.disabled)
                    .accessibility_label(format!("{} {}", row.detail, row.name).trim().to_owned())
                    .when(self.kind != Kind::Options, |control| {
                        control.tooltip(format!("{}  {}  {}", row.name, row.detail, row.key))
                    })
                    .small()
                    .w_full()
                    .h(px(28.))
                    .px_2()
                    .items_center()
                    .child(label)
                    .on_change(cx.listener(move |this, _, window, cx| choose(this, window, cx))),
            ),
            Choice::Check(checked) => element.child(
                Checkbox::new(("planning-check", ix))
                    .checked(checked)
                    .disabled(row.disabled)
                    .accessibility_label(row.name.clone())
                    .when(self.kind != Kind::Options, |control| {
                        control.tooltip(format!("{}  {}  {}", row.name, row.detail, row.key))
                    })
                    .small()
                    .w_full()
                    .h(px(28.))
                    .px_2()
                    .items_center()
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| choose(this, window, cx))),
            ),
            Choice::Action => element
                .h(px(28.))
                .px_2()
                .when(row.disabled, |this| this.text_color(muted))
                .child(label)
                .when(!row.disabled, |row| row.on_click(cx.listener(move |this, _, window, cx| choose(this, window, cx)))),
        }
        .into_any_element()
    }

    pub fn render<V: Host, T: Clone + 'static>(
        &self,
        title: Option<String>,
        mut rows: Vec<Row<T>>,
        pick: Pick<V, T>,
        cx: &mut Context<V>,
    ) -> AnyElement {
        let query = self.search.read(cx).value().trim().to_lowercase();
        if !query.is_empty() {
            rows.retain(|row| {
                let text = format!("{} {} {}", row.name, row.detail, row.key).to_lowercase();
                query.split_whitespace().all(|word| text.contains(word))
            });
            rows.sort_by_key(|row| !row.name.to_lowercase().starts_with(&query));
        }
        let selected = self.selected.min(rows.len().saturating_sub(1));
        let action = rows.get(selected).filter(|row| !row.disabled).map(|row| row.action.clone());
        let activate = move |this: &mut V, window: &mut Window, cx: &mut Context<V>| {
            if let Some(action) = &action {
                Self::activate(this, action.clone(), selected, pick, window, cx);
            }
        };
        let confirm = activate.clone();
        let room = self.viewport.width - px(16.);
        let width = match self.kind {
            Kind::Options => px(312.),
            Kind::Filters | Kind::Field(_) => px(348.),
            Kind::Content | Kind::Details | Kind::Columns | Kind::Heading(_) => px(238.),
        }.min(room);
        let children: Vec<_> =
            rows.iter().enumerate().map(|(ix, row)| self.row(ix, row, ix == selected, pick, cx)).collect();
        let list = v_flex()
            .id("planning-choices")
            .w_full()
            .min_h_0()
            .when(self.kind != Kind::Options, |list| list.max_h(px(326.)))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .when(rows.is_empty(), |this| {
                this.child(div().p_2().text_color(cx.theme().muted_foreground).child("No matches"))
            })
            .children(children);
        let menu = v_flex()
            .id("planning-dropdown")
            .track_focus(&self.focus)
            .debug_selector(|| "planning-dropdown".into())
            .w(width)
            .max_h(self.viewport.height - px(16.))
            .p_1()
            .gap_1()
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .rounded_md()
            .shadow_lg()
            .text_color(cx.theme().foreground)
            .text_sm()
            .occlude()
            .when_some(title, |this, title| {
                this.child(
                    h_flex()
                        .flex_none()
                        .gap_2()
                        .px_2()
                        .text_xs()
                        .when(self.filter_group.is_some(), |bar| {
                            bar.child(
                                Button::new("all-filters")
                                    .xsmall()
                                    .outline()
                                    .label("‹ All filters")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.filter_group(None, window, cx);
                                    })),
                            )
                        })
                        .child(div().truncate().child(title)),
                )
            })
            .child(div().flex_none().child(Input::new(&self.search).small().aria_label("Search choices")))
            .child(list.relative().vertical_scrollbar(&self.scroll))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.dismiss(window, cx)))
            // A dataset browser has its own dialog bindings. Enter and Escape
            // belong to the open dropdown until the writer dismisses it.
            .capture_action(cx.listener(move |this, _: &gpui_base::actions::Confirm, window, cx| {
                cx.stop_propagation();
                confirm(this, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &gpui_base::actions::Cancel, window, cx| {
                cx.stop_propagation();
                this.back(window, cx);
            }))
            .capture_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let Some(menu) = this.dropdown() else { return };
                match event.keystroke.key.as_str() {
                    "escape" => this.back(window, cx),
                    "tab" => this.dismiss(window, cx),
                    "up" | "down" => {
                        menu.navigating = true;
                        menu.selected = if event.keystroke.key == "up" {
                            (0..selected).rev().find(|&ix| rows.get(ix).is_some_and(|r| !r.disabled)).unwrap_or(selected)
                        } else {
                            (selected + 1..rows.len()).find(|&ix| rows.get(ix).is_some_and(|r| !r.disabled)).unwrap_or(selected)
                        };
                        menu.scroll.scroll_to_item(menu.selected);
                        cx.notify();
                    }
                    "space" if !query.is_empty() && !menu.navigating => return,
                    "space" | "enter" => activate(this, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
                window.prevent_default();
            }));
        div()
            .absolute()
            .inset_0()
            // The button is an outside click too. Don't let it reopen the menu.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div().absolute().top_full().left_0().child(
                    deferred(anchored().offset(point(px(0.), px(3.))).snap_to_window_with_margin(px(8.)).child(menu))
                        .with_priority(gpui_base::POPUP_PRIORITY),
                ),
            )
            .into_any_element()
    }
}
