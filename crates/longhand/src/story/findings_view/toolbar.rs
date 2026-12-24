//! The Findings view's header: `+ New finding` and the filters (status,
//! kind, check, the open scene).

use std::collections::BTreeMap;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::finding::FindingKind;

use super::model::StatusFilter;
use super::{CycleStatus, FilterKind, FindingsView, ToggleInScene};
use crate::binder::StoryView;
use crate::story::toolbar::{ChipColors, Controls, chip, header, new_button};

impl FindingsView {
    pub(super) fn render_toolbar(&self, _window: &Window, cx: &mut Context<Self>) -> AnyElement {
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
        let view = cx.entity().downgrade();
        let current_kind = self.filter.kind;
        let all_open = self.rows.iter().filter(|r| r.status.is_open()).count();
        let kind_counts: Vec<(FindingKind, usize)> = FindingKind::ALL
            .into_iter()
            .map(|k| (k, self.rows.iter().filter(|r| r.status.is_open() && r.kind == k).count()))
            .collect();
        let kind = div().debug_selector(|| "findings-kind".into()).flex_none().child(
            Button::new("findings-kind")
                .xsmall()
                .outline()
                .dropdown_caret(true)
                .label(self.filter.kind.map_or("All kinds", FindingKind::label))
                .tooltip(crate::keys::tooltip("Show findings of one kind", &FilterKind, cx))
                .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                    let v = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("All kinds ({all_open} open)"))
                            .checked(current_kind.is_none())
                            .on_click(move |_, _, cx| {
                                v.update(cx, |this, cx| this.set_kind(None, cx)).ok();
                            }),
                    );
                    menu = menu.separator();
                    for &(kind, n) in &kind_counts {
                        let v = view.clone();
                        menu = menu.item(
                            PopupMenuItem::new(format!("{} ({n})", kind.label()))
                                .checked(current_kind == Some(kind))
                                .on_click(move |_, _, cx| {
                                    v.update(cx, |this, cx| this.set_kind(Some(kind), cx)).ok();
                                }),
                        );
                    }
                    menu
                }),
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
        .when(self.scene.is_some(), |chip| {
            chip.on_click(cx.listener(|this, _, window, cx| {
                this.focus.focus(window, cx);
                this.toggle_in_scene(cx);
            }))
        });
        let mut controls = Controls::default().segmented("Show", status, chips).control(kind);
        if self.filter.check.is_some() || self.rows.iter().any(|row| row.check.is_some()) {
            let checks: BTreeMap<_, _> = self.rows.iter().filter_map(|row| row.check.clone()).collect();
            let current_check = self.filter.check.clone();
            let check_label = current_check
                .as_ref()
                .and_then(|id| checks.get(id).cloned())
                .or_else(|| current_check.as_ref().map(ToString::to_string))
                .unwrap_or_else(|| "All checks".to_owned());
            let checks: Vec<_> = checks.into_iter().collect();
            let view = cx.entity().downgrade();
            controls = controls.control(
                Button::new("findings-check")
                    .xsmall()
                    .outline()
                    .dropdown_caret(true)
                    .label(check_label)
                    .tooltip("Filter by editorial check")
                    .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                        let v = view.clone();
                        menu = menu.item(
                            PopupMenuItem::new("All checks")
                                .checked(current_check.is_none())
                                .on_click(move |_, _, cx| {
                                    v.update(cx, |this, cx| this.set_check(None, cx)).ok();
                                }),
                        );
                        if !checks.is_empty() {
                            menu = menu.separator();
                        }
                        for (id, name) in &checks {
                            let v = view.clone();
                            let id_clone = id.clone();
                            menu = menu.item(
                                PopupMenuItem::new(name.clone())
                                    .checked(current_check.as_ref() == Some(id))
                                    .on_click(move |_, _, cx| {
                                        v.update(cx, |this, cx| this.set_check(Some(id_clone.clone()), cx)).ok();
                                    }),
                            );
                        }
                        menu
                    }),
            );
        }
        header(cx)
            .child(new_button(StoryView::Findings, &self.focus, cx))
            .child(controls.control(in_scene))
            .into_any_element()
    }
}

fn ix(status: StatusFilter) -> usize {
    StatusFilter::ALL.iter().position(|s| *s == status).unwrap_or(0)
}
