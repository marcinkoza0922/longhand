//! Compact preview strip shown beneath a collapsed corkboard section heading,
//! hinting at the hidden child sections or scenes and letting the writer click
//! to expand the section or reveal a specific hidden item.

use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::num::LossyFrom;

use super::bubble::BUBBLE_PAD;
use super::dragging::DraggedCard;
use super::options::{card_stripe, status_color};
use super::{Corkboard, PADDING};
use crate::manuscript::ItemRef;
use crate::manuscript::cards::words;
use crate::manuscript::model::{Line, SceneRow, SectionRow};
use crate::story::StoryEvent;
use crate::story::colors::finding_color;

struct HiddenSection<'a> {
    row: &'a SectionRow,
    has_findings: bool,
}

#[derive(Default)]
struct HiddenPreview<'a> {
    /// Direct child container sections hidden under this section.
    sections: Vec<HiddenSection<'a>>,
    /// Direct scenes hidden under this section.
    scenes: Vec<&'a SceneRow>,
    /// Total scenes anywhere inside this section's subtree.
    descendant_scenes: usize,
    /// Whether there are nested container sections deeper than `depth + 1`.
    has_deeper_sections: bool,
}

impl Corkboard {
    /// Expand `section` in place and select a hidden child item without jumping
    /// the viewport away from the section.
    pub(super) fn expand_and_select(
        &mut self,
        section: &Slug,
        target: ItemRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        self.finish(cx);
        let changed = self.collapsed.remove(section);
        if changed {
            self.lay_out(cx);
            cx.emit(StoryEvent::StateChanged);
        }
        self.set_selected(Some(target), cx);
        cx.notify();
    }

