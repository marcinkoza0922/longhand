//! Reusable visual parts of corkboard cards: clickable Status pill, POV chip
//! and Thread dots, subtle health-signal badges, ghost "+ New scene" cards,
//! and the multi-select batch toolbar.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::Corkboard;
use super::dragging::{DraggedCard, Mark};
use super::menus::{build_pov_menu, build_status_menu, build_threads_menu};
use super::options::status_color;
use crate::manuscript::cards::{thousands_of, thread_dots, words};
use crate::manuscript::model::{SceneRow, SceneSignals};
use crate::story::StoryEvent;
use crate::story::colors::finding_color;

/// Quiet editorial/continuity badges shown in the card header when non-zero.
pub(super) fn render_signals(id: &Slug, signals: SceneSignals, cx: &App) -> Option<AnyElement> {
    if !signals.any() {
        return None;
    }
    let theme = cx.theme();
    let f_color = finding_color(cx);
    let stale_color = crate::theme::semantic_color("thread-7", cx);
    let mut parts = Vec::new();
    if signals.findings > 0 {
        parts.push(if signals.findings == 1 {
            "1 open finding".to_owned()
        } else {
            format!("{} open findings", signals.findings)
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
            .when(signals.findings > 0, |row| {
                row.child(Icon::new(IconName::Flag).size(px(11.)).text_color(f_color))
            })
            .when(signals.notes > 0, |row| {
                row.child(Icon::new(IconName::MessageSquare).size(px(11.)).text_color(theme.muted_foreground))
            })
            .when(signals.stale > 0, |row| {
                row.child(div().size(px(6.)).rounded_full().bg(stale_color))
            })
            .into_any_element(),
    )
}

impl Corkboard {
    /// Card footer: clickable POV line, clickable Status badge pill, clickable
    /// Thread dots, and right-aligned word count / goal.
    pub(super) fn render_foot(&self, scene: &SceneRow, cx: &mut Context<Self>) -> AnyElement {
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
                    .bg(s_color.opacity(0.16))
                    .text_xs()
                    .font_medium()
                    .text_color(theme.foreground)
                    .tooltip("Change status")
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .child(div().size(px(6.)).rounded_full().bg(s_color))
                            .child(scene.meta.status.label()),
                    )
                    .dropdown_menu(move |menu, _, _| {
                        build_status_menu(menu, &st_targets, Some(st_cur), b_st.clone())
                    }),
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
                        .h(px(18.))
                        .px_0p5()
                        .max_w_full()
                        .text_xs()
                        .text_color(muted)
                        .tooltip(tip)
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
                        .h(px(18.))
                        .px_1()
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
                    .child(div().flex_none().child(count)),
            )
            .into_any_element()
    }

    /// Quiet dashed "+ New scene" ghost card (full card height when sharing a
    /// row with scenes, or a slim bar when it would otherwise start an empty row).
    pub(super) fn render_ghost_add(&self, section: &Slug, at: usize, slim: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let marked = self.dragging.drop.as_ref().is_some_and(|d| d.mark == Mark::Into(section.clone()));
        let card_h = if slim { 36. } else { self.size.base_height() };
        let (sec_click, sec_drop) = (section.clone(), section.clone());
        let selector = format!("board-ghost-add-{section}");
        let inner = if slim {
            h_flex()
                .id(SharedString::from(selector.clone()))
                .debug_selector(move || selector.clone())
                .w_full()
                .h(px(card_h))
                .gap_1p5()
                .items_center()
                .justify_center()
                .rounded(theme.radius)
                .border_1()
                .border_dashed()
                .border_color(if marked { theme.primary } else { theme.border.opacity(0.75) })
                .bg(if marked { theme.drop_target } else { theme.background.opacity(0.28) })
                .cursor_pointer()
                .text_xs()
                .text_color(theme.muted_foreground)
                .hover(|s| {
                    s.text_color(theme.foreground)
                        .border_color(theme.primary.opacity(0.7))
                        .bg(theme.background.opacity(0.6))
                })
                .tooltip(crate::keys::tip("Add a new scene to this chapter"))
                .child(Icon::new(IconName::Plus).xsmall())
                .child("New scene")
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(StoryEvent::InsertScene { section: sec_click.clone(), at });
                }))
                .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let drag = event.drag(cx).kind.clone();
                        this.drag_over_chapter(&drag, &sec_drop, cx);
                    }
                }))
                .into_any_element()
        } else {
            v_flex()
                .id(SharedString::from(selector.clone()))
                .debug_selector(move || selector.clone())
                .h(px(card_h))
                .rounded(theme.radius)
                .border_1()
                .border_dashed()
                .border_color(if marked { theme.primary } else { theme.border.opacity(0.75) })
                .bg(if marked { theme.drop_target } else { theme.background.opacity(0.28) })
                .items_center()
                .justify_center()
                .gap_1()
                .cursor_pointer()
                .text_xs()
                .text_color(theme.muted_foreground)
                .hover(|s| {
                    s.text_color(theme.foreground)
                        .border_color(theme.primary.opacity(0.7))
                        .bg(theme.background.opacity(0.6))
                })
                .tooltip(crate::keys::tip("Add a new scene to this chapter"))
                .child(Icon::new(IconName::Plus).small())
                .child("New scene")
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(StoryEvent::InsertScene { section: sec_click.clone(), at });
                }))
                .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let drag = event.drag(cx).kind.clone();
                        this.drag_over_chapter(&drag, &sec_drop, cx);
                    }
                }))
                .into_any_element()
        };
        div().flex_1().min_w_0().child(inner).into_any_element()
    }

    /// Compact batch action bar shown above the board whenever 2+ scene cards are selected.
    pub(super) fn render_selection_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.selected_scenes.len() < 2 {
            return None;
        }
        let theme = cx.theme();
        let targets: Vec<Slug> = self
            .manuscript
            .scenes
            .iter()
            .map(|s| s.id().clone())
            .filter(|id| self.selected_scenes.contains(id))
            .collect();
        let count = targets.len();
        let board = cx.entity().downgrade();
        let (b_st, t_st) = (board.clone(), targets.clone());
        let (b_pov, t_pov, pov_choices) = (board.clone(), targets.clone(), self.manuscript.pov_choices.clone());
        let (b_mv, t_mv, chapters) = (board, targets, self.manuscript.chapter_targets.clone());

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
                        .dropdown_menu(move |menu, _, _| {
                            build_pov_menu(menu, &t_pov, &pov_choices, None, b_pov.clone())
                        }),
                )
                .when(!chapters.is_empty(), |bar| {
                    bar.child(
                        Button::new("batch-move")
                            .xsmall()
                            .outline()
                            .label("Move to")
                            .dropdown_caret(true)
                            .dropdown_menu(move |mut menu, _, _| {
                                for (sec_id, title) in &chapters {
                                    let (b, t, dest) = (b_mv.clone(), t_mv.clone(), sec_id.clone());
                                    menu = menu.item(PopupMenuItem::new(title.clone()).on_click(move |_, _, cx| {
                                        b.update(cx, |this, cx| {
                                            let at = this.scenes_of(&dest).filter(|s| !t.contains(s)).count();
                                            cx.emit(StoryEvent::PlaceScenes {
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
                            this.selected_scenes.clear();
                            if let Some(crate::manuscript::ItemRef::Scene(id)) = &this.selected {
                                this.selected_scenes.insert(id.clone());
                            }
                            cx.notify();
                        })),
                )
                .into_any_element(),
        )
    }
}
