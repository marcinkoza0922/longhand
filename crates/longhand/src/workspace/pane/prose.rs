//! The word count, reading position and manuscript controls in a pane title bar.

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
        let compact = width < px(575.);
        let (count, bar, child) = match &pane.open.as_ref()?.doc {
            Doc::Scene(editor) => {
                let editor = editor.clone();
                let count = editor.read(cx).words();
                let bar = position_bar(side, compact, move |cx| editor.read(cx).scroll_progress(cx), cx);
                (count, bar, None)
            }
            Doc::Manuscript(ManuscriptDoc::Reading(view)) => {
                let view = view.clone();
                let count = view.read(cx).words();
                let child = view.read(cx).header_child();
                let bar = position_bar(side, compact, move |cx| view.read(cx).progress(), cx);
                (count, bar, child)
            }
            Doc::Entity(_) | Doc::Note(_) | Doc::Research(_) | Doc::Timeline(_)
            | Doc::Knowledge(_) | Doc::Issues(_) | Doc::Record(_) | Doc::Calendar(_)
            | Doc::Manual(_) | Doc::History(_) | Doc::Progress(_) | Doc::Import(_)
            | Doc::Manuscript(ManuscriptDoc::Corkboard(_) | ManuscriptDoc::Outline(_) | ManuscriptDoc::Threads(_)) => {
                return None;
            }
        };
        let theme = cx.theme();
        Some(
            h_flex()
                .flex_none()
                .gap_1()
                .child(
                    div()
                        .debug_selector(move || format!("pane-words-{side}"))
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(words(count)),
                )
                .child(bar)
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
                        .on_click(cx.listener(|ws, _, window, cx| ws.on_reading_mode(&ReadingMode, window, cx))),
                ),
        )
    }
}

/// Read the scroll extent after both the header and the text have been laid out.
fn position_bar(
    side: &'static str,
    compact: bool,
    progress: impl Fn(&App) -> Option<f32> + Clone + 'static,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let color = theme.primary;
    let tip = progress.clone();
    div()
        .id("pane-progress")
        .debug_selector(move || format!("pane-progress-{side}"))
        .w(if compact { px(32.) } else { px(64.) })
        .h(px(4.))
        .bg(theme.border)
        .tooltip(move |window, cx| {
            let percent = tip(cx).unwrap_or(1.) * 100.;
            crate::keys::tip(format!("Reading position · {percent:.0}%"))(window, cx)
        })
        .child(canvas(
            |_, _, _| (),
            move |mut bounds, (), window, cx| {
                bounds.size.width *= progress(cx).unwrap_or(1.);
                window.paint_quad(fill(bounds, color));
            },
        ).size_full())
}
