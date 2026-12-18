//! Compare a stale fact's sources with the exact prose last checked.
//! History and word diffs run off the UI thread. Only the writer can
//! acknowledge the result, and only while the comparison still applies.

use std::path::Path;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::diff::{self, Diff};
use longhand_core::story::records::{Fact, RecordRef};
use longhand_core::story::stale::prose_hash;
use longhand_core::vcs::history;

use super::Workspace;
use crate::binder::BinderRef;
use crate::bottom_panel::diff_view;

#[derive(PartialEq)]
struct Review {
    fact: Fact,
    sources: Vec<Source>,
}

#[derive(PartialEq)]
struct Source {
    id: Slug,
    name: String,
    hash: String,
    now: Option<String>,
}

enum Comparison {
    Matched(Diff),
    Unavailable(String),
}

impl Source {
    fn compare(&self, root: &Path) -> Comparison {
        match history::source_prose(root, &self.id, &self.hash) {
            Ok(Some(old)) => Comparison::Matched(diff::lines(&old, self.now.as_deref().unwrap_or_default())),
            Ok(None) => Comparison::Unavailable("The earlier text isn’t in this scene’s history.".into()),
            Err(e) => Comparison::Unavailable(format!("Couldn’t read the earlier text. {e}")),
        }
    }
}

impl Workspace {
    fn fact_sources(&self, id: &Slug) -> Option<Review> {
        let fact = self.project.record::<Fact>(id)?.clone();
        let mut sources = Vec::new();
        for (scene, hash) in &fact.source_hashes {
            let prose = self.project.scene(scene).map(|s| s.prose());
            if prose.is_some_and(|p| prose_hash(p) == *hash) {
                continue;
            }
            sources.push(Source {
                id: scene.clone(),
                name: self.scene_label(scene),
                hash: hash.clone(),
                now: prose.map(String::from),
            });
        }
        (!sources.is_empty()).then_some(Review { fact, sources })
    }

    pub(super) fn review_fact(&mut self, id: &Slug, window: &mut Window, cx: &mut Context<Self>) {
        if !self.save_for_continuity(cx) {
            return;
        }
        let Some(review) = self.fact_sources(id) else {
            return self.report("There are no changed sources to review.".into(), cx);
        };
        let root = self.project.root().to_path_buf();
        let review = std::sync::Arc::new(review);
        let work = review.clone();
        let task = cx
            .background_spawn(async move { work.sources.iter().map(|scene| scene.compare(&root)).collect::<Vec<_>>() });
        let results = cx.new(|_| None);
        let loaded = results.clone();
        cx.spawn_in(window, async move |this, cx| {
            let comparisons = task.await;
            // A closed project needs no further updates.
            this.update_in(cx, |_, window, cx| {
                loaded.update(cx, |data, _| *data = Some(comparisons));
                window.refresh();
            })
            .ok();
        })
        .detach();
        let this = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, cx| {
            let data = results.read(cx);
            let mut body = v_flex()
                .gap_2()
                .text_sm()
                .debug_selector(|| "fact-review".into())
                .child(div().child(Self::fact_statement(&review.fact)).font_semibold());
            if let Some(data) = data {
                let rows = review
                    .sources
                    .iter()
                    .zip(data)
                    .map(|(source, comparison)| source.render(comparison, this.clone(), cx));
                body = body.child(
                    v_flex().gap_3().max_h(px(350.)).pr_3().children(rows).overflow_y_scrollbar().id("source-changes"),
                );
            } else {
                body = body.child("Looking for the earlier prose in History…");
            }
            let message = if review.sources.iter().any(|s| s.now.is_none()) {
                "Still correct updates changed sources and removes deleted scenes from this fact."
            } else {
                "Still correct marks these sources up to date. The fact and its author stay the same."
            };
            let (edit, id) = (this.clone(), review.fact.id.clone());
            let (confirm, review) = (this.clone(), review.clone());
            let footer = DialogFooter::new()
                .child(DialogClose::new().trigger(|button| button.label("Close")))
                .child(Button::new("edit-reviewed-fact").outline().label("Edit fact").on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    // The workspace may have closed with the dialog.
                    edit.update(cx, |ws, cx| ws.go_to(BinderRef::Fact(id.clone()), false, window, cx)).ok();
                }))
                .child(div().debug_selector(|| "still-correct".into()).child(
                    Button::new("confirm-fact").primary().label("Still correct").disabled(data.is_none()).on_click(
                        move |_, window, cx| {
                            window.close_dialog(cx);
                            // The workspace may have closed with the dialog.
                            confirm.update(cx, |ws, cx| ws.confirm_fact(&review, cx)).ok();
                        },
                    ),
                ));
            dialog
                .title("Review changes")
                .w(px(660.))
                .child(body.child(div().text_xs().text_color(cx.theme().muted_foreground).child(message)))
                .footer(footer)
        });
    }

    fn confirm_fact(&mut self, review: &Review, cx: &mut Context<Self>) {
        if !self.save_for_continuity(cx) {
            return;
        }
        let id = &review.fact.id;
        if self.fact_sources(id).as_ref() != Some(review) {
            return self.report("The fact or its sources changed. Review them again.".into(), cx);
        }
        self.mark_up_to_date(RecordRef::Fact(id.clone()), cx);
    }
}

impl Source {
    fn render(&self, comparison: &Comparison, ws: WeakEntity<Workspace>, cx: &App) -> Div {
        let muted = cx.theme().muted_foreground;
        let status = if self.now.is_some() { "Prose changed" } else { "Scene deleted" };
        let id = self.id.clone();
        let title = h_flex().gap_2().child(div().flex_1().min_w_0().child(format!("{} · {status}", self.name))).when(
            self.now.is_some(),
            |row| {
                row.child(
                    Button::new(SharedString::from(format!("review-scene-{id}"))).ghost().label("Open scene").on_click(
                        move |_, window, cx| {
                            window.close_dialog(cx);
                            // The workspace may have closed with the dialog.
                            ws.update(cx, |ws, cx| ws.go_to(BinderRef::Scene(id.clone()), false, window, cx)).ok();
                        },
                    ),
                )
            },
        );
        let row = v_flex().gap_1().child(title);
        match comparison {
            Comparison::Matched(diff) => row
                .debug_selector(|| "source-diff".into())
                .child(div().text_xs().text_color(muted).child("Last checked (−) and current draft (+)"))
                .child(diff_view::prose(diff, cx)),
            Comparison::Unavailable(reason) => row
                .debug_selector(|| "source-unavailable".into())
                .child(div().text_xs().text_color(muted).child(reason.clone()))
                .when_some(self.now.as_deref(), |row, prose| {
                    let excerpt = crate::editor::annotations::excerpt(prose, 300);
                    row.child(div().text_xs().text_color(muted).child("Current opening")).child(excerpt)
                }),
        }
    }
}
