//! Reusable visual parts of corkboard cards: clickable Status pill, POV chip
//! and Thread dots, subtle health-signal badges,
//! and the multi-select batch toolbar.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::Corkboard;
use super::menus::{build_pov_menu, build_status_menu, build_threads_menu};
use super::options::status_color;
use crate::manuscript::cards::{thousands_of, thread_dots, words};
use crate::manuscript::model::{DocumentRow, DocumentSignals};
use crate::metadata_feedback::Field;
use crate::story::StoryEvent;
use crate::story::colors::issue_color;

/// Quiet editorial/continuity badges shown in the card header when non-zero.
pub(super) fn render_signals(id: &Slug, signals: DocumentSignals, cx: &App) -> Option<AnyElement> {
    if !signals.any() {
        return None;
    }
    let theme = cx.theme();
    let f_color = issue_color(cx);
    let stale_color = crate::theme::semantic_color("thread-7", cx);
    let mut parts = Vec::new();
    if signals.findings > 0 {
        parts.push(if signals.findings == 1 {
            "1 open issue".to_owned()
        } else {
            format!("{} open issues", signals.findings)
        });
    }
    if signals.notes > 0 {
        parts.push(if signals.notes == 1 {
            "1 open note".to_owned()
        } else {
            format!("{} open notes", signals.notes)
        });
    }
    if signals.stale > 0 {
        parts.push(if signals.stale == 1 {
            "1 stale detail".to_owned()
        } else {
            format!("{} stale details", signals.stale)
        });
    }
    let tip = parts.join(" · ");
    Some(
        h_flex()
            .id(SharedString::from(format!("card-signals-{id}")))
            .debug_selector(|| format!("card-signals-{id}"))
            .flex_none()
            .items_center()
            .gap_1()
            .tooltip(crate::keys::tip(tip))
            .when(signals.findings > 0, |row| row.child(Icon::new(IconName::Flag).size(px(11.)).text_color(f_color)))
            .when(signals.notes > 0, |row| {
                row.child(Icon::new(IconName::MessageSquare).size(px(11.)).text_color(theme.muted_foreground))
            })
            .when(signals.stale > 0, |row| row.child(div().size(px(6.)).rounded_full().bg(stale_color)))
            .into_any_element(),
    )
}

