//! Group, subjects (`About`), and compound-fact hint sections of a Fact sheet.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::fact_groups::compound_fact_hint;
use longhand_core::story::{FactObject, SpanAnchor, render_third_person};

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

    pub(super) fn reset_auto_statement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rendered = self.fact().and_then(|f| f.record.structure.as_ref()).map(|structure| {
            render_third_person(structure, &self.lookup.predicates, |id| {
                self.lookup.get(Target::Entity, id.as_str()).map_or_else(|| id.to_string(), |n| n.name.clone())
            })
        });
        let Some(text) = rendered else { return };
        self.modify(cx, |form| {
            if let Form::Fact(f) = form
                && let Some(structure) = &mut f.record.structure
            {
                structure.custom_statement = false;
                f.record.statement = text.clone();
            }
        });
        self.title.update(cx, |input, cx| input.set_value(text, window, cx));
    }

    pub(super) fn clear_fact_valid_span(&mut self, cx: &mut Context<Self>) {
        self.modify(cx, |form| {
            if let Form::Fact(f) = form {
                f.record.valid = None;
            }
        });
    }

    pub(super) fn render_structure_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let form = self.fact()?;
        let structure = form.record.structure.as_ref()?;
        let theme = cx.theme();
        let (muted, border, secondary, danger) = (theme.muted_foreground, theme.border, theme.secondary, theme.danger);
        let (subj_name, subj_found) = self.lookup.label(Target::Entity, structure.subject.as_str());
        let subj_id = structure.subject.clone();
        let pred_label = self
            .lookup
            .predicates
            .get(&structure.predicate)
            .map_or_else(|| structure.predicate.to_string(), |p| p.label.clone());

        let obj_el: AnyElement = match &structure.object {
            FactObject::Entity(obj_id) => {
                let (name, found) = self.lookup.label(Target::Entity, obj_id.as_str());
                let oid = obj_id.clone();
                Button::new("fact-struct-obj")
                    .ghost()
                    .xsmall()
                    .label(name)
                    .when(!found, |b| b.text_color(danger))
                    .tooltip("Open entry")
                    .on_click(cx.listener(move |this, _, _, cx| this.open(Target::Entity, &oid, cx)))
                    .into_any_element()
            }
            FactObject::Text(text) => div().px_1p5().text_xs().font_medium().child(text.clone()).into_any_element(),
        };

        Some(
            form_row("Structure", cx)
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .flex_wrap()
                        .items_center()
                        .gap_1p5()
                        .px_2()
                        .py_1()
                        .rounded(px(4.))
                        .border_1()
                        .border_color(border)
                        .bg(secondary.opacity(0.25))
                        .child(
                            Button::new("fact-struct-subj")
                                .ghost()
                                .xsmall()
                                .label(subj_name)
                                .when(!subj_found, |b| b.text_color(danger))
                                .tooltip("Open entry")
                                .on_click(cx.listener(move |this, _, _, cx| this.open(Target::Entity, &subj_id, cx))),
                        )
                        .child(div().text_xs().text_color(muted).child("→"))
                        .child(div().text_xs().font_medium().text_color(muted).child(pred_label))
                        .child(div().text_xs().text_color(muted).child("→"))
                        .child(obj_el)
                        .when_some(structure.qualifier.clone(), |el, q| {
                            el.child(
                                div()
                                    .px_1p5()
                                    .rounded(px(3.))
                                    .bg(secondary.opacity(0.6))
                                    .text_size(px(10.))
                                    .text_color(muted)
                                    .child(q),
                            )
                        })
                        .when(structure.custom_statement, |el| {
                            el.child(div().flex_1()).child(
                                Button::new("fact-struct-reset-phrase")
                                    .ghost()
                                    .xsmall()
                                    .label("Auto-phrase")
                                    .tooltip("Restore automatic phrasing from live entry names")
                                    .on_click(cx.listener(|this, _, window, cx| this.reset_auto_statement(window, cx))),
                            )
                        }),
                )
                .into_any_element(),
        )
    }

    pub(super) fn render_valid_span_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let form = self.fact()?;
        let valid = form.record.valid.as_ref().filter(|v| !v.is_empty())?;
        let theme = cx.theme();
        let format_anchor = |anchor: &SpanAnchor| -> String {
            match anchor {
                SpanAnchor::Start => "the start".into(),
                SpanAnchor::Scene(id) => self.lookup.label(Target::Scene, id.as_str()).0,
                SpanAnchor::Event(id) => self.lookup.label(Target::Event, id.as_str()).0,
                SpanAnchor::Date { at, calendar } => match calendar {
                    Some(cal) => format!("{at} ({cal})"),
                    None => at.clone(),
                },
            }
        };
        let label = match (&valid.from, &valid.until) {
            (Some(f), Some(u)) => format!("From {} until {}", format_anchor(f), format_anchor(u)),
            (Some(f), None) => format!("From {}", format_anchor(f)),
            (None, Some(u)) => format!("Until {}", format_anchor(u)),
            (None, None) => return None,
        };
        Some(
            form_row("Active during", cx)
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_xs().text_color(theme.muted_foreground).child(label))
                        .child(
                            Button::new("fact-valid-clear")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .tooltip("Remove active span (always true)")
                                .on_click(cx.listener(|this, _, _, cx| this.clear_fact_valid_span(cx))),
                        ),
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
