//! Grouped lanes (Status, POV, Thread) and horizontal swimlane Columns mode
//! for the corkboard: vertical columns per chapter or per group, with
//! drag-and-drop across columns.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::Corkboard;
use super::dragging::{DraggedCard, LaneTarget, Mark};
use super::options::{GroupBy, status_color};
use crate::inspector::STATUSES;
use crate::manuscript::cards::words;
use crate::manuscript::model::Line;
use crate::story::colors::thread_color;

/// One logical group of scenes (used by both grouped rows and vertical columns).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Lane {
    pub(super) key: String,
    pub(super) title: String,
    pub(super) words: usize,
    pub(super) accent: Option<Hsla>,
    /// Folder receiving new items in a structural column.
    pub(super) section: Option<Slug>,
    /// When grouped by Status / POV / Thread, dropping a card here updates it.
    pub(super) target: Option<LaneTarget>,
    /// Indices into `manuscript.scenes`.
    pub(super) scenes: Vec<usize>,
    pub(super) folders: Vec<usize>,
}

impl Corkboard {
    /// Build lanes for grouped mode (`Status`, `POV`, `Thread`) or chapter columns (`Structure`).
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
        for line in lines {
            match line {
                Line::Scene(ix) => matching.push(ix),
                Line::Section(ix) => folders.push(ix),
                Line::Gap(_) | Line::Unplaced(_) => {}
            }
        }
        let mut lanes = match self.group_by {
            GroupBy::Structure => self.structure_lanes(&matching),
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
                        section: None,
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
                        section: None,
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
                        section: None,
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
                        section: None,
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
                        section: None,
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
                section: None,
                target: None,
                scenes: Vec::new(),
                folders,
            });
        }
        lanes
    }

    fn structure_lanes(&self, matching: &[usize]) -> Vec<Lane> {
        let mut lanes = Vec::new();
        for sec in &self.manuscript.sections {
            if self.unplaced { break; }
            let scenes: Vec<usize> = matching
                .iter()
                .copied()
                .filter(|&ix| self.manuscript.scenes.get(ix).is_some_and(|s| s.parent.as_ref() == Some(&sec.id)))
                .collect();
            if scenes.is_empty() && (self.manuscript.planning.filters.active() || !sec.holds_scenes) {
                continue;
            }
            lanes.push(Lane {
                key: format!("sec-{}", sec.id),
                title: sec.title.clone(),
                words: sec.words,
                accent: None,
                section: Some(sec.id.clone()),
                target: None,
                scenes,
                folders: Vec::new(),
            });
        }
        // Documents at the root of this view have no parent card. Keep
        // them in a lane distinct from scenes outside the reading order.
        let root: Vec<_> = matching.iter().copied().filter(|ix| {
            self.manuscript.scenes.get(*ix).is_some_and(|s| s.document.is_some() && s.parent == self.manuscript.scope_id)
        }).collect();
        if !root.is_empty() {
            let words = root.iter().filter_map(|ix| self.manuscript.scenes.get(*ix)).map(|s| s.words).sum();
            lanes.insert(0, Lane {
                key: "documents".into(),
                title: "Documents".into(),
                words,
                accent: None,
                section: self.manuscript.scope_id.clone(),
                target: None,
                scenes: root,
                folders: Vec::new(),
            });
        }
        let unplaced: Vec<usize> = matching
            .iter()
            .copied()
            .filter(|&ix| self.manuscript.scenes.get(ix).is_some_and(|s| s.section.is_none()))
            .collect();
        if !unplaced.is_empty() {
            let w = unplaced.iter().filter_map(|&ix| self.manuscript.scenes.get(ix)).map(|s| s.words).sum();
            lanes.push(Lane {
                key: "unplaced".into(),
                title: "Unplaced".into(),
                words: w,
                accent: None,
                section: None,
                target: None,
                scenes: unplaced,
                folders: Vec::new(),
            });
        }
        lanes
    }

    /// Render the corkboard as horizontal scrollable swimlane columns (Kanban or Chapter columns).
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
                let marked = lane.target.as_ref().is_some_and(|t| self.dragging.drop.as_ref().is_some_and(|d| d.mark == Mark::Lane(t.clone())));
                let count = lane.scenes.len() + lane.folders.len();
                let count_label = if count == 1 { "1 item".to_owned() } else { format!("{count} items") };
                let mut cards: Vec<AnyElement> = lane
                    .scenes
                    .iter()
                    .filter_map(|&ix| self.manuscript.scenes.get(ix).cloned())
                    .map(|scene| h_flex().w_full().flex_none().child(self.render_card(&scene, focused, cx)).into_any_element())
                    .collect();
                cards.extend(lane.folders.iter().filter_map(|ix| self.manuscript.sections.get(*ix))
                    .map(|folder| h_flex().w_full().flex_none().child(self.render_section_card(folder, focused, cx)).into_any_element()));
                let section_for_add = lane.section.clone();
                let lane_for_drop = lane.target.clone();
                let lane_key = lane.key.clone();
                let accent = lane.accent;

                v_flex()
                    .id(SharedString::from(format!("board-col-{lane_key}")))
                    .debug_selector(move || format!("board-col-{lane_key}"))
                    .flex_none()
                    .w(px(col_w))
                    .max_h_full()
                    .rounded(radius)
                    .border_1()
                    .border_color(if marked { primary } else { border })
                    .bg(if marked { drop_target } else { desk.blend(bg.opacity(0.35)) })
                    .when_some(lane_for_drop, |col, target| {
                        col.on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                            if event.bounds.contains(&event.event.position) {
                                let drag = event.drag(cx).kind.clone();
                                this.drag_over_lane(&drag, target.clone(), cx);
                            }
                        }))
                    })
                    .child(
                        h_flex()
                            .flex_none()
                            .w_full()
                            .px_3()
                            .py_2()
                            .gap_2()
                            .items_center()
                            .border_b_1()
                            .border_color(border)
                            .when_some(accent, |hdr, color| {
                                hdr.child(div().flex_none().size(px(8.)).rounded_full().bg(color))
                            })
                            .child(div().flex_1().min_w_0().truncate().text_sm().font_semibold().child(lane.title))
                            .child(
                                div()
                                    .flex_none()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(format!("{count_label} · {}", words(lane.words))),
                            ),
                    )
                    .child(
                        v_flex()
                            .id(SharedString::from(format!("board-col-list-{}", lane.key)))
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .p_2()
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
                            .children(cards)
                            .when_some(section_for_add, |col, sec_id| {
                                col.child(crate::manuscript::controls::add_button(
                                    format!("col-add-{sec_id}"), Some(sec_id), cx,
                                ))
                            }),
                    )
            }));

        div().size_full().child(columns).into_any_element()
    }
}
