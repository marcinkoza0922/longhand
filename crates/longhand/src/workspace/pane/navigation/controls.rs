//! Measure the body after layout. The desk controls are an overlay, so
//! switching between placements never changes the width of the text.

use std::{cell::{Cell, RefCell}, rc::Rc};
use gpui_kit::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder as _;

use super::{Action, Pane, Scroll, Workspace};
use crate::binder::BinderRef;

#[derive(Default, Clone, Copy, PartialEq)]
struct Layout {
    width: Pixels,
    height: Pixels,
    above: bool,
    below: bool,
}

pub(in crate::workspace) struct Measurements {
    layout: Rc<Cell<Layout>>,
    neighbours: RefCell<Option<Neighbours>>,
    focus: [FocusHandle; 6],
}

struct Neighbours {
    target: BinderRef,
    before: Option<BinderRef>,
    after: Option<BinderRef>,
}

impl Measurements {
    pub(in crate::workspace) fn new(cx: &mut Context<Workspace>) -> Self {
        Self {
            layout: Default::default(),
            neighbours: Default::default(),
            focus: std::array::from_fn(|_| cx.focus_handle()),
        }
    }

    #[cfg(test)]
    pub(in crate::workspace) fn previous(&self) -> &FocusHandle {
        self.focus.get(4).expect("the fifth button is Previous document")
    }

    pub(in crate::workspace) fn invalidate(&self) {
        self.neighbours.take();
    }
}

#[derive(Clone)]
struct Control {
    label: &'static str,
    tooltip: String,
    icon: IconName,
    action: Action,
    enabled: bool,
    selector: &'static str,
}

pub(in crate::workspace::pane) struct Controls {
    focus: [FocusHandle; 6],
    items: [Control; 6],
    desk: bool,
    compact: bool,
    id: EntityId,
}

impl Workspace {
    pub(in crate::workspace::pane) fn controls(
        &self, pane: &Pane, width: Pixels, window: &Window, cx: &App,
    ) -> Option<Controls> {
        if self.in_focus_mode() || self.toolbars.hide_navigation {
            return None;
        }
        let open = pane.open.as_ref()?;
        let screen = open.screen(cx)?;
        let measured = pane.navigation.layout.get();
        let unit = window.rem_size();
        let column = crate::editor::prose_column_width(false, window, cx);
        // The page is centred. Leave room for the small button, its inset
        // and the scrollbar or resize handle at the edge of the desk.
        let margin = (measured.width - column) / 2.;
        let desk = open.sheet().is_none()
            && margin >= unit * 2.75
            && measured.height >= unit * 11.;
        let prose = open.scene_id().is_some() || open.reading_view().is_some();
        let compact = width < unit * if prose { 36. } else { 24. };
        let scroll = |label, icon, action, selector| {
            let enabled = screen.available(action);
            let name = match action {
                Scroll::Top => "workspace::ScrollToTop",
                Scroll::Up => "workspace::ScrollPageUp",
                Scroll::Down => "workspace::ScrollPageDown",
                Scroll::Bottom => "workspace::ScrollToBottom",
            };
            let shortcut = crate::keys::keys_for_name(name, cx);
            let title = shortcut.map_or_else(|| String::from(label), |key| format!("{label} ({key})"));
            let tooltip = if enabled { title } else if screen.height <= 0. {
                format!("{label}\nWaiting for layout")
            } else if matches!(action, Scroll::Top | Scroll::Up) {
                format!("{label}\nAlready at the top")
            } else {
                format!("{label}\nAlready at the bottom")
            };
            Control { label, tooltip, icon, action: Action::Scroll(action), enabled, selector }
        };
        let step = |forward, label, icon, selector| {
            let target = self.navigation_target(pane, forward, cx);
            let detail = target.as_ref().map_or_else(
                || if forward { "Last in this sequence".to_owned() } else { "First in this sequence".to_owned() },
                |target| {
                    let mut path = self.parents(target);
                    path.push(if let BinderRef::Scene(id) = target {
                        self.scene_label(id)
                    } else {
                        self.title_of(target).unwrap_or_default()
                    });
                    path.join(" › ")
                },
            );
            Control { label, tooltip: format!("{label}\n{detail}"), icon, action: Action::Step(forward),
                enabled: target.is_some(), selector }
        };
        let combined = open.reading_view().is_some();
        Some(Controls {
            focus: pane.navigation.focus.clone(),
            id: open.doc.entity_id(), desk, compact,
            items: [
                scroll("Go to top", IconName::ArrowUpToLine, Scroll::Top, "nav-top"),
                scroll("Page up", IconName::ChevronUp, Scroll::Up, "nav-up"),
                scroll("Page down", IconName::ChevronDown, Scroll::Down, "nav-down"),
                scroll("Go to bottom", IconName::ArrowDownToLine, Scroll::Bottom, "nav-bottom"),
                step(false, if combined { "Previous scene" } else { "Previous document" }, IconName::ChevronLeft, "nav-previous"),
                step(true, if combined { "Next scene" } else { "Next document" }, IconName::ChevronRight, "nav-next"),
            ],
        })
    }

