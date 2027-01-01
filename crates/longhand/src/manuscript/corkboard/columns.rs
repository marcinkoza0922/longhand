//! Grouped lanes (Status, POV, Thread) and horizontal swimlane Columns mode
//! for the corkboard: vertical columns per folder or per group, with
//! drag-and-drop across columns.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Corkboard;
use super::dragging::{DraggedCard, LaneTarget, Mark};
use super::options::{GroupBy, status_color};
use crate::inspector::STATUSES;
use crate::manuscript::cards::words;
use crate::manuscript::model::Line;
use crate::story::colors::thread_color;

/// One logical group of documents (used by both grouped rows and vertical columns).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Lane {
    pub(super) key: String,
    pub(super) title: String,
    pub(super) words: usize,
    pub(super) accent: Option<Hsla>,
    /// When grouped by Status / POV / Thread, dropping a card here updates it.
    pub(super) target: Option<LaneTarget>,
    /// Indices into `manuscript.scenes`.
    pub(super) scenes: Vec<usize>,
    pub(super) folders: Vec<usize>,
}

impl Corkboard {
    /// Build lanes for grouped mode (`Status`, `POV`, `Thread`) or folder columns (`Structure`).
    pub(super) fn build_lanes(&self, cx: &App) -> Vec<Lane> {
        let book = &self.manuscript;
        let editing = self.editing.as_ref().map(|edit| &edit.target);
        let lines = if self.unplaced {
            book.unplaced_lines(editing)
        } else {
            book.filtered_cards(editing)
        };
        let mut matching = Vec::new();
        let mut folders = Vec::new();
        for line in &lines {
            match line {
                Line::Document(ix) => matching.push(*ix),
                Line::Section(ix) => folders.push(*ix),
                Line::Gap(_) | Line::Unplaced(_) => {}
            }
        }
        let mut lanes = match self.group_by {
            GroupBy::Structure => return self.structure_lanes(lines),
            GroupBy::Status => STATUSES
                .into_iter()
                .map(|status| {
                    let scenes: Vec<usize> = matching
                        .iter()
                        .copied()
                        .filter(|&ix| self.manuscript.scenes.get(ix).is_some_and(|s| s.meta.status == status))
                        .collect();
                    let w = scenes.iter().filter_map(|&ix| self.manuscript.scenes.get(ix)).map(|s| s.words).sum();
                    Lane {
                        key: format!("status-{}", status.label().to_lowercase()),
                        title: status.label().to_owned(),
                        words: w,
                        accent: Some(status_color(status, cx)),
                        target: Some(LaneTarget::Status(status)),
                        scenes,
                        folders: Vec::new(),
                    }
                })
                .collect(),
            GroupBy::Pov => {
                let mut lanes = Vec::new();
                for (pov_ix, (id, name)) in self.manuscript.pov_choices.iter().enumerate() {
                    let scenes: Vec<usize> = matching
                        .iter()
                        .copied()
                        .filter(|&ix| self.manuscript.scenes.get(ix).is_some_and(|s| s.meta.pov.as_ref() == Some(id)))
                        .collect();
                    if scenes.is_empty() && self.manuscript.planning.filters.active() {
                        continue;
                    }
                    let w = scenes.iter().filter_map(|&ix| self.manuscript.scenes.get(ix)).map(|s| s.words).sum();
                    lanes.push(Lane {
                        key: format!("pov-{id}"),
                        title: name.clone(),
                        words: w,
                        accent: Some(crate::theme::semantic_color_at(pov_ix, cx)),
                        target: Some(LaneTarget::Pov(Some(id.clone()))),
                        scenes,
                        folders: Vec::new(),
                    });
                }
                let unassigned: Vec<usize> = matching
                    .iter()
                    .copied()
                    .filter(|&ix| self.manuscript.scenes.get(ix).is_some_and(|s| s.meta.pov.is_none()))
                    .collect();
                if !unassigned.is_empty() || lanes.is_empty() {
                    let w = unassigned.iter().filter_map(|&ix| self.manuscript.scenes.get(ix)).map(|s| s.words).sum();
                    lanes.push(Lane {
                        key: "pov-none".into(),
                        title: "No POV".into(),
                        words: w,
                        accent: None,
                        target: Some(LaneTarget::Pov(None)),
                        scenes: unassigned,
                        folders: Vec::new(),
                    });
                }
                lanes
            }
            GroupBy::Thread => {
                let mut lanes = Vec::new();
                for thread in &self.manuscript.all_threads {
                    let scenes: Vec<usize> = matching
                        .iter()
                        .copied()
                        .filter(|&ix| {
                            self.manuscript
                                .scenes
                                .get(ix)
                                .is_some_and(|s| s.threads.iter().any(|t| t.id == thread.id))
                        })
                        .collect();
                    if scenes.is_empty() && self.manuscript.planning.filters.active() {
                        continue;
                    }
                    let w = scenes.iter().filter_map(|&ix| self.manuscript.scenes.get(ix)).map(|s| s.words).sum();
                    lanes.push(Lane {
                        key: format!("thread-{}", thread.id),
                        title: thread.title.clone(),
                        words: w,
                        accent: Some(thread_color(thread.color.as_deref(), thread.index, cx)),
                        target: Some(LaneTarget::Thread(Some(thread.id.clone()))),
                        scenes,
                        folders: Vec::new(),
                    });
                }
                let none: Vec<usize> = matching
                    .iter()
                    .copied()
                    .filter(|&ix| self.manuscript.scenes.get(ix).is_some_and(|s| s.threads.is_empty()))
                    .collect();
                if !none.is_empty() || lanes.is_empty() {
                    let w = none.iter().filter_map(|&ix| self.manuscript.scenes.get(ix)).map(|s| s.words).sum();
                    lanes.push(Lane {
                        key: "thread-none".into(),
                        title: "No thread".into(),
                        words: w,
                        accent: None,
                        target: Some(LaneTarget::Thread(None)),
                        scenes: none,
                        folders: Vec::new(),
                    });
                }
                lanes
            }
        };
        if !folders.is_empty() {
            lanes.push(Lane {
                key: "folders".into(),
                title: "Folders".into(),
                words: folders.iter().filter_map(|ix| book.sections.get(*ix))
                    .filter(|folder| folder.parent == book.scope_id)
                    .map(|folder| folder.draft_words).sum(),
                accent: None,
                target: None,
                scenes: Vec::new(),
                folders,
            });
        }
        lanes
    }

