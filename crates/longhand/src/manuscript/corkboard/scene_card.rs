//! Rendering individual scene index cards on the corkboard: left accent
//! stripe, title with scene number and health cues, synopsis or
//! opening-prose fallback, custom detail rows, clickable footer, and bottom
//! goal progress bar.

use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::card_parts::render_signals;
use super::dragging::{DragKind, DraggedCard, Mark};
use super::editing::{SynopsisBox, render_synopsis_box};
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
        // Standalone columns clip at the card edge.
        let inset = if self.layout == super::LayoutMode::Columns { px(0.) } else { px(-GAP / 2. - 1.5) };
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
        let (clicked_id, over, title_id) = (id.clone(), target.clone(), id.clone());
        let group_name = SharedString::from(format!("scene-card-grp-{id}"));
        let progress = scene.progress().filter(|_| self.show_metadata);
        let over_goal = scene.meta.goal_words.is_some_and(|g| usize::try_from(g).is_ok_and(|g| g > 0 && scene.words >= g));
        let goal_fill = if over_goal { crate::theme::semantic_color("thread-3", cx) } else { primary };

        let title_el = match title_input {
            Some(input) => input,
            None => div()
                .id(SharedString::from(format!("card-title-{id}")))
                .debug_selector(|| format!("card-title-{id}"))
                .flex_1()
                .min_w_0()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .when(!self.size.is_compact(), |d| d.text_base())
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
        let body_el = syn_input.unwrap_or_else(|| self.render_synopsis(scene, cx));
        let foot_el = if self.show_metadata {
            self.render_foot(scene, cx)
        } else {
            div().text_xs().text_color(muted).child(words(scene.words)).into_any_element()
        };
        let del_el = controls::delete_button(
            &format!("scene-{id}"),
            format!("Delete {}", scene.label),
            BinderRef::Scene(id.clone()),
            cx,
        );

        let inner = v_flex()
            .flex_1()
            .min_w_0()
            .map(|card| {
                if self.size.is_compact() && !editing_synopsis {
                    card.px_2p5().py_2().gap_1()
                } else if self.size == super::options::CardSize::Large {
                    card.p_4().gap_2()
                } else {
                    card.px_3().py_2p5().gap_1p5()
                }
            })
            .child(
                h_flex()
                    .flex_none()
                    .w_full()
                    .items_center()
                    .gap_1p5()
                    .child(controls::drag_grip(cx))
                    .child(Icon::new(IconName::FileText).small().text_color(muted))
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
                    .when(scene.excluded, |row| row.child(super::scope::excluded(cx)))
                    .when(self.show_metadata, |r| r.children(render_signals(&id, scene.signals, cx)))
                    .child(div().flex_none().invisible().group_hover(group_name.clone(), |s| s.visible()).child(del_el)),
            )
            .child(body_el)
            .children(details)
            .child(div().flex_grow(1.))
            .child(foot_el);

        v_flex()
            .relative()
            .map(|d| if self.layout == super::options::LayoutMode::Grid { d.flex_1() } else { d.flex_none().w_full() })
            .min_w_0()
            .child(
                v_flex()
                    .id(SharedString::from(format!("card-{id}")))
                    .debug_selector(|| format!("card-{id}"))
                    .group(group_name)
                    .relative()
                    .w_full()
                    .flex_grow(1.)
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
                    .cursor_pointer()
                    .when(dragged_self, |c| c.opacity(0.4).border_dashed())
            .when(!cx.has_active_drag(), |card| crate::manuscript::feedback::card(card, primary))
                    .child(
                        h_flex()
                            .flex_grow(1.)
                            .items_stretch()
                            .w_full()
                            .when_some(stripe, |row, color| row.child(div().flex_none().w(px(3.)).bg(color)))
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
            .when(mark == Some(&Mark::Before(target.clone())), |d| d.child(drop_bar().left(inset)))
            .when(mark == Some(&Mark::After(target.clone())), |d| d.child(drop_bar().right(inset)))
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                let pointer = event.event.position;
                if event.bounds.contains(&pointer) {
                    let drag = event.drag(cx).kind.clone();
                    this.drag_over_card(&drag, over.clone(), pointer.x < event.bounds.center().x, cx);
                }
            }))
            .into_any_element()
    }

    /// The synopsis (or opening prose excerpt when blank and enabled), edited in place on click.
    fn render_synopsis(&self, scene: &SceneRow, cx: &mut Context<Self>) -> AnyElement {
        let id = scene.id().clone();
        let target = ItemRef::Scene(id.clone());
        let content = self.overview.scene(&self.manuscript, scene);
        if !matches!(content, crate::manuscript::overview::Body::Synopsis) {
            return content.render(&id, cx);
        }
        let empty = scene.meta.synopsis.is_empty();
        let showing_opening = empty && self.show_opening && !scene.opening.is_empty();
        let text = if !empty {
            scene.meta.synopsis.clone()
        } else if showing_opening {
            scene.opening.clone()
        } else {
            "Add a synopsis…".to_owned()
        };
        let selector = format!("card-synopsis-{id}");
        render_synopsis_box(
            SynopsisBox { selector, text, empty },
            cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.modifiers().shift || event.modifiers().control || event.modifiers().platform {
                    return;
                }
                let is_selected = this.selected.as_ref() == Some(&target);
                if event.click_count() == 1 && (is_selected || empty) {
                    cx.stop_propagation();
                    this.select(Some(target.clone()), cx);
                    this.edit_synopsis(window, cx);
                }
            }),
            cx,
        )
    }
}
