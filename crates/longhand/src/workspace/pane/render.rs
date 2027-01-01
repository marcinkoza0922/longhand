//! Each pane keeps navigation, planning views and its title together.
//! When only one fits, both documents are reachable by name.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::panels::MIN_EDITOR_WIDTH;
use super::super::{Back, ClosePane, Doc, Forward, Workspace};
use super::Pane;
use crate::binder::{BinderRef, ManuscriptView};
use crate::view_switcher::DocumentView as _;

/// How much of the width the left pane can have at most, and the right one.
const MAX_SPLIT: f32 = 0.85;

impl Workspace {
    pub(in crate::workspace) fn left_width(&self, width: Pixels) -> Pixels {
        let split = self.panels.pane_split().clamp(1. - MAX_SPLIT, MAX_SPLIT);
        let min = MIN_EDITOR_WIDTH.min(width / 2.);
        (width * split).clamp(min, width - min)
    }

    /// The divider is measured from the moving left edge. Apply the same
    /// minimum pane widths as the live layout at both widths.
    pub(in crate::workspace) fn header_offsets(
        &self, width: Pixels, start: Pixels, end: Pixels,
    ) -> (Pixels, Pixels, Pixels) {
        let middle = start + self.left_width(width + end - start) - self.left_width(width);
        (start, middle, end)
    }

    pub(in crate::workspace) fn render_panes(
        &self,
        width: Pixels,
        motion: Option<(bool, Pixels)>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (width, left_width) = self.dragged_widths(width, cx);
        let Some(beside) = self.beside.as_deref().filter(|_| self.shows_both()) else {
            let single = self.render_pane(&self.pane, "single", width, window, cx);
            let (start, _, end) = self.panels.pane_edges;
            let single = super::super::panels::viewport(single, start, end).into_any_element();
            return self.panels.pane_motion.single(single, motion);
        };
        let (left, right) = if self.lead_right {
            (beside, &self.pane)
        } else {
            (&self.pane, beside)
        };
        let this = cx.entity().downgrade();
        let min = MIN_EDITOR_WIDTH.min(width / 2.);
        let pane = |pane, side, width, right, cx: &mut Context<Self>| {
            let content = self.render_pane(pane, side, width, window, cx);
            let (start, end) = self.pane_edges(side);
            let pane = self.panels.pane_motion.content(content, right, width, motion, cx);
            super::super::panels::viewport(pane, start, end)
        };
        let offset = motion.map_or(self.panels.pane_edges.1, |(right, edge)| {
            if right { width - left_width - edge } else { edge - left_width }
        });
        h_resizable("panes")
            .with_state(self.panels.pane_columns())
            .child(
                resizable_panel()
                    .controlled_size(left_width)
                    .size_range(min..Pixels::MAX)
                    .child(pane(left, "left", left_width, false, cx)),
            )
            .child(
                resizable_panel()
                    .handle_offset(offset)
                    .size_range(min..Pixels::MAX)
                    .child(pane(right, "right", width - left_width, true, cx)),
            )
            .on_resize(move |_, _, cx| {
                this.update(cx, |this, cx| this.on_panes_dragged(cx)).ok(); // closing
            })
            .into_any_element()
    }

