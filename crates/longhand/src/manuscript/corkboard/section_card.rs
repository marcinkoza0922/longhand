//! Container sections shown as index cards in the
//! corkboard grid, plus section collapse/expand and parent-navigation helpers.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::dragging::{DragKind, DraggedCard, Mark};
use super::editing::{SynopsisBox, render_synopsis_box};
use super::options::{GroupBy, LayoutMode};
use super::{CardItem, Corkboard, GAP, Row};
use crate::binder::BinderRef;
use crate::manuscript::ItemRef;
use crate::manuscript::cards::words;
use crate::manuscript::controls;
use crate::manuscript::model::SectionRow;
use crate::story::StoryEvent;

impl Corkboard {
    pub(super) fn toggle_collapsed(&mut self, id: &Slug, cx: &mut Context<Self>) {
        self.finish(cx);
        if !self.collapsed.remove(id) {
            self.collapsed.insert(id.clone());
        }
        self.lay_out(cx);
        self.selected_scenes
            .retain(|scene| self.manuscript.position(scene).is_some_and(|ix| self.visible.contains(&CardItem::Scene(ix))));
        if self.selected_row().is_none() {
            // The selected scene or nested section was hidden inside `id`.
            // Move selection onto `id`'s own heading without jumping the viewport.
            let fallback = self
                .manuscript
                .section_position(id)
                .filter(|&ix| self.rows.iter().any(|r| matches!(r, Row::SectionHeading { ix: r_ix, .. } if *r_ix == ix)))
                .map(|_| ItemRef::Section(id.clone()))
                .or_else(|| self.selected.as_ref().and_then(|item| self.visible_ancestor_of(item)))
                .or_else(|| self.first_visible_item());
            self.set_selected(fallback, cx);
            // If `id`'s heading had been scrolled off the top (e.g. folding via `z`
            // from deep inside a long chapter), bring the collapsed heading into view.
            if let Some(row) = self.selected_row()
                && self.list.item_is_above_viewport(row).unwrap_or(false)
            {
                self.list.scroll_to(ListOffset { item_ix: row, offset_in_item: px(0.) });
            }
        }
        cx.emit(StoryEvent::StateChanged);
        cx.notify();
    }

    pub(super) fn expand_all(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        let mut changed = false;
        for id in self.foldable_section_ids() {
            changed |= self.collapsed.remove(&id);
        }
        if changed {
            self.lay_out(cx);
            if self.selected_row().is_none() {
                let fallback = self.first_visible_item();
                self.set_selected(fallback, cx);
            }
            cx.emit(StoryEvent::StateChanged);
            cx.notify();
        }
    }