    /// Each folder heads its own column. Documents without a visible parent
    /// stand side by side in traversal order, including inside a scoped folder.
    fn structure_lanes(&self, lines: Vec<Line>) -> Vec<Lane> {
        let book = &self.manuscript;
        let mut lanes: Vec<Lane> = Vec::new();
        let mut parents = std::collections::BTreeMap::new();
        for line in lines {
            let (key, folders, scenes) = match line {
                Line::Section(ix) => {
                    let Some(folder) = book.sections.get(ix) else { continue };
                    parents.insert(&folder.id, lanes.len());
                    (format!("sec-{}", folder.id), vec![ix], Vec::new())
                }
                Line::Document(ix) => {
                    let Some(scene) = book.scenes.get(ix) else { continue };
                    if let Some(parent) = &scene.parent
                        && let Some(&index) = parents.get(parent)
                        && let Some(lane) = lanes.get_mut(index)
                    {
                        lane.scenes.push(ix);
                        continue;
                    }
                    (format!("doc-{}", scene.id()), Vec::new(), vec![ix])
                }
                Line::Gap(_) | Line::Unplaced(_) => continue,
            };
            lanes.push(Lane {
                key, folders, scenes,
                title: String::new(),
                words: 0,
                accent: None,
                target: None,
            });
        }
        lanes
    }

