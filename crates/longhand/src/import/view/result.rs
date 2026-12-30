//! The split view's right side: totals, warnings, then chapters and scenes.

use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::levels::plural;
use longhand_core::text::first_words;

use super::{FIRST_WORDS, RESULT_WIDTH};
use crate::import::{chapter_words, heading, part_rows, totals, warning_list};
use crate::workspace::format_count;

/// The result, as a column to center in the view's scrolling area.
pub(super) fn column(view: &super::ImportView, cx: &App) -> Div {
    let (name, plan, levels) = (&view.name, &view.plan, &view.levels);
    let destination = if view.new_project {
        "These chapters will start a new project.".to_owned()
    } else if let Some(title) = &view.destination {
        format!("Add to {title}")
    } else {
        format!("Added after the project's last {}.", levels.chapter_level().lower())
    };
    let theme = cx.theme();
    let (fg, muted, border) = (theme.foreground, theme.muted_foreground, theme.border);
    let words = |n: usize| if n == 1 { "1 word".to_owned() } else { format!("{} words", format_count(n)) };
    let chapters = plan.chapters.iter().enumerate().map(|(ix, chapter)| {
        let scenes = chapter.scenes.iter().map(|scene| {
            let count = longhand_core::text::word_count(&scene.prose);
            v_flex()
                .when(!plan.flat, |row| row.pl(px(36.)))
                .py_1()
                .child(
                    h_flex()
                        .gap_3()
                        .text_sm()
                        .child(div().flex_1().min_w_0().truncate().text_color(fg).child(scene.title.clone()))
                        .child(div().flex_none().text_color(muted).child(words(count))),
                )
                .child(div().text_xs().text_color(muted).truncate().child(first_words(&scene.prose, FIRST_WORDS)))
        });
        let scene_count = match chapter.scenes.len() {
            1 => "1 scene".to_owned(),
            n => format!("{n} scenes"),
        };
        v_flex()
            .pb_2()
            .border_b_1()
            .border_color(border)
            .children(part_rows(plan, ix, levels, cx))
            .when(!plan.flat, |row| {
                row.child(
                    h_flex()
                        .items_start()
                        .gap_3()
                        .pt_2()
                        .pb_1()
                        .child(
                            div()
                                .w(px(24.))
                                .flex_none()
                                .text_right()
                                .text_sm()
                                .text_color(muted)
                                .child(format!("{}", ix + 1)),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().font_semibold().text_color(fg).child(chapter.title.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(format!("{scene_count} · {}", words(chapter_words(chapter)))),
                                ),
                        ),
                )
            })
            .children(scenes)
    });
    let empty = plan.chapters.is_empty().then(|| {
        div()
            .pt_2()
            .text_sm()
            .text_color(muted)
            .child("Nothing to import: the manuscript has no text these rules can split.")
    });
    v_flex()
        .w_full()
        .max_w(px(RESULT_WIDTH))
        .px_6()
        .pt_4()
        .pb_8()
        .gap_4()
        .child(
            v_flex()
                .gap_1()
                .child(div().text_xs().text_color(muted).child("IMPORT"))
                .child(div().text_xl().font_semibold().text_color(fg).child(name.to_owned()))
                .child(div().debug_selector(|| "import-totals".into()).text_color(fg).child(totals(plan, levels)))
                .child(div().text_xs().text_color(muted).child(destination)),
        )
        .when(!plan.warnings.is_empty(), |this| {
            this.child(
                v_flex()
                    .debug_selector(|| "import-warnings".into())
                    .gap_1()
                    .child(heading(&format!("Warnings ({})", plan.warnings.len()), cx))
                    .children(warning_list(plan, cx))
                    .child(div().text_xs().text_color(muted).child("The original file stays unchanged.")),
            )
        })
        .child(
            v_flex()
                .child(heading(
                    &if plan.flat { "Documents".to_owned() } else { plural(&levels.chapter_level().name) },
                    cx,
                ))
                .children(chapters)
                .children(empty),
        )
}
