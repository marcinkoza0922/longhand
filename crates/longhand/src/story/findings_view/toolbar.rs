//! The Findings view's header: the view dropdown and the filters (status,
//! kind, the open scene) with their keys.

use gpui_kit::component::button::Button;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::Sizable as _;
use gpui_kit::*;
use longhand_core::finding::FindingKind;

use super::model::StatusFilter;
use super::{CONTEXT, CycleStatus, FilterKind, FindingsView, ToggleInScene};
use crate::binder::StoryView;
use crate::view_switcher::view_title;
use crate::story::toolbar::{ChipColors, chip, header, new_button, Controls};

impl FindingsView {
    pub(super) fn render_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let chips = ChipColors::of(cx);
        let shown = self.filter.status;
        let status: Vec<AnyElement> = (StatusFilter::ALL.into_iter())
            .map(|status| {
                chip(("findings-status", ix(status)), status.label(), status == shown, true, chips)
                    .debug_selector(move || format!("findings-status-{}", status.key()))
                    .tooltip(crate::keys::tip(crate::keys::tooltip(status.tooltip(), &CycleStatus, cx)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus.focus(window, cx);
                        this.set_status(status, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        let kind = div().debug_selector(|| "findings-kind".into()).flex_none().child(
            Button::new("findings-kind")
                .xsmall()
                .outline()
                .dropdown_caret(true)
                .label(self.filter.kind.map_or("All kinds", FindingKind::label))
                .tooltip(crate::keys::tooltip("Show findings of one kind", &FilterKind, cx))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.pick_kind(window, cx);
                })),
        );
        let tip = match &self.scene {
            Some((_, title)) => format!("Only findings with a passage in “{title}”, the scene open last"),
            None => "Open a scene first, then this shows the findings with a passage in it".to_owned(),
        };
        let in_scene = chip(
            "findings-in-scene",
            "In the open scene",
            self.filter.scene.is_some(),
            self.scene.is_some(),
            chips,
        )
        .flex_none()
        .debug_selector(|| "findings-in-scene".into())
        .border_1()
        .border_color(chips.border)
        .tooltip(crate::keys::tip(crate::keys::tooltip(&tip, &ToggleInScene, cx)))
        .on_click(cx.listener(|this, _, window, cx| {
            this.focus.focus(window, cx);
            this.toggle_in_scene(cx);
        }));
        let mut controls = Controls::default()
            .segmented("Show", Kbd::binding_for_action(&CycleStatus, Some(CONTEXT), window), status, chips)
            .control(kind);
        if self.filter.check.is_some() || self.rows.iter().any(|row| row.check.is_some()) {
            controls = controls.control(
                Button::new("findings-check").xsmall().outline().dropdown_caret(true)
                    .label(self.filter.check.as_ref().map_or_else(|| "All checks".to_owned(), ToString::to_string))
                    .tooltip("Filter by editorial check")
                    .on_click(cx.listener(|this, _, window, cx| this.pick_check(window, cx)))
            );
        }
        header(cx)
            .child(view_title(self.switcher.as_ref(), StoryView::Findings))
            .child(new_button(StoryView::Findings, &self.focus, cx))
            .child(controls.control(in_scene))
            .into_any_element()
    }
}

fn ix(status: StatusFilter) -> usize {
    StatusFilter::ALL.iter().position(|s| *s == status).unwrap_or(0)
}
