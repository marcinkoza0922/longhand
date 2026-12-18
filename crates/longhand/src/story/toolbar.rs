//! Pieces of the story views' headers: the row itself, **New ▾**, and chips
//! that choose a mode, grouped under a label with the key that cycles them.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu};
use gpui_kit::component::scroll::{Scrollable, ScrollableElement as _};
use gpui_kit::component::{Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::binder::StoryView;
use crate::workspace::{NewEvent, NewFact, NewFactGroup, NewFinding, NewScene, NewThread};

/// The colors chips are drawn in.
#[derive(Clone, Copy)]
pub struct ChipColors {
    pub fg: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
}

impl ChipColors {
    pub fn of(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
            muted: theme.muted_foreground,
            border: theme.border,
            hover: theme.list_hover,
            selected: theme.list_active,
        }
    }
}

mod controls;
pub use controls::Controls;

/// A chip: `active` is the mode in use; a chip that isn't `enabled` is
/// dimmed.
pub fn chip(
    id: impl Into<ElementId>,
    label: &'static str,
    active: bool,
    enabled: bool,
    c: ChipColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_2()
        .h(px(20.))
        .flex()
        .items_center()
        .rounded_sm()
        .text_xs()
        .cursor_pointer()
        .text_color(if active && enabled { c.fg } else { c.muted })
        .when(active, |this| this.bg(c.selected).font_medium())
        .when(!active, |this| this.hover(|s| s.bg(c.hover)))
        .when(!enabled, |this| this.opacity(0.6))
        .child(label)
}

/// How tall every view's header is.
pub const HEADER_H: f32 = 36.;

/// The header row every view starts with: the view dropdown
/// (`crate::view_switcher::view_title`), then the view's own controls.
#[track_caller]
pub fn header(cx: &App) -> Scrollable<Div> {
    h_flex()
        .flex_none()
        .h(px(HEADER_H))
        .w_full()
        .px_3()
        .gap_2()
        .border_b_1()
        .border_color(cx.theme().border)
        .overflow_x_scrollbar()
}

/// What a view's **New ▾** makes: what it shows, the most fitting first.
fn makes(view: StoryView) -> Vec<(&'static str, Box<dyn Action>)> {
    match view {
        StoryView::Timeline => vec![("New event…", Box::new(NewEvent)), ("New scene", Box::new(NewScene))],
        StoryView::Knowledge => vec![
            ("New fact…", Box::new(NewFact)),
            ("New fact group…", Box::new(NewFactGroup)),
            ("New event…", Box::new(NewEvent)),
        ],
        StoryView::Findings => vec![("New finding…", Box::new(NewFinding))],
        StoryView::Progress => Vec::new(),
    }
}

/// **New ▾** for the Project Threads view.
pub fn new_threads_button(focus: &FocusHandle, cx: &App) -> AnyElement {
    let makes: Vec<(&'static str, Box<dyn Action>)> =
        vec![("New thread…", Box::new(NewThread)), ("New event…", Box::new(NewEvent))];
    let focus = focus.clone();
    let button = Button::new("story-new")
        .xsmall()
        .outline()
        .label("New")
        .dropdown_caret(true)
        .dropdown_menu(move |menu: PopupMenu, _, _| {
            let menu = menu.action_context(focus.clone());
            makes.iter().fold(menu, |menu, (label, action)| menu.menu(*label, action.boxed_clone()))
        });
    let _ = cx;
    div().debug_selector(|| "story-new".into()).flex_none().child(button).into_any_element()
}

/// **New ▾** in a view's header, or the one thing the view makes as a plain
/// button. `focus` is the view's, where the commands run.
pub fn new_button(view: StoryView, focus: &FocusHandle, cx: &App) -> AnyElement {
    let makes = makes(view);
    let button = Button::new("story-new").xsmall().outline();
    let focus = focus.clone();
    let button = match makes.as_slice() {
        [] => return div().into_any_element(),
        [(label, action)] => {
            let tooltip = crate::keys::tooltip(label.trim_end_matches('…'), action.as_ref(), cx);
            let action = action.boxed_clone();
            button
                .label("New…")
                .tooltip(tooltip)
                .on_click(move |_, window, cx| focus.dispatch_action(action.as_ref(), window, cx))
                .into_any_element()
        }
        _ => button
            .label("New")
            .dropdown_caret(true)
            .dropdown_menu(move |menu: PopupMenu, _, _| {
                let menu = menu.action_context(focus.clone());
                makes.iter().fold(menu, |menu, (label, action)| menu.menu(*label, action.boxed_clone()))
            })
            .into_any_element(),
    };
    div().debug_selector(|| "story-new".into()).flex_none().child(button).into_any_element()
}
