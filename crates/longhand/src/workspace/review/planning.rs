//! Review related suggestions together while deciding separately on fields, answers and views.

use super::Workspace;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Disableable as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::record_suggestion::{RecordSuggestion, Target};

struct Selection {
    workspace: WeakEntity<Workspace>,
    rows: Vec<(RecordSuggestion, bool)>,
    initial: RecordSuggestion,
}

#[derive(Clone, Copy)]
enum Related {
    Task,
    Book,
    Item,
    Field,
    None,
}

fn matches_plan(p: &RecordSuggestion, other: &RecordSuggestion, by: Related) -> bool {
    let key = |p: &RecordSuggestion| match &p.target {
        Target::Field { target, key } | Target::FieldValue { target, key, .. } => Some((target.clone(), key.clone())),
        Target::View(_)
        | Target::Entity(_)
        | Target::DeleteTravel(_) | Target::EntityType(_)
        | Target::Event(_)
        | Target::Fact(_)
        | Target::Thread(_) => None,
    };
    match by {
        Related::Task => p.author == other.author && p.task == other.task,
        Related::Book => p.review_data().ok().and_then(|d| d.book) == other.review_data().ok().and_then(|d| d.book),
        Related::Item => matches!((&p.target,&other.target),
            (Target::FieldValue{target:t,item:a,..},Target::FieldValue{target:u,item:b,..}) if t==u && a==b),
        Related::Field => key(p).is_some() && key(p) == key(other),
        Related::None => false,
    }
}

impl Workspace {
    pub(super) fn plan_selection(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Ok(initial) = self.project.open_record_suggestion(id) else { return self.review_changed(cx) };
        let workspace = cx.entity().downgrade();
        let rows = self
            .project
            .open_record_suggestions()
            .0
            .into_iter()
            .filter(RecordSuggestion::planning)
            .map(|p| {
                let selected = p.id == id;
                (p, selected)
            })
            .collect();
        let selection = cx.new(|_| Selection { workspace, rows, initial });
        w.open_dialog(cx, move |dialog, w, _| {
            let size = w.viewport_size();
            dialog
                .title("Review planning changes")
                .w((size.width - px(60.)).min(px(840.)))
                .child(div().h(size.height * 0.6).child(selection.clone()))
        });
    }

    pub(super) fn decide_plans(&mut self, plans: &[RecordSuggestion], accept: bool, cx: &mut Context<Self>) {
        if let Err(e) = self.save_both(cx) {
            return self.report(e.into(), cx);
        }
        if accept && let Err(e) = self.project.validate_planning(plans) {
            self.review_changed(cx);
            return self.report_error(e, cx);
        }
        if !self.commit_first("The planning changes are still pending", cx) {
            return;
        }
        let result = if accept {
            self.project.accept_planning(plans)
        } else {
            plans.iter().try_for_each(|p| {
                if self.project.open_record_suggestion(&p.id)? != *p {
                    return Err(longhand_core::Error::Invalid("Suggestion changed. Refresh Issues.".into()));
                }
                self.project.reject_record_suggestion(&p.id)
            })
        };
        self.inspector_dirty = true;
        self.review_changed(cx);
        self.refresh_planning(cx);
        self.refresh_datasets(cx);
        self.search_changed(cx);
        self.schedule_commit(cx);
        match result {
            Ok(()) => self.notice = None,
            Err(e) => self.report_error(e, cx),
        }
    }
}

impl Selection {
    fn decide(&self, accept: bool, w: &mut Window, cx: &mut Context<Self>) {
        let plans = self.rows.iter().filter(|(_, yes)| *yes).map(|(p, _)| p.clone()).collect::<Vec<_>>();
        w.close_dialog(cx);
        self.workspace.update(cx, |ws, cx| ws.decide_plans(&plans, accept, cx)).ok(); // Closed.
    }
}

impl Render for Selection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut header = h_flex().gap_2().flex_wrap().child("Select same");
        for (i, (label, by)) in [
            ("Task", Related::Task),
            ("Book", Related::Book),
            ("Field", Related::Field),
            ("Item", Related::Item),
            ("Clear", Related::None),
        ]
        .into_iter()
        .enumerate()
        {
            header = header.child(Button::new(("related", i)).small().outline().label(label).on_click(cx.listener(
                move |s, _, _, cx| {
                    for (p, yes) in &mut s.rows {
                        *yes = matches_plan(&s.initial, p, by);
                    }
                    cx.notify();
                },
            )));
        }
        let mut list = v_flex().flex_1().min_h_0().gap_2().pr_3();
        let mut count = 0;
        for (i, (p, selected)) in self.rows.iter().enumerate() {
            count += usize::from(*selected);
            let old = if p.base.is_empty() { "Unanswered" } else { &p.base };
            let target = match &p.target {
                Target::Field { target, key } => format!("Field · {target} · {key}"),
                Target::FieldValue { item, key, .. } => format!("{item} · {key}"),
                Target::View(id) => format!("View · {id}"),
                Target::Entity(_) | Target::DeleteTravel(_) | Target::EntityType(_) | Target::Event(_) | Target::Fact(_) | Target::Thread(_) => {
                    continue;
                }
            };
            let title = format!("{} · {} · {target} · {}", p.author, p.task.as_deref().unwrap_or("No task"), p.id);
            list = list.child(
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new(("select-plan", i))
                                    .small()
                                    .outline()
                                    .label(if *selected { "✓" } else { "+" })
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        if let Some((_, yes)) = s.rows.get_mut(i) {
                                            *yes = !*yes;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(div().flex_1().child(title)),
                    )
                    .child(div().text_xs().child(format!("{old} → {}\n{}", p.proposed, p.explanation()))),
            );
        }
        v_flex()
            .size_full()
            .gap_2()
            .text_sm()
            .child(header)
            .child(list.overflow_y_scrollbar().id("plan-rows"))
            .child("Include required field definitions. Unselected rows stay pending.")
            .child(
                h_flex()
                    .gap_2()
                    .child(format!("{count} selected"))
                    .child(div().flex_1())
                    .child(
                        Button::new("plans-reject")
                            .outline()
                            .label("Reject selected")
                            .disabled(count == 0)
                            .on_click(cx.listener(|s, _, w, cx| s.decide(false, w, cx))),
                    )
                    .child(
                        Button::new("plans-accept")
                            .primary()
                            .label("Accept selected")
                            .disabled(count == 0)
                            .on_click(cx.listener(|s, _, w, cx| s.decide(true, w, cx))),
                    ),
            )
    }
}
