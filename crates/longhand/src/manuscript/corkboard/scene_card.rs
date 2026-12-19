//! Rendering individual scene index cards on the corkboard: left accent
//! stripe, ruled title header with scene number and health cues, synopsis or
//! opening-prose fallback, custom detail rows, clickable footer, and bottom
//! goal progress bar.

use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom;

use super::card_parts::render_signals;
use super::dragging::{DragKind, DraggedCard, Mark};
use super::options::card_stripe;
use super::{Corkboard, GAP};
use crate::binder::BinderRef;
use crate::manuscript::ItemRef;
use crate::manuscript::cards::words;
use crate::manuscript::controls;
use crate::manuscript::model::SceneRow;

impl Corkboard {
    pub(super) fn render_card(&self, scene: &SceneRow, focused: bool, cx: &mut Context<Self>) -> AnyElement {
        let details = self.render_details(scene, cx);
        let extra = f32::lossy_from(details.len()) * 22.;
        let (muted, radius, primary, border_col, drag_border, bg, list_active) = {
            let theme = cx.theme();
            (
                theme.muted_foreground,
                theme.radius,
                theme.primary,
                theme.border,
                theme.drag_border,
                theme.background,
                theme.list_active,
            )
        };
        let id = scene.id().clone();
        let target = ItemRef::Scene(id.clone());
        let primary_selected = self.selected.as_ref() == Some(&target);
        let multi_selected = self.selected_scenes.contains(&id) && self.selected_scenes.len() > 1;
        let selected = primary_selected || multi_selected;
        let editing_synopsis = self.editing.as_ref().is_some_and(|e| e.target == target && e.is_synopsis());
        let is_editing = self.editing.as_ref().is_some_and(|e| e.target == target);
        let title_input = self.editing.as_ref().filter(|e| e.target == target).and_then(|e| e.render_title(cx));
        let syn_input = self.editing.as_ref().filter(|e| e.target == target).and_then(|e| e.render_synopsis(None, cx));
        let dragged_self = self.is_dragged_scene(&id);
        let unwritten = scene.words == 0;
        let stripe = card_stripe(scene, self.color_by, cx);
        let mark = self.dragging.drop.as_ref().map(|drop| &drop.mark);
        let drop_bar = || {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(3.))
                .rounded_full()
                .bg(drag_border)
                .debug_selector(|| "board-drop-line".into())
        };
        let border = match (selected, focused || is_editing) {
            (true, true) => primary,
            (true, false) => muted,
            (false, _) => border_col,
        };
        let card_h = if self.size.is_compact() && !editing_synopsis {
            self.size.base_height() + extra
        } else {
            self.size.base_height().max(176.) + extra
        };
        let drag_scenes = self.target_scenes(&id);
        let dragged = DraggedCard {
            kind: DragKind::Scenes(drag_scenes),
            title: scene.label.clone().into(),
            preview: if scene.meta.synopsis.is_empty() {
                scene.opening.clone().into()
            } else {
                scene.meta.synopsis.replace('\n', " ").into()
            },
            meta: format!("{} · {}", scene.meta.status.label(), words(scene.words)).into(),
            stripe,
        };
        let (this_drag, board_menu) = (cx.entity().downgrade(), cx.entity().downgrade());
        let scene_for_menu = scene.clone();
        let (clicked_id, over, title_id) = (id.clone(), id.clone(), id.clone());
        let group_name = SharedString::from(format!("scene-card-grp-{id}"));
        let progress = scene.progress();
        let over_goal = scene.meta.goal_words.is_some_and(|g| usize::try_from(g).is_ok_and(|g| g > 0 && scene.words >= g));
        let goal_fill = if over_goal { crate::theme::semantic_color("thread-3", cx) } else { primary };