    fn render_pane(
        &self,
        pane: &Pane,
        side: &'static str,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let leads = std::ptr::eq(pane, &self.pane);
        let handle = pane.focus.clone();
        let doc = pane.open.as_ref().map(|open| &open.doc);
        if let Some(doc) = doc {
            let (start, end) = self.pane_edges(side);
            doc.reflow(crate::page::reflow::Reflow { width, start, remaining: end - start }, cx);
        }
        let toolbar = if let Some(Doc::Document(editor) | Doc::Note(crate::workspace::doc::NoteDoc::Text(editor))) = doc {
            Some(editor.clone())
        } else if let Some(Doc::Manuscript(crate::manuscript::ManuscriptDoc::Reading(view))) = doc {
            view.read(cx).toolbar_editor()
        } else {
            None
        };
        let writing = toolbar.is_some();
        if let Some(editor) = toolbar {
            let edges = self.pane_edges(side);
            editor.update(cx, |editor, _| {
                editor.initial_toolbar_width = width;
                editor.toolbar_motion.set_edges(edges);
            });
        }
        let content = self.render_doc(pane.open.as_ref(), cx);
        let content = self.reading_context(pane, content, window, cx);
        let (start, end) = self.pane_edges(side);
        let content = if writing {
            // Prose and its own toolbar already use the final width and
            // translate independently on the moving desk.
            div().relative().h_full().w_full()
                .when(start != px(0.) || end != px(0.), |d| d.left(-start).w(width))
                .child(content).into_any_element()
        } else {
            content
        };
        let controls = self.controls(pane, width, window, cx);
        let mut body = div().flex_1().min_h_0().w_full().relative().bg(crate::theme::page_colors(cx).desk)
            .debug_selector(move || format!("pane-body-{side}")).child(content);
        if let Some(controls) = &controls {
            body = self.measure_navigation(pane, body, cx).children(controls.overlay(cx));
        }
        let bar = !self.in_focus_mode();
        v_flex()
            .id(SharedString::from(format!("pane-{side}")))
            .size_full()
            .debug_selector(move || format!("pane-{side}"))
            .track_focus(&pane.focus)
            // Before whatever is clicked acts: it acts in the pane that leads.
            .when(!leads, |this| {
                this.capture_any_mouse_down(cx.listener(move |this, _, window, cx| {
                    this.keyboard_in(&handle, window, cx);
                }))
            })
            .when_some(
                self.beside.as_deref().filter(|_| bar && !self.shows_both()),
                |this, beside| this.child(self.pane_tabs(beside, window, cx)),
            )
            .when(bar, |this| {
                let navigation = controls.and_then(|controls| controls.header(cx));
                this.child(self.render_pane_header(pane, side, width, leads, navigation, cx))
            })
            .child(body)
            .into_any_element()
    }

    fn pane_title(&self, pane: &Pane) -> String {
        match pane.target() {
            Some(BinderRef::Document(id)) => self.document_label(id),
            Some(BinderRef::Manuscript(view)) => view.label().to_owned(),
            Some(target) => self.title_of(target).unwrap_or_default(),
            None => "Manuscript".into(),
        }
    }