    pub(in crate::workspace::pane) fn measure_navigation(
        &self, pane: &Pane, body: Div, cx: &Context<Self>,
    ) -> Div {
        let handle = pane.focus.clone();
        let measurements = pane.navigation.layout.clone();
        let workspace = cx.entity().downgrade();
        body.on_children_prepainted(move |bounds, window, cx| {
            let Some(bounds) = bounds.first() else { return };
            let Some(ws) = workspace.upgrade() else { return };
            let Some(pane) = ws.read(cx).panes().find(|pane| pane.focus == handle) else { return };
            let Some(screen) = pane.open.as_ref().and_then(|open| open.screen(cx)) else { return };
            let next = Layout {
                width: bounds.size.width, height: crate::navigation::offset(screen.height),
                above: screen.available(Scroll::Up), below: screen.available(Scroll::Down),
            };
            if measurements.replace(next) != next {
                window.defer(cx, move |_, cx| ws.update(cx, |_, cx| cx.notify()));
            }
        })
    }

    // The canonical order can span the whole project. Rebuild the pair
    // only when the binder changes or the pane opens another document.
    fn navigation_target(&self, pane: &Pane, forward: bool, cx: &App) -> Option<BinderRef> {
        let open = pane.open.as_ref()?;
        if open.reading_view().is_some() {
            return self.neighbour(pane, forward, cx);
        }
        let mut pair = pane.navigation.neighbours.borrow_mut();
        if pair.as_ref().is_none_or(|cached| cached.target != open.target) {
            *pair = Some(Neighbours {
                target: open.target.clone(),
                before: self.neighbour(pane, false, cx),
                after: self.neighbour(pane, true, cx),
            });
        }
        let pair = pair.as_ref()?;
        if forward { pair.after.clone() } else { pair.before.clone() }
    }
}

impl Controls {
    pub(in crate::workspace::pane) fn header(&self, cx: &mut Context<Workspace>) -> Option<Div> {
        if self.desk { return None; }
        if !self.compact { return Some(self.group(cx)); }
        let items = self.items.clone();
        let id = self.id;
        let ws = cx.entity().downgrade();
        let button = Button::new("document-navigation")
            .debug_selector(|| "document-navigation".into())
            .small().ghost().icon(IconName::Ellipsis)
            .tooltip("Document navigation").accessibility_label("Document navigation")
            .dropdown_menu(move |mut menu, _, _| {
                for (index, item) in items.iter().enumerate() {
                    if index == 4 { menu = menu.separator(); }
                    let ws = ws.clone();
                    let action = item.action;
                    menu = menu.item(PopupMenuItem::new(item.label).icon(item.icon)
                        .disabled(!item.enabled)
                        .on_click(move |_, window, cx| {
                            ws.update(cx, |ws, cx| ws.navigate(id, action, window, cx)).ok();
                        }));
                }
                menu
            });
        Some(div().flex_none().on_key_down(tab_between_controls).child(button))
    }

    pub(in crate::workspace::pane) fn overlay(&self, cx: &mut Context<Workspace>) -> Option<Div> {
        self.desk.then(|| self.group(cx).absolute().bottom_2().right_2())
    }

    fn group(&self, cx: &mut Context<Workspace>) -> Div {
        let mut group = h_flex().flex_none().items_center().text_color(cx.theme().muted_foreground)
            .on_key_down(tab_between_controls)
            .when(self.desk, |group| group.flex_col());
        for (index, (item, focus)) in self.items.iter().zip(&self.focus).enumerate() {
            if index == 4 {
                group = group.child(div().bg(cx.theme().border).flex_none()
                    .when(self.desk, |line| line.w_4().h_px().my_1())
                    .when(!self.desk, |line| line.h_4().w_px().mx_1()));
            }
            let id = self.id;
            let action = item.action;
            let selector = item.selector;
            group = group.child(Button::new(selector)
                .debug_selector(move || selector.into())
                .small().ghost().icon(item.icon)
                .track_focus(focus)
                .accessibility_label(item.label).tooltip(item.tooltip.clone())
                .disabled(!item.enabled).tab_stop(item.enabled)
                .on_click(cx.listener(move |ws, _, window, cx| {
                    cx.stop_propagation();
                    ws.navigate(id, action, window, cx);
                })));
        }
        group
    }
}

fn tab_between_controls(event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    let stroke = &event.keystroke;
    if stroke.key != "tab" || stroke.modifiers.control || stroke.modifiers.alt || stroke.modifiers.platform {
        return;
    }
    if stroke.modifiers.shift {
        window.focus_prev(cx);
    } else {
        window.focus_next(cx);
    }
    cx.stop_propagation();
}