impl Corkboard {
    /// Card footer: clickable POV line, clickable Status badge pill, clickable
    /// Thread dots, and right-aligned word count / goal.
    pub(super) fn render_foot(&self, scene: &DocumentRow, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let id = scene.id().clone();
        let count = match scene.meta.goal_words {
            Some(goal) => format!("{} / {}", crate::inspector::thousands(scene.words), thousands_of(goal)),
            None => words(scene.words),
        };
        let s_color = status_color(scene.meta.status, cx);
        let board = cx.entity().downgrade();
        let targets = self.target_scenes(&id);

        // Status pill trigger (click opens inline status dropdown).
        let (b_st, st_targets, st_cur) = (board.clone(), targets.clone(), scene.meta.status);
        let status_pill = div()
            .id(SharedString::from(format!("card-status-{id}")))
            .debug_selector(|| format!("card-status-{id}"))
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                Button::new(SharedString::from(format!("card-status-btn-{id}")))
                    .ghost()
                    .xsmall()
                    .compact()
                    .h(px(18.))
                    .px_1p5()
                    .rounded_full()
                    .relative()
                    .bg(s_color.opacity(0.16))
                    .text_xs()
                    .font_medium()
                    .text_color(theme.foreground)
                    .tooltip("Change status")
                    .children(self.metadata_cue.field("card", &id, Field::Status, cx).map(|tint| tint.rounded_full()))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .child(div().size(px(6.)).rounded_full().bg(s_color))
                            .child(scene.meta.status.label()),
                    )
                    .dropdown_menu(move |menu, _, _| build_status_menu(menu, &st_targets, Some(st_cur), b_st.clone())),
            );

        // Clickable POV chip (flush-left above the status pill).
        let pov_row = scene.pov.clone().map(|pov| {
            let (b_pov, pov_targets, pov_choices, cur_pov) = (
                board.clone(),
                targets.clone(),
                self.manuscript.pov_choices.clone(),
                scene.meta.pov.clone(),
            );
            let tip = format!("POV: {pov} · Click to change");
            h_flex()
                .id(SharedString::from(format!("card-pov-{id}")))
                .w_full()
                .justify_start()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    Button::new(SharedString::from(format!("card-pov-btn-{id}")))
                        .ghost()
                        .xsmall()
                        .compact()
                        .relative()
                        .h(px(18.))
                        .px_0p5()
                        .max_w_full()
                        .text_xs()
                        .text_color(muted)
                        .tooltip(tip)
                        .children(self.metadata_cue.field("card", &id, Field::Pov, cx))
                        .child(div().max_w_full().truncate().child(pov))
                        .dropdown_menu(move |menu, _, _| {
                            build_pov_menu(menu, &pov_targets, &pov_choices, cur_pov.as_ref(), b_pov.clone())
                        }),
                )
        });

        // Clickable thread dots cluster (left-aligned right beside the status pill).
        let threads_el = if !scene.threads.is_empty() {
            let (b_th, th_targets, all_th, own_th) = (
                board,
                targets,
                self.manuscript.all_threads.clone(),
                scene.meta.threads.clone(),
            );
            h_flex()
                .id(SharedString::from(format!("card-threads-{id}")))
                .flex_1()
                .min_w_0()
                .justify_start()
                .overflow_hidden()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    Button::new(SharedString::from(format!("card-threads-btn-{id}")))
                        .ghost()
                        .xsmall()
                        .compact()
                        .relative()
                        .h(px(18.))
                        .px_1()
                        .children(self.metadata_cue.field("card", &id, Field::Threads, cx))
                        .child(thread_dots(&id, &scene.threads, cx))
                        .dropdown_menu(move |menu, _, _| {
                            build_threads_menu(menu, &th_targets, &all_th, &own_th, b_th.clone())
                        }),
                )
                .into_any_element()
        } else {
            div().flex_1().into_any_element()
        };

        v_flex()
            .flex_none()
            .w_full()
            .gap_1()
            .children(pov_row)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .text_color(muted)
                    .child(status_pill)
                    .child(threads_el)
                    .child(div().relative().flex_none().children(self.metadata_cue.field("card", &id, Field::Goal, cx)).child(count)),
            )
            .into_any_element()
    }

    /// Compact batch action bar shown above the board whenever 2+ document cards are selected.
    pub(super) fn render_selection_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.selected_documents.len() < 2 {
            return None;
        }
        let theme = cx.theme();
        let targets: Vec<Slug> = self
            .manuscript
            .scenes
            .iter()
            .map(|s| s.id().clone())
            .filter(|id| self.selected_documents.contains(id))
            .collect();
        let count = targets.len();
        let board = cx.entity().downgrade();
        let (b_st, t_st) = (board.clone(), targets.clone());
        let (b_pov, t_pov, pov_choices) = (board.clone(), targets.clone(), self.manuscript.pov_choices.clone());
        let (b_mv, t_mv, folders) = (board, targets, self.manuscript.destination_folders.clone());

        Some(
            h_flex()
                .debug_selector(|| "corkboard-selection-bar".into())
                .flex_none()
                .w_full()
                .px_3()
                .py_1()
                .gap_2()
                .items_center()
                .bg(theme.list_active.opacity(0.55))
                .border_b_1()
                .border_color(theme.border)
                .text_xs()
                .child(div().font_semibold().child(format!("{count} scenes selected")))
                .child(
                    Button::new("batch-status")
                        .xsmall()
                        .outline()
                        .label("Status")
                        .dropdown_caret(true)
                        .dropdown_menu(move |menu, _, _| build_status_menu(menu, &t_st, None, b_st.clone())),
                )
                .child(
                    Button::new("batch-pov")
                        .xsmall()
                        .outline()
                        .label("POV")
                        .dropdown_caret(true)
                        .dropdown_menu(move |menu, _, _| build_pov_menu(menu, &t_pov, &pov_choices, None, b_pov.clone())),
                )
                .when(!folders.is_empty(), |bar| {
                    bar.child(
                        Button::new("batch-move")
                            .xsmall()
                            .outline()
                            .label("Move to")
                            .dropdown_caret(true)
                            .dropdown_menu(move |mut menu, _, _| {
                                for (sec_id, title) in &folders {
                                    let (b, t, dest) = (b_mv.clone(), t_mv.clone(), sec_id.clone());
                                    menu = menu.item(PopupMenuItem::new(title.clone()).on_click(move |_, _, cx| {
                                        b.update(cx, |this, cx| {
                                            let at = this.documents_of(&dest).filter(|s| !t.contains(s)).count();
                                            cx.emit(StoryEvent::PlaceDocuments {
                                                scenes: t.clone(),
                                                section: dest.clone(),
                                                at,
                                            });
                                        })
                                        .ok();
                                    }));
                                }
                                menu
                            }),
                    )
                })
                .child(div().flex_1())
                .child(
                    Button::new("batch-clear")
                        .xsmall()
                        .ghost()
                        .label("Clear selection")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.selected_documents.clear();
                            if let Some(crate::manuscript::ItemRef::Document(id)) = &this.selected {
                                this.selected_documents.insert(id.clone());
                            }
                            cx.notify();
                        })),
                )
                .into_any_element(),
        )
    }
}
