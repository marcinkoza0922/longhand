//! Highlights grouped by color, with a scene filter and passage navigation.

use gpui_kit::*;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use longhand_core::{Slug, annotation::HighlightColor};
use super::{BottomPanel, BottomPanelEvent, Colors, list_row, group_header};
use crate::editor::highlight;

pub(crate) struct Highlight {
    pub color: HighlightColor,
    pub scene: Slug,
    pub title: String,
    pub id: String,
    pub quote: String,
    pub placed: bool,
}

#[derive(Default)]
pub(super) struct List {
    rows: Vec<Highlight>,
    current: Option<Slug>,
    scene_only: bool,
    pub selected: usize,
    scroll: ScrollHandle,
}

impl List {
    fn visible(&self) -> impl Iterator<Item = &Highlight> {
        self.rows.iter().filter(|row| !self.scene_only || self.current.as_ref() == Some(&row.scene))
    }

    pub fn len(&self) -> usize {
        self.visible().count()
    }

    pub fn select(&mut self, index: usize, cx: &mut Context<BottomPanel>) {
        self.selected = index;
        self.scroll.scroll_to_item(index);
        cx.notify();
    }

    pub fn activate(&self, cx: &mut Context<BottomPanel>) {
        if let Some(row) = self.visible().nth(self.selected) {
            cx.emit(BottomPanelEvent::JumpHighlight(row.scene.clone(), row.id.clone()));
        }
    }
}

impl BottomPanel {
    pub(crate) fn set_highlight_scene(&mut self, current: Option<Slug>, cx: &mut Context<Self>) {
        let list = &mut self.highlights;
        if list.current != current {
            list.current = current;
            list.scene_only &= list.current.is_some();
            if list.scene_only {
                list.select(0, cx);
            }
            cx.notify();
        }
    }

    pub(crate) fn set_highlights(&mut self, mut rows: Vec<Highlight>, cx: &mut Context<Self>) {
        rows.sort_by_cached_key(|row| (self.color_label(row.color, cx), row.color.name()));
        let list = &mut self.highlights;
        let selected = list.visible().nth(list.selected).map(|r| (r.scene.clone(), r.id.clone()));
        list.rows = rows;
        list.selected = selected.and_then(|(scene,id)| list.visible().position(|r| r.scene == scene && r.id == id)).unwrap_or_default();
        cx.notify();
    }

    fn color_label(&self, color: HighlightColor, cx: &App) -> String {
        self.palette.read(cx).label(&color.name()).to_owned()
    }

    pub(super) fn render_highlights(&self, focused: bool, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let list = &self.highlights;
        let scope = |scene_only, label, cx: &mut Context<Self>| {
            crate::choice_button::tab(label, label, list.scene_only == scene_only, cx)
                .disabled(scene_only && list.current.is_none())
                .on_click(cx.listener(move |panel, _, window, cx| {
                    panel.focus(window, cx);
                    panel.highlights.scene_only = scene_only;
                    panel.highlights.select(0, cx);
                }))
        };
        let mut previous = None;
        let scopes = h_flex().gap_1().px_1().child(scope(false, "Project", cx)).child(scope(true, "Current scene", cx));
        let rows = list.visible().enumerate().map(|(index, row)| {
            let header = previous != Some(row.color);
            previous = Some(row.color);
            let panel = cx.weak_entity();
            let scene = row.scene.clone();
            let id = row.id.clone();
            let color = row.color;
            let detail = if row.placed { row.title.clone() } else { format!("{} · Unplaced", row.title) };
            v_flex()
                .when(header, |d| d.child(group_header(self.color_label(row.color, cx), c)))
                .child(list_row(SharedString::from(format!("{}-{}", row.scene, row.id)), index == list.selected, focused, c)
                    .debug_selector(move || format!("highlight-row-{index}"))
                    .child(h_flex().gap_2().text_sm()
                        .child(div().size_3().rounded_sm().bg(highlight::ink(row.color, cx.theme())))
                        .child(div().flex_1().min_w_0().truncate().child(row.quote.clone()))
                        .child(div().max_w(relative(0.33)).truncate().text_color(c.muted).child(detail)))
                    .on_click(cx.listener(move |panel, _, window, cx| {
                        panel.focus(window, cx);
                        panel.highlights.select(index, cx);
                        panel.highlights.activate(cx);
                    }))
                    .context_menu(move |menu, _, _| {
                        let panel = panel.clone();
                        let scene = scene.clone();
                        let id = id.clone();
                        let edit = move |choice, cx: &mut App| {
                            if let Some(panel) = panel.upgrade() {
                                panel.update(cx, |_, cx| {
                                    cx.emit(BottomPanelEvent::EditHighlight(scene.clone(), id.clone(), choice));
                                });
                            }
                        };
                        let recolor = edit.clone();
                        menu.item(PopupMenuItem::new("Change highlight color…").on_click(move |_, window, cx| {
                            let recolor = recolor.clone();
                            highlight::choose(Some(color), window, cx, move |color, cx| recolor(Some(color), cx));
                        }))
                        .item(PopupMenuItem::new("Remove highlight").danger().on_click(move |_, _, cx| {
                            edit(None, cx);
                        }))
                    }))
        });
        v_flex().size_full()
            .child(scopes)
            .child(div().id("highlights-list").flex_1().min_h_0().overflow_y_scroll().track_scroll(&list.scroll)
                .when(list.len() == 0, |d| d.child(super::empty("Select text and choose Highlight to mark a passage.", c)))
                .children(rows))
            .into_any_element()
    }
}