    fn hidden_preview(&self, sec_ix: usize) -> HiddenPreview<'_> {
        let mut preview = HiddenPreview::default();
        let Some(section) = self.manuscript.sections.get(sec_ix) else {
            return preview;
        };
        let Some(start) = self.manuscript.lines.iter().position(|l| *l == Line::Section(sec_ix)) else {
            return preview;
        };
        let parent_depth = section.depth;
        for line in self.manuscript.lines.get(start + 1..).unwrap_or_default() {
            match line {
                Line::Section(child_ix) => {
                    let Some(child) = self.manuscript.sections.get(*child_ix) else { continue };
                    if child.depth <= parent_depth {
                        break;
                    }
                    if child.depth == parent_depth + 1 {
                        preview.sections.push(HiddenSection { row: child, has_findings: false });
                    } else {
                        preview.has_deeper_sections = true;
                    }
                }
                Line::Scene(scene_ix) => {
                    let Some(scene) = self.manuscript.scenes.get(*scene_ix) else { continue };
                    if scene.depth <= parent_depth {
                        break;
                    }
                    preview.descendant_scenes += 1;
                    if scene.section.as_ref() == Some(&section.id) {
                        preview.scenes.push(scene);
                    } else if scene.signals.findings > 0
                        && let Some(last) = preview.sections.last_mut()
                    {
                        last.has_findings = true;
                    }
                }
                Line::Unplaced(_) => break,
                Line::Gap(_) => {}
            }
        }
        preview
    }

    fn max_hint_chips(&self, ancestors: usize) -> usize {
        let width = self.width.get().as_f32();
        if width > 0. {
            let nested = f32::lossy_from(ancestors + 1) * 2. * BUBBLE_PAD;
            let avail = (width - 2. * PADDING - nested - 96.).max(0.);
            usize::lossy_from((avail / 124.).floor()).clamp(2, 8)
        } else {
            (self.columns * 2).clamp(2, 8)
        }
    }

    /// A quiet single-row preview of the hidden child sections or scenes
    /// sitting directly inside a folded section bubble, aligned with its cards.
    pub(super) fn render_folded_hint(
        &self,
        sec_ix: usize,
        section: &SectionRow,
        ancestors: usize,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let preview = self.hidden_preview(sec_ix);
        let total = preview.sections.len() + preview.scenes.len();
        if total == 0 {
            return None;
        }
        let (muted, primary, border_col, bg, foreground, muted_bg, f_color) = {
            let theme = cx.theme();
            (
                theme.muted_foreground,
                theme.primary,
                theme.border,
                theme.background,
                theme.foreground,
                theme.muted,
                finding_color(cx),
            )
        };
        let cap = self.max_hint_chips(ancestors);
        let parent_id = section.id.clone();
        let mut chips: Vec<AnyElement> = Vec::with_capacity(cap.min(total));

        for hidden in preview.sections.iter().take(cap) {
            let child = hidden.row;
            let child_id = child.id.clone();
            let expand_id = parent_id.clone();
            let sel = format!("board-hint-section-{child_id}");
            let tip = format!("{} · {} · {} · Click to reveal", child.title, child.child_summary, words(child.words));
            chips.push(
                h_flex()
                    .id(SharedString::from(sel.clone()))
                    .debug_selector(move || sel.clone())
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_0p5()
                    .rounded_sm()
                    .border_1()
                    .border_t_2()
                    .border_color(border_col.opacity(0.8))
                    .bg(bg)
                    .cursor_pointer()
                    .hover(move |s| s.border_color(primary.opacity(0.75)))
                    .tooltip(crate::keys::tip(tip))
                    .child(Icon::new(IconName::Folder).size(px(11.)).text_color(muted))
                    .child(
                        div()
                            .max_w(px(145.))
                            .truncate()
                            .text_xs()
                            .font_medium()
                            .text_color(foreground.opacity(0.9))
                            .child(child.title.clone()),
                    )
                    .when(child.child_count > 0, |chip| {
                        chip.child(
                            div()
                                .flex_none()
                                .text_xs()
                                .text_color(muted)
                                .child(format!("· {}", child.child_summary)),
                        )
                    })
                    .when(hidden.has_findings, |chip| {
                        chip.child(Icon::new(IconName::Flag).size(px(10.)).text_color(f_color))
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.expand_and_select(&expand_id, ItemRef::Section(child_id.clone()), window, cx);
                    }))
                    .into_any_element(),
            );
        }

        let remaining = cap.saturating_sub(chips.len());
        for scene in preview.scenes.iter().take(remaining) {
            let scene_id = scene.id().clone();
            let expand_id = parent_id.clone();
            let sel = format!("board-hint-scene-{scene_id}");
            let unwritten = scene.words == 0;
            let dot = card_stripe(scene, self.color_by, cx).unwrap_or_else(|| status_color(scene.meta.status, cx));
            let tip = format!(
                "{} · {} · {} · Click to reveal",
                scene.label,
                scene.meta.status.label(),
                words(scene.words),
            );
            chips.push(
                h_flex()
                    .id(SharedString::from(sel.clone()))
                    .debug_selector(move || sel.clone())
                    .flex_none()
                    .items_center()
                    .gap_1p5()
                    .px_2()
                    .py_0p5()
                    .rounded_sm()
                    .border_1()
                    .when(unwritten, |chip| chip.border_dashed())
                    .border_color(border_col.opacity(0.75))
                    .bg(if unwritten { bg.opacity(0.72) } else { bg })
                    .cursor_pointer()
                    .hover(move |s| s.border_color(primary.opacity(0.75)))
                    .tooltip(crate::keys::tip(tip))
                    .child(div().flex_none().size(px(6.)).rounded_full().bg(dot))
                    .when(self.show_numbers, |chip| {
                        chip.child(
                            div()
                                .flex_none()
                                .text_xs()
                                .text_color(muted.opacity(0.75))
                                .child(format!("{}", scene.index_in_section)),
                        )
                    })
                    .child(
                        div()
                            .max_w(px(145.))
                            .truncate()
                            .text_xs()
                            .text_color(if unwritten { muted } else { foreground.opacity(0.9) })
                            .child(scene.label.clone()),
                    )
                    .when(scene.signals.findings > 0, |chip| {
                        chip.child(Icon::new(IconName::Flag).size(px(10.)).text_color(f_color))
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.expand_and_select(&expand_id, ItemRef::Scene(scene_id.clone()), window, cx);
                    }))
                    .into_any_element(),
            );
        }

        let overflow = total.saturating_sub(chips.len());
        let nested_total = (!preview.sections.is_empty()
            && preview.descendant_scenes > 0
            && (preview.sections.len() > 1 || preview.has_deeper_sections)
            && self.active_card_level().is_none())
        .then(|| {
            if preview.descendant_scenes == 1 {
                "1 scene".to_owned()
            } else {
                format!("{} scenes", preview.descendant_scenes)
            }
        });

        let (click_id, drop_id, tray_sel, more_sel) = (
            parent_id.clone(),
            parent_id.clone(),
            format!("board-folded-hint-{parent_id}"),
            format!("board-folded-hint-more-{parent_id}"),
        );
        let tip = format!("Expand {}", section.title);

        Some(
            h_flex()
                .id(SharedString::from(tray_sel.clone()))
                .debug_selector(move || tray_sel.clone())
                .w_full()
                .pt_0p5()
                .gap_1p5()
                .items_center()
                .cursor_pointer()
                .tooltip(crate::keys::tip(tip))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .items_center()
                        .gap_1p5()
                        .children(chips),
                )
                .when(overflow > 0, |row| {
                    row.child(
                        div()
                            .debug_selector(move || more_sel.clone())
                            .flex_none()
                            .px_1p5()
                            .py_0p5()
                            .rounded_sm()
                            .bg(muted_bg.opacity(0.65))
                            .text_xs()
                            .text_color(muted)
                            .child(format!("+{overflow} more")),
                    )
                })
                .when_some(nested_total, |row, label| {
                    row.child(div().flex_none().text_xs().text_color(muted).child(label))
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.toggle_collapsed(&click_id, cx);
                }))
                .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let drag = event.drag(cx).kind.clone();
                        this.drag_over_chapter(&drag, &drop_id, cx);
                    }
                }))
                .into_any_element(),
        )
    }
}