    fn pane_tabs(&self, beside: &Pane, window: &Window, cx: &mut Context<Self>) -> Div {
        let sides = if self.lead_right {
            [beside, &self.pane]
        } else {
            [&self.pane, beside]
        };
        let active = cx.theme().list_active;
        let hover = cx.theme().list_hover;
        h_flex()
            .flex_none()
            .w_full()
            .px_1()
            .gap_1()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .children(sides.into_iter().enumerate().map(|(ix, pane)| {
                let selected = std::ptr::eq(pane, &self.pane);
                let title = self.pane_title(pane);
                div()
                    .id(("pane-tab", ix))
                    .debug_selector(move || format!("pane-tab-{ix}"))
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .truncate()
                    .cursor_pointer()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .tooltip(crate::keys::tip(title.clone()))
                    .child(title)
                    .when(selected, |this| this.bg(active))
                    .when(!selected, |this| this.hover(|s| s.bg(hover)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if !selected {
                            this.switch_pane(window, cx);
                        }
                        this.focus_open(window, cx);
                    }))
            }))
            .when(self.can_fit_panes(window), |this| {
                this.child(
                    div()
                        .flex_none()
                        .debug_selector(|| "show-both".into())
                        .child(
                            Button::new("show-both")
                                .outline()
                                .xsmall()
                                .label("Show side by side")
                                .tooltip("Temporarily collapse sidebars to fit both panes")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.show_side_by_side(window, cx)
                                })),
                        ),
                )
            })
    }

    fn pane_edges(&self, side: &str) -> (Pixels, Pixels) {
        let (start, middle, end) = self.panels.pane_edges;
        match side {
            "left" => (start, middle),
            "right" => (middle, end),
            _ => (start, end),
        }
    }

    fn render_pane_header(
        &self,
        pane: &Pane,
        side: &'static str,
        width: Pixels,
        leads: bool,
        navigation: Option<Div>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (start, end) = self.pane_edges(side);
        let frame = crate::page::reflow::Reflow { width, start, remaining: end - start };
        let available = frame.control_width(width);
        let prose = self.prose_header(pane, available, cx);
        let prose_header = prose.is_some();
        let theme = cx.theme();
        let (color, line, danger, bg) = (
            if leads {
                theme.foreground
            } else {
                theme.muted_foreground
            },
            if leads && self.beside.is_some() {
                theme.primary
            } else {
                theme.border
            },
            theme.danger,
            theme.sidebar,
        );
        let view = pane.open.as_ref().and_then(|open| {
            let Doc::Manuscript(doc) = &open.doc else {
                return None;
            };
            Some(doc.view())
        });
        let title = self.header_title(pane, prose_header, cx);
        let compact = available < if prose.is_some() { px(850.) } else { px(560.) };
        let icons_only = prose.is_some() && available < px(575.);
        let divider_color = theme.border;
        let header = h_flex()
            .debug_selector(move || format!("pane-header-{side}"))
            .flex_none()
            .w_full()
            .h(px(36.))
            .px_1p5()
            .gap_1p5()
            .bg(bg)
            .border_b_1()
            .border_color(line)
            .text_sm()
            .text_color(color)
            .when(leads, |this| {
                this.child(self.travel_button(true, cx))
                    .child(self.travel_button(false, cx))
            })
            .child(title)
            .children(prose)
            .when(prose_header, |row| row.child(div().flex_1()))
            .children(navigation)
            .when_some(pane.open.as_ref().and_then(|open| open.note_path()), |row, path| {
                row.child(self.page_menu(path))
            })
            .when(!pane.is_saved(), |this| {
                this.child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(danger)
                        .id("pane-save-state")
                        .tooltip(crate::keys::tip("Not saved"))
                        .child(if icons_only { "●" } else { "● Not saved" }),
                )
            })
            .when(prose_header && view.is_some(), |row| row.child(self.reading_button(cx)))
            .when(view.is_some() || prose_header, |this| {
                let commands = self.planning_buttons(pane, view.unwrap_or(ManuscriptView::Reading), compact, icons_only, cx);
                this.child(frame.commands(compact, icons_only, commands))
            });
        if self.beside.is_none() {
            return header.when(pane.open.is_some(), |this| {
                this.when(view.is_some(), |this| {
                    this.child(div().flex_none().w(px(1.)).h(px(16.)).bg(divider_color))
                })
                .child(self.split_button(cx))
                .when(prose_header && view.is_none(), |row| row.child(self.reading_button(cx)))
            });
        }
        header.when(prose_header && view.is_none(), |row| row.child(self.reading_button(cx))).child(
            div()
                .debug_selector(move || format!("close-pane-{side}"))
                .flex_none()
                .child(
                    Button::new("close-pane")
                        .ghost()
                        .xsmall()
                        .icon(IconName::X)
                        .tooltip(crate::keys::tooltip("Close pane", &ClosePane, cx))
                        .on_click(cx.listener(|this, _, window, cx| this.close_pane(window, cx))),
                ),
        )
    }

    fn travel_button(&self, back: bool, cx: &mut Context<Self>) -> Button {
        let (id, icon, label, action): (_, _, _, &dyn Action) = if back {
            ("pane-back", IconName::ArrowLeft, "Back", &Back)
        } else {
            ("pane-forward", IconName::ArrowRight, "Forward", &Forward)
        };
        Button::new(id)
            .ghost()
            .xsmall()
            .icon(icon)
            .accessibility_label(label)
            .tooltip(crate::keys::tooltip(label, action, cx))
            .disabled(!self.can_travel(back, cx))
            .on_click(cx.listener(move |this, _, window, cx| this.on_side_button(back, window, cx)))
    }

    fn planning_buttons(
        &self,
        pane: &Pane,
        current: ManuscriptView,
        compact: bool,
        icons_only: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if compact {
            let focus = pane.focus.clone();
            return Button::new("pane-views")
                .debug_selector(|| "pane-views".into())
                .outline()
                .small()
                .icon(current.icon())
                .tooltip(current.label())
                .when(icons_only, |button| button.w(px(40.)))
                .when(!icons_only, |button| button.label(current.label()))
                .dropdown_caret(true)
                .dropdown_menu(move |menu, _, _| {
                    ManuscriptView::ALL.into_iter().fold(
                        menu.action_context(focus.clone()),
                        |menu, view| {
                            menu.item(
                                PopupMenuItem::new(view.label())
                                    .icon(view.icon())
                                    .checked(current == view)
                                    .when(current != view, |item| item.action(view.open())),
                            )
                        },
                    )
                })
                .into_any_element();
        }
        let theme = cx.theme();
        let (border, active_bg, fg, muted) =
            (theme.border, theme.list_active, theme.foreground, theme.muted_foreground);
        h_flex()
            .debug_selector(|| "pane-views-strip".into())
            .flex_none()
            .items_center()
            .p(px(2.))
            .gap(px(2.))
            .rounded_md()
            .border_1()
            .border_color(border)
            .children(ManuscriptView::ALL.into_iter().map(|view| {
                let tip = crate::keys::tooltip(view.label(), view.open().as_ref(), cx);
                let active = current == view;
                let button = Button::new(view.key())
                    .xsmall()
                    .ghost()
                    .icon(view.icon())
                    .label(view.label())
                    .tooltip(tip)
                    .selected(active)
                    .toggled(active)
                    .when(active, |b| b.bg(active_bg).text_color(fg).font_semibold())
                    .when(!active, |b| b.text_color(muted))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if active {
                            this.focus_open(window, cx);
                        } else {
                            this.switch_manuscript(view, window, cx);
                        }
                    }));
                div()
                    .debug_selector(move || format!("pane-view-{}", view.key()))
                    .child(button)
            }))
            .into_any_element()
    }

    fn split_button(&self, cx: &mut Context<Self>) -> Div {
        let workspace = cx.entity().downgrade();
        let current = self.pane.target().cloned();
        let choices = [
            (
                "Corkboard",
                IconName::LayoutGrid,
                BinderRef::Manuscript(ManuscriptView::Corkboard),
            ),
            (
                "Outline",
                IconName::ListTree,
                BinderRef::Manuscript(ManuscriptView::Outline),
            ),
        ];
        let button = Button::new("pane-split")
            .xsmall()
            .ghost()
            .icon(IconName::Columns2)
            .tooltip("Split pane")
            .dropdown_caret(true)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                menu = menu.label("Open in right pane");
                for (label, icon, target) in &choices {
                    if current.as_ref() == Some(target) {
                        continue;
                    }
                    let ws = workspace.clone();
                    let target = target.clone();
                    menu = menu.item(PopupMenuItem::new(*label).icon(*icon).on_click(move |_, window, cx| {
                        ws.update(cx, |ws, cx| ws.open_to_side(target.clone(), window, cx))
                            .ok(); // closing
                    }));
                }
                let ws = workspace.clone();
                menu.separator()
                    .item(
                        PopupMenuItem::new("Choose document…").on_click(move |_, window, cx| {
                            ws.update(cx, |ws, cx| ws.choose_companion(window, cx)).ok(); // closing
                        }),
                    )
            });
        div()
            .flex_none()
            .debug_selector(|| "pane-split".into())
            .child(button)
    }
}
