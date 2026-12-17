//! A saved name change offers a review. Only the writer's confirmation
//! reaches the manuscript. Cancelling keeps the original names for a retry.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::mentions::Linker;
use longhand_core::mentions::rename::{Names, Review};
use longhand_core::search::{Options, Scope};

use super::{Doc, ReviewMentions, Workspace};
use crate::binder::BinderRef;
use crate::bottom_panel::Tab;
use view::Preview;

mod view;

pub(super) struct Pending {
    old: Names,
    before: Rc<Linker>,
}

impl Workspace {
    fn editing_names(&self, id: &Slug, cx: &App) -> bool {
        self.panes().filter_map(|p| p.open.as_ref()).any(
            |open| matches!(&open.doc, Doc::Entity(sheet) if sheet.read(cx).id() == id && sheet.read(cx).editing_names),
        )
    }

    /// Called before replacing the workspace's cards and linker, including
    /// after a binder rename, disk refresh or accepted agent proposal.
    pub(super) fn remember_renames(&mut self, cx: &App) {
        self.renames.retain(|id, _| self.project.entity(id).is_some());
        for (id, entity) in self.project.entities() {
            let Some(card) = self.cards.get(id) else { continue };
            let meta = entity.meta();
            if card.name == meta.name && card.aliases == meta.aliases {
                continue;
            }
            let current = Names::new(&meta.name, &meta.aliases);
            let editing = self.editing_names(id, cx);
            let pending = self
                .renames
                .entry(id.clone())
                .or_insert_with(|| Pending { old: Names::new(&card.name, &card.aliases), before: self.linker.clone() });
            // Keep even a half-typed addition until the field is finished.
            // Otherwise the next autosave could retire its first few letters.
            if !editing && !pending.old.changed_to(&current) {
                self.renames.remove(id);
            }
        }
    }

    pub(super) fn finish_rename(&mut self, id: &Slug) {
        if let Some(card) = self.cards.get(id)
            && let Some(change) = self.renames.get(id)
            && !change.old.changed_to(&Names::new(&card.name, &card.aliases))
        {
            self.renames.remove(id);
        }
    }

    pub(super) fn rename_target(&self, cx: &App) -> Option<Slug> {
        match self.target_entity(cx) {
            Some(id) => self.renames.contains_key(&id).then_some(id),
            None => self.renames.keys().next().cloned(),
        }
    }

    pub(super) fn rename_offer(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let id = self.rename_target(cx).or_else(|| self.renames.keys().next().cloned())?;
        if self.editing_names(&id, cx) {
            return None;
        }
        let pending = self.renames.get(&id)?;
        let name = &self.cards.get(&id)?.name;
        let label = if pending.old.name() == name {
            format!("Aliases changed for {name}")
        } else {
            format!("{} → {name}", pending.old.name())
        };
        let review = id.clone();
        Some(
            h_flex()
                .debug_selector(|| "rename-offer".into())
                .px_3()
                .py_1()
                .gap_2()
                .text_sm()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(div().flex_1().min_w_0().truncate().child(label))
                .child(Button::new("keep-prose").small().ghost().label("Keep prose").on_click(cx.listener(
                    move |ws, _, _, cx| {
                        ws.renames.remove(&id);
                        cx.notify();
                    },
                )))
                .child(
                    Button::new("review-mentions")
                        .small()
                        .outline()
                        .label("Review mentions…")
                        .on_click(cx.listener(move |ws, _, window, cx| ws.review_mentions(&review, window, cx))),
                ),
        )
    }

    pub(super) fn on_review_mentions(&mut self, _: &ReviewMentions, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.target_entity(cx).or_else(|| self.renames.keys().next().cloned()) else {
            return self.report("Rename an entry or change an existing alias first.".into(), cx);
        };
        self.review_mentions(&id, window, cx);
    }

    /// The sheet often replaced the scene that identified the active
    /// manuscript. Fall back to the other pane, then recent documents.
    fn mention_book(&self, cx: &App) -> Option<Slug> {
        self.active_book(cx)
            .or_else(|| {
                self.beside
                    .iter()
                    .filter_map(|p| p.target().cloned())
                    .chain(self.recent_items.iter().filter_map(|s| BinderRef::parse(s)))
                    .find_map(|item| {
                        let book = if let BinderRef::Scene(id) = item {
                            self.project.scene_manuscript(&id)
                        } else if let BinderRef::Section(id) = item {
                            self.project.manuscript_of(&id)
                        } else {
                            None
                        };
                        book.map(|b| b.id.clone())
                    })
            })
            .or_else(|| self.project.manuscripts().next().map(|b| b.id.clone()))
    }

    fn review_mentions(&mut self, id: &Slug, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(e) = self.save_both(cx) {
            return self.report(e.into(), cx);
        }
        self.refresh_from_disk(window, cx);
        self.refresh_beside(window, cx);
        let Some(change) = self.renames.get(id) else {
            return self.report("No name or alias change to review for this entry.".into(), cx);
        };
        let Some(review) = Review::capture(&self.project, id, change.old.clone(), &change.before) else {
            return self.report("This entry is no longer in the Codex.".into(), cx);
        };
        let active = self.mention_book(cx);
        let workspace = cx.entity().downgrade();
        let preview = cx.new(|cx| Preview::new(workspace, &self.project, review, active.as_ref(), cx));
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                preview.read(cx).focus.clone().focus(window, cx);
            }
            dialog
                .title("Review mentions")
                .w(px(860.).min(window.viewport_size().width - px(28.)))
                .child(preview.clone())
        });
    }

    fn apply_mentions(
        &mut self,
        review: &Review,
        choices: &BTreeMap<usize, usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.save_both(cx)?;
        self.refresh_from_disk(window, cx);
        self.refresh_beside(window, cx);
        if !self.renames.get(&review.id).is_some_and(|r| r.old == review.old) {
            return Err("This name change is no longer pending.".into());
        }
        if !self.commit_first("No mentions changed", cx) {
            return Err("Couldn’t checkpoint the project. No mentions changed.".into());
        }
        let batch = review.plan(&self.project, choices).map_err(|e| e.to_string())?;
        let count = self.replace_mentions(batch, review.new.name(), window, cx)?;
        self.renames.remove(&review.id);
        self.report_info(format!("Updated mentions of {} · {count}", review.new.name()).into(), None, cx);
        Ok(())
    }

    fn find_old_name(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.show_bottom_panel_at(Tab::Search, window, cx);
        self.search.panel.update(cx, |panel, cx| {
            panel.set_options(Options::default(), cx);
            panel.set_scope(Scope::Everything, cx);
            panel.set_query(name, window, cx);
            panel.focus_query(window, cx);
        });
        self.run_search(cx);
    }
}