    /// Render the corkboard as horizontal scrollable swimlane columns (grouped or structural).
    pub(super) fn render_columns_board(&self, focused: bool, cx: &mut Context<Self>) -> AnyElement {
        let lanes = self.build_lanes(cx);
        let (radius, primary, border, drop_target, bg, muted) = {
            let t = cx.theme();
            (t.radius, t.primary, t.border, t.drop_target, t.background, t.muted_foreground)
        };
        let desk = crate::theme::page_colors(cx).desk;
        let col_w = match self.size {
            super::options::CardSize::Compact => 216.,
            super::options::CardSize::Medium => 252.,
            super::options::CardSize::Large => 296.,
        };

        let columns = h_flex()
            .id("corkboard-columns")
            .debug_selector(|| "corkboard-columns".into())
            .size_full()
            .p_4()
            .gap_3()
            .items_start()
            .overflow_x_scrollbar()
            .children(lanes.into_iter().map(|lane| {
                let framed = self.group_by != GroupBy::Structure || lane.folders.iter()
                    .any(|ix| self.manuscript.sections.get(*ix).is_some_and(|folder| folder.child_count > 0));
                let marked = lane.target.as_ref().is_some_and(|t| self.dragging.drop.as_ref().is_some_and(|d| d.mark == Mark::Lane(t.clone())));
                let count = lane.scenes.len() + lane.folders.len();
                let count_label = if count == 1 { "1 item".to_owned() } else { format!("{count} items") };
                let mut cards: Vec<_> = lane.folders.iter().filter_map(|ix| self.manuscript.sections.get(*ix))
                    .map(|folder| h_flex().w_full().flex_none().child(self.render_section_card(folder, focused, cx))).collect();
                cards.extend(lane.scenes.iter().filter_map(|ix| self.manuscript.scenes.get(*ix))
                    .map(|scene| h_flex().w_full().flex_none().child(self.render_card(scene, focused, cx))));
                let lane_for_drop = lane.target.clone();
                let lane_key = lane.key.clone();
                let accent = lane.accent;

                v_flex()
                    .id(SharedString::from(format!("board-col-{lane_key}")))
                    .debug_selector(move || format!("board-col-{lane_key}"))
                    .flex_none()
                    .w(px(col_w))
                    .max_h_full()
                    .when(framed, |col| col.rounded(radius).border_1()
                        .border_color(if marked { primary } else { border })
                        .bg(if marked { drop_target } else { desk.blend(bg.opacity(0.35)) }))
                    .when_some(lane_for_drop, |col, target| {
                        col.on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                            if event.bounds.contains(&event.event.position) {
                                let drag = event.drag(cx).kind.clone();
                                this.drag_over_lane(&drag, target.clone(), cx);
                            }
                        }))
                    })
                    .when(self.group_by != GroupBy::Structure, |col| col.child(
                        v_flex()
                            .flex_none()
                            .w_full()
                            .px_3()
                            .py_2()
                            .gap_1()
                            .border_b_1()
                            .border_color(border)
                            .child(h_flex().w_full().gap_2()
                                .when_some(accent, |hdr, color| {
                                    hdr.child(div().flex_none().size(px(8.)).rounded_full().bg(color))
                                })
                                .child(div().flex_1().min_w_0().text_sm().font_semibold().child(lane.title)))
                            .child(div().text_xs().text_color(muted)
                                .child(format!("{count_label} · {}", words(lane.words)))),
                    ))
                    .child(
                        v_flex()
                            .id(SharedString::from(format!("board-col-list-{}", lane.key)))
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .when(framed, |list| list.p_2())
                            .gap_2()
                            .overflow_y_scrollbar()
                            .when(cards.is_empty() && lane.target.is_some(), |col| {
                                col.child(
                                    div()
                                        .w_full()
                                        .py_4()
                                        .text_center()
                                        .text_xs()
                                        .text_color(muted)
                                        .child("Drop cards here"),
                                )
                            })
                            .children(cards),
                    )
            }));

        div().size_full().child(columns).into_any_element()
    }
}
