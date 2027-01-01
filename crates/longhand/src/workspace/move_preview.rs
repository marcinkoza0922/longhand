//! A move from the binder, the keyboard or the corkboard goes through the
//! same comparison. A cancelled preview has no entry in binder undo.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::Result as CoreResult;
use longhand_core::story::Fact;
use longhand_core::story::continuity::Impact;
use longhand_core::structure::Structure;

use super::Workspace;
use crate::binder::BinderRef;

struct Plan {
    item: BinderRef,
    before: Structure,
    after: Structure,
    changes: Vec<Impact>,
    rows: Vec<(String, Vec<(String, String)>)>,
}

impl Workspace {
    pub(super) fn preview_move(
        &mut self,
        item: &BinderRef,
        proposed: CoreResult<Structure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let after = match proposed {
            Ok(after) if after == self.project.structure => return,
            Ok(after) => after,
            Err(e) => return self.report_error(e, cx),
        };
        if !self.project.records::<Fact>().is_empty() && !self.save_for_continuity(cx) {
            return;
        }
        let route = self.manuscript_route(item, &after);
        let changes = self.project.continuity_changes(&after);
        let rows = self.move_rows(&changes);
        let plan = Plan { item: item.clone(), before: self.project.structure.clone(), after, changes, rows };
        if plan.changes.is_empty() && route.is_none() {
            return self.apply_plan(&plan, cx);
        }
        let name = self.title_of(item).unwrap_or_else(|| item.id().to_string());
        let plan = Rc::new(plan);
        let this = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, cx| {
            let muted = cx.theme().muted_foreground;
            let entries = plan.rows.iter().map(|(scene, changes)| {
                v_flex().gap_1().child(div().font_semibold().child(scene.clone())).children(changes.iter().map(
                    |(fact, state)| {
                        v_flex()
                            .pl_2()
                            .border_l_2()
                            .border_color(cx.theme().border)
                            .child(fact.clone())
                            .child(div().text_color(muted).child(state.clone()))
                    },
                ))
            });
            let (this, plan, route) = (this.clone(), plan.clone(), route.clone());
            dialog
                .title(format!("Move “{name}”?"))
                .w(px(560.))
                .child(
                    v_flex()
                        .debug_selector(|| "continuity-preview".into())
                        .gap_3()
                        .text_sm()
                        .children(route.as_ref().map(|route| format!("Move “{name}” {route}? This changes which book includes it.")))
                        .children((!plan.changes.is_empty()).then(|| format!("Moving “{name}” would change what’s known in these scenes.")))
                        .child(
                            v_flex()
                                .gap_3()
                                .max_h(px(320.))
                                .pr_3()
                                .children(entries)
                                .overflow_y_scrollbar()
                                .id("continuity-effects"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child("The order hasn’t changed yet. Choose Move anyway to move the item or Cancel to keep it in place."),
                        ),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("confirm-move").primary().label("Move anyway"))),
                )
                .on_ok(move |_, _, cx| {
                    // The workspace may have closed with the dialog.
                    this.update(cx, |ws, cx| {
                        if ws.project.structure != plan.before
                            || ws.manuscript_route(&plan.item, &plan.after) != route
                            || ws.project.continuity_changes(&plan.after) != plan.changes
                            || ws.move_rows(&plan.changes) != plan.rows
                        {
                            ws.report("The manuscript or its facts changed. Try the move again.".into(), cx);
                        } else {
                            ws.apply_plan(&plan, cx);
                        }
                    })
                    .ok();
                    true
                })
        });
    }

    fn manuscript_route(&self, item: &BinderRef, after: &Structure) -> Option<String> {
        let levels = self.project.levels();
        self.project.manuscripts().next()?;
        let book = |order: &Structure| {
            let section = if let BinderRef::Document(id) = item {
                &order.section_of(id)?.id
            } else if let BinderRef::Section(id) = item {
                id
            } else {
                return None;
            };
            let s = order.manuscript_of(section, levels)?;
            Some(format!("“{}” ({})", s.title, s.id))
        };
        let from = book(&self.project.structure);
        let to = book(after);
        if from == to {
            return None;
        }
        let unplaced = || "outside all manuscripts".to_owned();
        Some(format!("from {} to {}", from.unwrap_or_else(unplaced), to.unwrap_or_else(unplaced)))
    }

    fn move_rows(&self, changes: &[Impact]) -> Vec<(String, Vec<(String, String)>)> {
        let mut rows = Vec::new();
        for group in changes.chunk_by(|a, b| a.scene == b.scene) {
            let Some(first) = group.first() else { continue };
            let mut effects = Vec::new();
            for change in group {
                let Some(fact) = self.project.record::<Fact>(&change.fact) else { continue };
                let who = self.continuity_name(&change.who);
                let state = format!("{who} · {} → {}", change.before.label(), change.after.label());
                effects.push((Self::fact_statement(fact), state));
            }
            rows.push((self.document_label(&first.scene), effects));
        }
        rows
    }

    fn apply_plan(&mut self, plan: &Plan, cx: &mut Context<Self>) {
        let Some(change) = self.before_move(&plan.item, cx) else { return };
        match self.project.apply_move(&plan.before, plan.after.clone()) {
            Ok(()) => {
                self.structure_changed(cx);
                self.select_in_binder(&plan.item, cx);
                self.record_change(change, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }
}
