//! The word count and manuscript controls in a pane title bar.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Pane, Workspace};
use crate::manuscript::{ManuscriptDoc, cards::words};
use crate::workspace::{Doc, reading_mode::ReadingMode};

impl Workspace {
    pub(super) fn prose_header(
        &self,
        pane: &Pane,
        side: &'static str,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let (count, child) = match &pane.open.as_ref()?.doc {
            Doc::Scene(editor) => {
                let count = editor.read(cx).words();
                (count, None)
            }
            Doc::Manuscript(ManuscriptDoc::Reading(view)) => {
                let count = view.read(cx).words();
                let child = view.read(cx).header_child();
                (count, child)
            }
            Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Research(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Issues(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Import(_)
            | Doc::Manuscript(
                ManuscriptDoc::Corkboard(_) | ManuscriptDoc::Outline(_) | ManuscriptDoc::Threads(_),
            ) => {
                return None;
            }
        };
        let theme = cx.theme();
        let show_count = cx
            .try_global::<crate::config::Config>()
            .is_none_or(|config| config.editor.pane_word_count);
        Some(
            h_flex()
                .flex_none()
                .gap_1()
                .when(show_count, |row| {
                    row.child(
                        div()
                            .debug_selector(move || format!("pane-words-{side}"))
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(words(count)),
                    )
                })
                .when_some(child, |row, (level, name)| {
                    let label = format!("New {name}");
                    row.child(
                        Button::new("reading-header-new")
                            .debug_selector(|| "reading-header-new".into())
                            .xsmall()
                            .outline()
                            .icon(IconName::Plus)
                            .tooltip(label.clone())
                            .when(width >= px(430.), |button| button.label(label))
                            .on_click(cx.listener(move |ws, _, window, cx| {
                                ws.new_child_from_reader(&level, window, cx);
                            })),
                    )
                })
                .child(
                    Button::new("reading-mode")
                        .debug_selector(|| "open-reading-mode".into())
                        .xsmall()
                        .ghost()
                        .icon(IconName::Glasses)
                        .tooltip(crate::keys::tooltip("Reading mode", &ReadingMode, cx))
                        .on_click(cx.listener(|ws, _, window, cx| {
                            ws.on_reading_mode(&ReadingMode, window, cx)
                        })),
                ),
        )
    }
}
