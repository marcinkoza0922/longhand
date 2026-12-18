//! Group, subjects (`About`), and compound-fact hint sections of a Fact sheet.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::fact_groups::compound_fact_hint;

use super::super::{Form, RecordSheet, Target};
use crate::sheet::form_row;
use crate::story::StoryEvent;

impl RecordSheet {
    pub(super) fn set_fact_group(&mut self, group: Option<Slug>, cx: &mut Context<Self>) {
        self.modify(cx, |form| {
            if let Form::Fact(f) = form {
                f.record.group = group;
            }
        });
    }

    pub(super) fn add_fact_subject(&mut self, entity: Slug, cx: &mut Context<Self>) {
        self.modify(cx, |form| {
            if let Form::Fact(f) = form
                && !f.record.subjects.contains(&entity)
            {
                f.record.subjects.push(entity);
            }
        });
    }

    pub(super) fn remove_fact_subject(&mut self, entity: &Slug, cx: &mut Context<Self>) {
        self.modify(cx, |form| {
            if let Form::Fact(f) = form {
                f.record.subjects.retain(|s| s != entity);
            }
        });
    }

    pub(super) fn dismiss_split_hint(&mut self, cx: &mut Context<Self>) {
        if let Form::Fact(f) = &mut self.form {
            f.dismissed_split_hint = true;
            cx.notify();
        }
    }

    pub(super) fn render_split_hint(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let form = self.fact()?;
        if form.dismissed_split_hint {
            return None;
        }
        let hint = compound_fact_hint(&form.record.statement)?;
        let theme = cx.theme();
        let fact_id = form.record.id.clone();
        Some(
            h_flex()
                .debug_selector(|| "fact-split-hint".into())
                .items_center()
                .gap_2()
                .px_2p5()
                .py_1p5()
                .rounded(px(4.))
                .bg(theme.warning.opacity(0.08))
                .border_1()
                .border_color(theme.warning.opacity(0.28))
                .text_xs()
                .child(div().flex_1().min_w_0().text_color(theme.muted_foreground).child(hint))
                .child(
                    Button::new("fact-split-into-group")
                        .outline()
                        .xsmall()
                        .label("Split into fact group…")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(StoryEvent::SplitFactIntoGroup(fact_id.clone()));
                        })),
                )
                .child(
                    Button::new("fact-split-dismiss")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .tooltip("Dismiss")
                        .on_click(cx.listener(|this, _, _, cx| this.dismiss_split_hint(cx))),
                )
                .into_any_element(),
        )
    }

    pub(super) fn render_group_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(form) = self.fact() else { return div().into_any_element() };
        let theme = cx.theme();
        let (group_label, is_none, found) = match &form.record.group {
            None => ("None".to_owned(), true, true),
            Some(gid) => match self.lookup.fact_groups.iter().find(|g| &g.id == gid) {
                Some(g) => (g.name.clone(), false, true),
                None => (format!("{gid} (missing)"), false, false),
            },
        };
        form_row("Group", cx)
            .child(
                Button::new("fact-group-pick")
                    .debug_selector(|| "fact-group-pick".into())
                    .outline()
                    .small()
                    .label(group_label)
                    .when(is_none, |b| b.text_color(theme.muted_foreground))
                    .when(!found, |b| b.text_color(theme.danger))
                    .tooltip("Move this fact to a fact group")
                    .on_click(cx.listener(|this, _, window, cx| this.pick_group(window, cx))),
            )
            .into_any_element()
    }

    pub(super) fn render_subjects_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(form) = self.fact() else { return div().into_any_element() };
        let theme = cx.theme();
        let (border, danger, secondary) = (theme.border, theme.danger, theme.secondary);
        let chips = form.record.subjects.iter().enumerate().map(|(ix, sid)| {
            let (name, found) = self.lookup.label(Target::Entity, sid.as_str());
            let open_id = sid.clone();
            let remove_id = sid.clone();
            h_flex()
                .items_center()
                .gap_0p5()
                .pl_1p5()
                .pr_0p5()
                .rounded(px(4.))
                .bg(secondary.opacity(0.5))
                .border_1()
                .border_color(border.opacity(0.6))
                .child(
                    Button::new(("fact-subject-open", ix))
                        .ghost()
                        .xsmall()
                        .label(name)
                        .when(!found, |b| b.text_color(danger))
                        .tooltip("Open entry")
                        .on_click(cx.listener(move |this, _, _, cx| this.open(Target::Entity, &open_id, cx))),
                )
                .child(
                    Button::new(("fact-subject-remove", ix))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .tooltip("Remove")
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_fact_subject(&remove_id, cx))),
                )
        });
        form_row("About", cx)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .children(chips)
                    .child(
                        Button::new("fact-subject-add")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .label("Add entry…")
                            .tooltip("Link a Codex entry this fact is about")
                            .on_click(cx.listener(|this, _, window, cx| this.pick_subject(window, cx))),
                    ),
            )
            .into_any_element()
    }
}
