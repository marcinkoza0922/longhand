//! The sheet's header: the record's title, kind, id, file and provenance,
//! and, if it's stale, the scenes that changed and **Mark up to date**.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::RecordRef;
use longhand_core::story::stale::StaleReason;

use super::{RecordSheet, Target};
use crate::sheet::provenance_badge;
use crate::story::StoryEvent;

impl RecordSheet {
    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let record = self.record_now();
        let kind = record.kind();
        let path = format!("{}/{}.toml", kind.dir(), self.id());
        v_flex()
            .gap_1()
            .child(
                Input::new(&self.title)
                    .appearance(false)
                    .bordered(false)
                    .p_0()
                    .h_auto()
                    .text_2xl()
                    .line_height(relative(1.4))
                    .font_semibold(),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_x_2()
                    .gap_y_1()
                    .text_xs()
                    .text_color(muted)
                    .child(div().text_color(theme.foreground).child(kind.label()))
                    .child(div().max_w_full().truncate().child(self.id().to_string()))
                    .child(
                        div()
                            .id("record-file")
                            .debug_selector(|| "record-file".into())
                            .max_w_full()
                            .truncate()
                            .tooltip(crate::keys::tip(path.clone()))
                            .child(path),
                    )
                    .child(provenance_badge(self.provenance(), cx).debug_selector(|| "record-provenance".into())),
            )
            .when(!self.lookup.stale.is_empty(), |this| this.child(self.render_stale(cx)))
    }

    /// The scenes that changed since the record was based on them, and
    /// Mark up to date.
    fn render_stale(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (warning, muted) = (theme.warning, theme.muted_foreground);
        let scenes = self.lookup.stale.iter().enumerate().map(|(n, (scene, title, reason))| {
            let what = match reason {
                StaleReason::Changed => "changed",
                StaleReason::Missing => "deleted",
            };
            let open = scene.clone();
            h_flex()
                .gap_1()
                .child(
                    Button::new(("stale-scene", n))
                        .ghost()
                        .xsmall()
                        .label(title.clone())
                        .disabled(*reason == StaleReason::Missing)
                        .tooltip(if *reason == StaleReason::Missing { "The scene is gone from the novel" } else { "Open the scene" })
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open(Target::Scene, &open, cx))),
                )
                .child(div().text_color(muted).child(what))
        });
        h_flex()
            .mt_1()
            .px_2()
            .py_1()
            .gap_2()
            .flex_wrap()
            .rounded(px(4.))
            .border_1()
            .border_color(warning)
            .bg(warning.opacity(0.08))
            .text_xs()
            .child(div().font_semibold().text_color(warning).child("Stale: based on scenes that changed"))
            .children(scenes)
            .child(div().flex_1())
            .when(matches!(self.record_ref(), RecordRef::Fact(_)), |bar| {
                bar.child(
                    Button::new("review-fact")
                        .small()
                        .outline()
                        .label("Review changes")
                        .on_click(cx.listener(|this, _, _, cx| cx.emit(StoryEvent::ReviewFact(this.id().clone())))),
                )
            })
            .child(
                Button::new("mark-up-to-date")
                    .small()
                    .outline()
                    .icon(IconName::Check)
                    .label("Mark up to date")
                    .tooltip("It has been checked against these scenes")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.mark_up_to_date(cx))),
            )
    }
}