        let title_el = match title_input {
            Some(input) => input,
            None => div()
                .id(SharedString::from(format!("card-title-{id}")))
                .debug_selector(|| format!("card-title-{id}"))
                .flex_1()
                .min_w_0()
                .truncate()
                .text_sm()
                .font_semibold()
                .child(scene.label.clone())
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    if event.click_count() == 1
                        && !event.modifiers().shift
                        && !event.modifiers().control
                        && !event.modifiers().platform
                        && this.selected.as_ref() == Some(&ItemRef::Scene(title_id.clone()))
                        && this.selected_scenes.len() <= 1
                    {
                        cx.stop_propagation();
                        this.edit_title(window, cx);
                    }
                }))
                .into_any_element(),
        };
        let body_el = syn_input.unwrap_or_else(|| self.render_synopsis(scene, muted, cx));
        let foot_el = self.render_foot(scene, cx);
        let del_el = controls::delete_button(
            &format!("scene-{id}"),
            format!("Delete {}", scene.label),
            BinderRef::Scene(id.clone()),
            cx,
        );

        let inner = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .map(|card| {
                if self.size.is_compact() && !editing_synopsis {
                    card.px_2p5().py_2().gap_1()
                } else {
                    card.px_3().py_2p5().gap_1p5()
                }
            })
            .child(
                h_flex()
                    .flex_none()
                    .w_full()
                    .pb_1()
                    .border_b_1()
                    .border_color(border_col.opacity(0.55))
                    .items_center()
                    .gap_1p5()
                    .when(self.show_numbers, |row| {
                        row.child(
                            div()
                                .flex_none()
                                .text_xs()
                                .text_color(muted.opacity(0.8))
                                .child(format!("{}", scene.index_in_section)),
                        )
                    })
                    .child(title_el)
                    .children(render_signals(&id, scene.signals, cx))
                    .child(div().flex_none().invisible().group_hover(group_name.clone(), |s| s.visible()).child(del_el)),
            )
            .child(body_el)
            .children(details)
            .child(foot_el);

        div()
            .relative()
            .flex_1()
            .min_w_0()
            .when(mark == Some(&Mark::Before(id.clone())), |d| d.child(drop_bar().left(px(-GAP / 2. - 1.5))))
            .when(mark == Some(&Mark::After(id.clone())), |d| d.child(drop_bar().right(px(-GAP / 2. - 1.5))))
            .child(
                v_flex()
                    .id(SharedString::from(format!("card-{id}")))
                    .debug_selector(|| format!("card-{id}"))
                    .group(group_name)
                    .relative()
                    .h(px(card_h))
                    .overflow_hidden()
                    .rounded(radius)
                    .border_1()
                    .when(unwritten && !selected, |c| c.border_dashed())
                    .border_color(border)
                    .bg(if selected {
                        bg.blend(list_active.opacity(0.32))
                    } else if unwritten {
                        bg.opacity(0.86)
                    } else {
                        bg
                    })
                    .shadow_sm()
                    .cursor_pointer()
                    .when(dragged_self, |c| c.opacity(0.4).border_dashed())
                    .child(
                        h_flex()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .when_some(stripe, |row, color| row.child(div().flex_none().w(px(3.)).h_full().bg(color)))
                            .child(inner),
                    )
                    .when_some(progress, |card, done| {
                        card.child(
                            div()
                                .flex_none()
                                .w_full()
                                .h(px(3.))
                                .bg(border_col.opacity(0.5))
                                .child(div().h_full().w(relative(done)).bg(goal_fill)),
                        )
                    })
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.focus.focus(window, cx);
                        if event.click_count() == 2 {
                            this.select(Some(ItemRef::Scene(clicked_id.clone())), cx);
                            this.open(cx);
                        } else {
                            this.click_scene_card(&clicked_id, event.modifiers(), cx);
                        }
                    }))
                    .on_drag(dragged, move |dragged, _, _, cx| {
                        this_drag.update(cx, |this, cx| this.start_drag_kind(dragged.kind.clone(), cx)).ok();
                        cx.new(|_| dragged.clone())
                    })
                    .context_menu(move |menu, window, cx| {
                        if let Some(b) = board_menu.upgrade() {
                            let data = b.read(cx).scene_menu_data(&scene_for_menu);
                            Self::build_scene_context_menu(data, &scene_for_menu, menu, window, cx, board_menu.clone())
                        } else {
                            menu
                        }
                    }),
            )
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                let pointer = event.event.position;
                if event.bounds.contains(&pointer) {
                    let drag = event.drag(cx).kind.clone();
                    this.drag_over_card(&drag, &over, pointer.x < event.bounds.center().x, cx);
                }
            }))
            .into_any_element()
    }

    /// The synopsis (or opening prose excerpt when blank and enabled), edited in place on click.
    fn render_synopsis(&self, scene: &SceneRow, muted: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let id = scene.id().clone();
        let target = ItemRef::Scene(id.clone());
        let empty = scene.meta.synopsis.is_empty();
        let showing_opening = empty && self.show_opening && !scene.opening.is_empty();
        let text = if !empty {
            scene.meta.synopsis.clone()
        } else if showing_opening {
            scene.opening.clone()
        } else {
            "Add a synopsis…".to_owned()
        };
        let lines = self.size.synopsis_lines(scene.pov.is_some());
        div()
            .id(SharedString::from(format!("card-synopsis-{id}")))
            .debug_selector(|| format!("card-synopsis-{id}"))
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .text_sm()
            .line_height(relative(1.38))
            .cursor_text()
            .when(empty, |this| this.text_color(muted))
            .when(showing_opening, |this| this.italic())
            .when(!empty, |this| this.text_color(cx.theme().foreground.opacity(0.88)))
            .when(showing_opening, |this| {
                this.tooltip(crate::keys::tip("Opening prose · Click to write a synopsis"))
            })
            .child(if self.size.is_compact() {
                div().w_full().truncate().child(text.replace('\n', " "))
            } else {
                div().line_clamp(lines).text_ellipsis().child(text)
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.modifiers().shift || event.modifiers().control || event.modifiers().platform {
                    return;
                }
                let selected = this.selected.as_ref() == Some(&target);
                if event.click_count() == 1 && (selected || empty) {
                    cx.stop_propagation();
                    this.select(Some(target.clone()), cx);
                    this.edit_synopsis(window, cx);
                }
            }))
            .into_any_element()
    }
}
