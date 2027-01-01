//! Assembled manuscript structure preview pane for [`super::CollateDialog`].

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::collation::CollationPlan;
use longhand_core::num::LossyFrom;

use super::{CollateDialog, format_words};

impl CollateDialog {
    pub(super) fn render_preview(&self, plan: &CollationPlan, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let ws = self.workspace.upgrade();
        if plan.chapters.is_empty() {
            return v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .p_6()
                .gap_1()
                .child(div().text_sm().font_semibold().child("No included documents"))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Check at least one folder or document on the left to include it in the draft."),
                )
                .into_any_element();
        }

        let mut rows: Vec<AnyElement> = Vec::new();
        let mut shown_divisions: Vec<Slug> = Vec::new();

        for chapter in &plan.chapters {
            for (div_id, div_title, lvl) in &chapter.divisions {
                if !shown_divisions.contains(div_id) {
                    shown_divisions.push(div_id.clone());
                    let pad = px(f32::lossy_from(usize::from(lvl.saturating_sub(1))) * 12.);
                    rows.push(
                        div()
                            .pl(pad)
                            .pt_2()
                            .pb_0p5()
                            .text_xs()
                            .font_semibold()
                            .text_color(theme.primary)
                            .child(div_title.to_uppercase())
                            .into_any_element(),
                    );
                }
            }
            let pad = px(f32::lossy_from(chapter.divisions.len()) * 12.);
            let heading = match (chapter.numbered, chapter.print_title) {
                (Some(n), true) => format!("{n}. {}", chapter.title),
                (None, true) => chapter.title.clone(),
                (_, false) => "(Untitled prose run)".into(),
            };
            let chapter_words: usize = ws.as_ref().map_or(0, |ws| {
                let project = ws.read(cx).project();
                chapter.scenes.iter().map(|s| project.document_word_count(&s.id)).sum()
            });
            rows.push(
                h_flex()
                    .pl(pad)
                    .pt_1()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().min_w_0().text_sm().font_medium().truncate().child(heading))
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(format_words(chapter_words)),
                    )
                    .into_any_element(),
            );
            for (ix, scene) in chapter.scenes.iter().enumerate() {
                let title = ws
                    .as_ref()
                    .and_then(|ws| ws.read(cx).project().document(&scene.id).map(|s| s.meta().title.clone()))
                    .unwrap_or_else(|| scene.id.to_string());
                let join = if scene.continue_prev {
                    "continues seamlessly"
                } else if ix > 0 {
                    "scene break"
                } else {
                    ""
                };
                rows.push(
                    h_flex()
                        .pl(pad + px(14.))
                        .py_0p5()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .truncate()
                                .child(title),
                        )
                        .when(!join.is_empty(), |row| {
                            row.child(div().flex_none().text_xs().text_color(theme.muted_foreground).child(join))
                        })
                        .into_any_element(),
                );
            }
        }

        v_flex()
            .id("collate-preview-scroll")
            .track_scroll(&self.preview_scroll)
            .flex_1()
            .overflow_y_scrollbar()
            .px_3()
            .pb_3()
            .gap_0p5()
            .children(rows)
            .into_any_element()
    }
}