    pub(super) fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        let mut changed = false;
        for id in self.foldable_section_ids() {
            changed |= self.collapsed.insert(id);
        }
        if changed {
            self.lay_out(cx);
            self.selected_scenes.retain(|scene| {
                self.manuscript.position(scene).is_some_and(|ix| self.visible.contains(&CardItem::Scene(ix)))
            });
            if self.selected_row().is_none() {
                let fallback = self
                    .selected
                    .as_ref()
                    .and_then(|item| self.visible_ancestor_of(item))
                    .or_else(|| self.first_visible_item());
                self.set_selected(fallback, cx);
            }
            cx.emit(StoryEvent::StateChanged);
            cx.notify();
        }
    }

    pub(super) fn go_to_parent(&mut self, cx: &mut Context<Self>) {
        if let Some(parent) = self.manuscript.parent_crumb() {
            cx.emit(StoryEvent::ScopeSection(parent.section.clone()));
        }
    }

    /// The effective card level for the current scope and filters (`None` = scenes).
    pub(super) fn active_card_level(&self) -> Option<&Slug> {
        if self.group_by != GroupBy::Structure || self.layout != LayoutMode::Grid {
            return None;
        }
        self.overview.level(&self.manuscript)
    }

    pub(super) fn set_card_level(&mut self, level: Option<Slug>, cx: &mut Context<Self>) {
        self.finish(cx);
        if level.is_some() {
            self.layout = LayoutMode::Grid;
        }
        self.overview.choose_level(&self.manuscript, level.as_ref());
        let next = self.selected.as_ref().and_then(|s| self.manuscript.at_level(s, level.as_ref()));
        self.selected_scenes.clear();
        if let Some(ref item) = next {
            for parent in self.manuscript.ancestors_of(item) {
                self.collapsed.remove(&parent);
            }
        }
        self.lay_out(cx);
        self.select(next.or_else(|| self.first_visible_item()), cx);
        cx.emit(StoryEvent::StateChanged);
    }

    pub(super) fn drill_into(&mut self, section: &Slug, cx: &mut Context<Self>) {
        cx.emit(StoryEvent::ScopeSection(Some(section.clone())));
    }

    /// Section IDs currently rendered as foldable headings on the board.
    pub(super) fn foldable_section_ids(&self) -> Vec<Slug> {
        if self.group_by != GroupBy::Structure {
            return Vec::new();
        }
        match self.active_card_level() {
            None => self.manuscript.sections.iter().map(|s| s.id.clone()).collect(),
            Some(lvl) => {
                let mut out = Vec::new();
                let mut skip_below: Option<usize> = None;
                for sec in &self.manuscript.sections {
                    if skip_below.is_some_and(|d| sec.depth > d) {
                        continue;
                    }
                    skip_below = None;
                    if sec.level == *lvl {
                        skip_below = Some(sec.depth);
                    } else {
                        out.push(sec.id.clone());
                    }
                }
                out
            }
        }
    }

    /// A section with the same reading width and text treatment as a scene.
    pub(super) fn render_section_card(&self, section: &SectionRow, focused: bool, cx: &mut Context<Self>) -> AnyElement {
        let (muted, radius, primary, border_col, drag_border, drop_target, bg, list_active) = {
            let theme = cx.theme();
            (
                theme.muted_foreground,
                theme.radius,
                theme.primary,
                theme.border,
                theme.drag_border,
                theme.drop_target,
                theme.background,
                theme.list_active,
            )
        };
        let id = section.id.clone();
        let target = ItemRef::Section(id.clone());
        let selected = self.selected.as_ref() == Some(&target);
        let editing = self.editing.as_ref().filter(|e| e.target == target);
        let dragged_self = self.is_dragged_section(&id);
        let mark = self.dragging.drop.as_ref().map(|d| &d.mark);
        let marked_into = mark == Some(&Mark::Into(id.clone()));
        let border = match (marked_into, selected, focused || editing.is_some()) {
            (true, _, _) | (_, true, true) => primary,
            (_, true, false) => muted,
            _ => border_col,
        };
        let group_name = SharedString::from(format!("sec-card-grp-{id}"));
        let (clicked_target, drill_id, syn_target, over_id) =
            (target.clone(), id.clone(), target.clone(), id.clone());
        let title_target = target.clone();
        let empty = section.synopsis.is_empty();
        let syn_text = if empty { "Add a synopsis…".to_owned() } else { section.synopsis.clone() };
        let board = cx.entity().downgrade();
        let sec_for_menu = section.clone();
        let drag_payload = DraggedCard {
            kind: DragKind::Section(id.clone()),
            title: section.title.clone().into(),
            preview: section.child_summary.clone().into(),
            meta: words(section.words).into(),
            stripe: None,
        };
        let this_drag = cx.entity().downgrade();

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

        let title_el = match editing.and_then(|e| e.render_title(cx)) {
            Some(input) => input,
            None => div()
                .id(SharedString::from(format!("card-section-title-{id}")))
                .flex_1()
                .min_w_0()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .when(!self.size.is_compact(), |d| d.text_base())
                .child(section.title.clone())
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    if event.click_count() == 1 && this.selected.as_ref() == Some(&title_target) {
                        cx.stop_propagation();
                        this.edit_title(window, cx);
                    }
                }))
                .into_any_element(),
        };

        let content = self.overview.section(&self.manuscript, section);
        let card_body = match editing.and_then(|e| e.render_synopsis(None, cx)) {
            Some(input) => input,
            None if !matches!(content, crate::manuscript::overview::Body::Synopsis) => content.render(&id, cx),
            None => {
                let selector = format!("card-synopsis-section-{id}");
                render_synopsis_box(
                    SynopsisBox { selector, text: syn_text, empty },
                    cx.listener(move |this, event: &ClickEvent, window, cx| {
                        let is_selected = this.selected.as_ref() == Some(&syn_target);
                        if event.click_count() == 1 && (is_selected || empty) {
                            cx.stop_propagation();
                            this.select(Some(syn_target.clone()), cx);
                            this.edit_synopsis(window, cx);
                        }
                    }),
                    cx,
                )
            }
        };

        let card = v_flex()
            .id(SharedString::from(format!("card-section-{id}")))
            .debug_selector(|| format!("card-section-{id}"))
            .group(group_name.clone())
            .relative()
            .map(|card| if self.size.is_compact() && editing.is_none() { card.p_2().gap_1() } else { card.p_3().gap_1p5() })
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(if marked_into {
                drop_target
            } else if selected {
                bg.blend(list_active.opacity(0.32))
            } else {
                bg
            })
            .flex_grow(1.)
            .w_full()
            .cursor_pointer()
            .when(dragged_self, |c| c.opacity(0.4).border_dashed())
            .child(
                h_flex()
                    .flex_none()
                    .w_full()
                    .items_center()
                    .gap_1p5()
                    .child(div().flex_none().text_xs().text_color(muted).child(section.number.to_string()))
                    .child(title_el)
                    .child(
                        h_flex()
                            .flex_none()
                            .items_center()
                            .gap_0p5()
                            .when(!selected, |r| r.invisible().group_hover(group_name, |s| s.visible()))
                            .children(controls::section_add_button(&section.id, &section.child_levels, cx))
                            .child(controls::delete_button(
                                &format!("section-{}", section.id),
                                format!("Delete {}", section.title),
                                BinderRef::Section(section.id.clone()),
                                cx,
                            )),
                    ),
            )
            .child(card_body)
            .child(div().flex_grow(1.))
            .child(
                h_flex()
                    .flex_none()
                    .w_full()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .text_color(muted)
                    .child(div().flex_1().min_w_0().truncate().child(section.child_summary.clone()))
                    .child(div().flex_none().child(words(section.words)))
                    .child({
                        let drill_btn_id = section.id.clone();
                        let selector = format!("drill-{drill_btn_id}");
                        let tip = format!("Open {} level", section.title);
                        div()
                            .id(SharedString::from(selector.clone()))
                            .debug_selector(move || selector.clone())
                            .flex_none()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                Button::new(SharedString::from(format!("drill-btn-{}", section.id)))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::ArrowRight)
                                    .tooltip(tip)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.drill_into(&drill_btn_id, cx);
                                    })),
                            )
                    }),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.focus.focus(window, cx);
                this.select(Some(clicked_target.clone()), cx);
                if event.click_count() == 2 {
                    this.drill_into(&drill_id, cx);
                }
            }))
            .on_drag(drag_payload, move |dragged, _, _, cx| {
                this_drag.update(cx, |this, cx| this.start_drag_kind(dragged.kind.clone(), cx)).ok();
                cx.new(|_| dragged.clone())
            })
            .context_menu(move |menu, _, cx| {
                if let Some(b) = board.upgrade() {
                    b.read(cx).section_context_menu(&sec_for_menu, menu, board.clone())
                } else {
                    menu
                }
            });

        v_flex()
            .relative()
            .flex_1()
            .min_w_0()
            .when(mark == Some(&Mark::BeforeSection(section.id.clone())), |d| d.child(drop_bar().left(px(-GAP / 2. - 1.5))))
            .when(mark == Some(&Mark::AfterSection(section.id.clone())), |d| d.child(drop_bar().right(px(-GAP / 2. - 1.5))))
            .child(card)
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                let pointer = event.event.position;
                if event.bounds.contains(&pointer) {
                    let drag = event.drag(cx).kind.clone();
                    this.drag_over_section_card(&drag, &over_id, pointer.x < event.bounds.center().x, cx);
                }
            }))
            .into_any_element()
    }
}
