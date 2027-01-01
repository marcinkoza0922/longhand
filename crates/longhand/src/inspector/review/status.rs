//! Document review status and navigation controls.

use crate::progress::revision::{FinishSceneReview, NextSceneReview, ReopenSceneReview};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::stats::revision::ReviewState;

pub(super) fn document_status(state: ReviewState, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (label, icon, color) = match state {
        ReviewState::Pending => ("Pending", IconName::Circle, theme.muted_foreground),
        ReviewState::Reviewed => ("Reviewed", IconName::Check, theme.success),
        ReviewState::Changed => ("Changed since review", IconName::Clock, theme.warning),
    };
    let controls = h_flex()
        .flex_wrap()
        .gap_1()
        .when(state != ReviewState::Reviewed, |row| {
            row.child(
                Button::new("scene-reviewed")
                    .small()
                    .outline()
                    .label("Mark scene reviewed")
                    .on_click(|_, window, cx| {
                        window.dispatch_action(FinishSceneReview.boxed_clone(), cx)
                    }),
            )
        })
        .when(state != ReviewState::Pending, |row| {
            row.child(
                Button::new("scene-reopen")
                    .small()
                    .ghost()
                    .label("Reopen review")
                    .tooltip(crate::keys::tooltip(
                        "Reopen scene review",
                        &ReopenSceneReview,
                        cx,
                    ))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(ReopenSceneReview.boxed_clone(), cx)
                    }),
            )
        })
        .child(
            Button::new("scene-next-review")
                .small()
                .ghost()
                .label("Next scene")
                .child(Icon::new(IconName::ArrowRight).xsmall())
                .tooltip(crate::keys::tooltip(
                    "Next scene to review",
                    &NextSceneReview,
                    cx,
                ))
                .on_click(|_, window, cx| {
                    window.dispatch_action(NextSceneReview.boxed_clone(), cx)
                }),
        );
    v_flex()
        .flex_none()
        .gap_1()
        .items_start()
        .child(
            h_flex()
                .gap_1()
                .rounded_full()
                .px_2()
                .py_0p5()
                .bg(color.opacity(0.12))
                .child(Icon::new(icon).xsmall().text_color(color))
                .child(div().text_xs().text_color(theme.foreground).child(label)),
        )
        .child(controls)
        .into_any_element()
}
