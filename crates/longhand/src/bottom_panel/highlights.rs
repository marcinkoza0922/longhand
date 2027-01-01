//! Highlights grouped by color, with a scene filter and passage navigation.

use super::{BottomPanel, BottomPanelEvent, Colors, group_header, list_row};
use crate::editor::highlight;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::{Slug, annotation::HighlightColor};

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
    document_only: bool,
    pub selected: usize,
    scroll: ScrollHandle,
}

impl List {
    fn visible(&self) -> impl Iterator<Item = &Highlight> {
        self.rows
            .iter()
            .filter(|row| !self.document_only || self.current.as_ref() == Some(&row.scene))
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
    pub(crate) fn set_highlight_document(&mut self, current: Option<Slug>, cx: &mut Context<Self>) {
        let list = &mut self.highlights;
        if list.current != current {
            list.current = current;
            list.document_only &= list.current.is_some();
            if list.document_only {
                list.select(0, cx);
            }
            cx.notify();
        }
    }

    pub(crate) fn set_highlights(&mut self, mut rows: Vec<Highlight>, cx: &mut Context<Self>) {
        rows.sort_by_cached_key(|row| (self.color_label(row.color, cx), row.color.name()));
        let list = &mut self.highlights;
        let selected = list
            .visible()
            .nth(list.selected)
            .map(|r| (r.scene.clone(), r.id.clone()));
        list.rows = rows;
        list.selected = selected
            .and_then(|(scene, id)| list.visible().position(|r| r.scene == scene && r.id == id))
            .unwrap_or_default();
        cx.notify();
    }

    fn color_label(&self, color: HighlightColor, cx: &App) -> String {
        highlight::label(color, self.palette.read(cx))
    }

    pub(super) fn render_highlights(&self, focused: bool, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let list = &self.highlights;
        let scope = |document_only, label, cx: &mut Context<Self>| {
            crate::choice_button::tab(label, label, list.document_only == document_only, cx)
                .disabled(document_only && list.current.is_none())
                .on_click(cx.listener(move |panel, _, window, cx| {
                    panel.focus(window, cx);
                    panel.highlights.document_only = document_only;
                    panel.highlights.select(0, cx);
                }))
        };
        let mut previous = None;
        let mut labels = std::collections::HashMap::new();
        for row in list.visible() {
            let label = self.color_label(row.color, cx);
            let first = labels.entry(label).or_insert(Some(row.color));
            if *first != Some(row.color) {
                *first = None;
            }
        }
        let scopes =
            h_flex()
                .gap_1()
                .px_1()
                .child(scope(false, "Project", cx))
                .child(scope(true, "Current scene", cx));
        let rows = list.visible().enumerate().map(|(index, row)| {
            let header = previous != Some(row.color);
            previous = Some(row.color);
            let panel = cx.weak_entity();
            let scene = row.scene.clone();
            let id = row.id.clone();
            let color = row.color;
            let quote = row.quote.clone();
            let mut label = self.color_label(color, cx);
            if labels.get(&label) == Some(&None) {
                let source = match color {
                    HighlightColor::Palette(_) | HighlightColor::Gold => "Longhand".to_owned(),
                    HighlightColor::Rgb(_) | HighlightColor::Green | HighlightColor::Blue
                    | HighlightColor::Pink | HighlightColor::Red => color.name(),
                };
                label = format!("{label} · {source}");
            }
            let detail = if row.placed {
                row.title.clone()
            } else {
                format!("{} · Unplaced", row.title)
            };
            v_flex().when(header, |d| d.child(group_header(label, c))).child(
                list_row(
                    SharedString::from(format!("{}-{}", row.scene, row.id)),
                    index == list.selected,
                    focused,
                    c,
                )
                .debug_selector(move || format!("highlight-row-{index}"))
                .child(
                    h_flex()
                        .gap_2()
                        .text_sm()
                        .child(div().size_3().rounded_sm().bg(highlight::ink(row.color, cx)))
                        .child(div().flex_1().min_w_0().truncate().child(row.quote.clone()))
                        .child(div().max_w(relative(0.33)).truncate().text_color(c.muted).child(detail)),
                )
                .on_click(cx.listener(move |panel, _, window, cx| {
                    panel.focus(window, cx);
                    panel.highlights.select(index, cx);
                    panel.highlights.activate(cx);
                }))
                .context_menu(move |menu, _, _| {
                    let panel = panel.clone();
                    let scene = scene.clone();
                    let id = id.clone();
                    let quote = quote.clone();
                    let owner = panel.clone();
                    let remove_document = scene.clone();
                    let remove_id = id.clone();
                    menu.item(
                        PopupMenuItem::new("Change highlight color…").on_click(move |_, window, cx| {
                            if let Some(panel) = owner.upgrade() {
                                let scene = scene.clone();
                                let id = id.clone();
                                panel.update(cx, |panel, cx| {
                                    let picker = cx.new(|cx| {
                                        highlight::picker(
                                            color,
                                            quote.clone(),
                                            (None, None),
                                            &panel.palette,
                                            window,
                                            cx,
                                        )
                                    });
                                    cx.subscribe_in(
                                        &picker,
                                        window,
                                        move |_, picker, choice: &crate::color_picker::Choice, w, cx| {
                                            w.close_dialog(cx);
                                            let next = highlight::chosen(*choice, color, picker.read(cx).unchanged());
                                            cx.emit(BottomPanelEvent::EditHighlight(
                                                scene.clone(),
                                                id.clone(),
                                                Some(next),
                                            ));
                                        },
                                    )
                                    .detach();
                                    highlight::dialog(picker, window, cx);
                                });
                            }
                        }),
                    )
                    .item(
                        PopupMenuItem::new("Remove highlight")
                            .danger()
                            .on_click(move |_, _, cx| {
                                if let Some(panel) = panel.upgrade() {
                                    panel.update(cx, |_, cx| {
                                        cx.emit(BottomPanelEvent::EditHighlight(
                                            remove_document.clone(),
                                            remove_id.clone(),
                                            None,
                                        ));
                                    });
                                }
                            }),
                    )
                }),
            )
        });
        v_flex()
            .size_full()
            .child(scopes)
            .child(
                div()
                    .id("highlights-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&list.scroll)
                    .when(list.len() == 0, |d| {
                        d.child(super::empty("Select text and choose Highlight to mark a passage.", c))
                    })
                    .children(rows),
            )
            .into_any_element()
    }
}
