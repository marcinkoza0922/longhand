//! The annotation commands: applying and rejecting suggestions, resolving
//! and deleting notes, moving between them, and link overrides.

use std::ops::Range;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, ApplyError, Kind, Status};
use longhand_core::format::Edit;

use super::super::{SceneEditor, SceneEditorEvent};
use super::super::links::Target;
use super::super::revision::is_mark;
use super::{
    ApplySuggestion, ClearDraftMark, DeleteAnnotation, DontLinkHere, LinkSelectionToEntity, NextAnnotation, Placed,
    PreviousAnnotation, RejectSuggestion, RemoveLinkOverride, ResolveComment, StatusChange, excerpt,
    is_comment_thread, is_deletable, is_link_override, is_open_suggestion,
};
use crate::create::{Create, What};
use crate::picker::{Picked, Picker, PickerItem};

impl SceneEditor {
    /// Apply a suggestion as one undo step, which undo reverses for the
    /// suggestion too. If the text there changed since it was made, ask
    /// first, showing what's there now.
    pub fn apply_suggestion(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.annotations.annotations.suggestion_edit(id, &self.text) {
            Ok((range, replacement)) => self.apply_suggestion_edit(id, range, replacement, window, cx),
            Err(ApplyError::Changed { now }) => {
                let Some(a) = self.annotations.annotations.get(id) else { return };
                let quote = a.anchor.as_ref().map(|q| q.quote.clone()).unwrap_or_default();
                let replacement = a.replacement.clone().unwrap_or_default();
                let this = cx.entity().downgrade();
                let id = id.to_owned();
                window.open_alert_dialog(cx, move |alert, _, _| {
                    let (this, id) = (this.clone(), id.clone());
                    alert
                        .confirm()
                        .title("The text has changed since this suggestion")
                        .description(format!(
                            "It was made for “{}”; the text there is now “{}”. Replace it with “{}”?",
                            excerpt(&quote, 80),
                            excerpt(&now, 80),
                            excerpt(&replacement, 80),
                        ))
                        .ok_text("Apply anyway")
                        .on_ok(move |_, window, cx| {
                            this.update(cx, |this, cx| {
                                let a = this.annotations.annotations.get(&id);
                                let replacement = a.and_then(|a| a.replacement.clone());
                                let range = this.annotations.annotations.range(&id);
                                if let (Some(range), Some(replacement)) = (range, replacement) {
                                    this.apply_suggestion_edit(&id, range, replacement, window, cx);
                                }
                            })
                            .ok();
                            true
                        })
                });
            }
            Err(ApplyError::StaleReturn) => {
                window.open_alert_dialog(cx, |dialog, _, _| {
                    dialog.title("The returned edit no longer fits")
                        .description("The text or the insertion point changed. Check the passage and edit it by hand. The suggestion stays in Project review.")
                });
            }
            Err(ApplyError::Orphaned | ApplyError::NotASuggestion) => {}
        }
    }

    fn apply_suggestion_edit(
        &mut self,
        id: &str,
        range: Range<usize>,
        replacement: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new = range.start..range.start + replacement.len();
        let before = Placed { status: self.placed(id).map_or(Status::Open, |p| p.status), range: Some(range.clone()) };
        let last = self.state.read(cx).last_undo_step();
        self.apply(Edit { range, text: replacement, selection: new.end..new.end }, window, cx);
        // The edit is an undo step of its own (an atomic one); the change of
        // status goes with it. No new step: the text didn't change.
        let step = self.state.read(cx).last_undo_step();
        if let Some(step) = step.filter(|_| step != last) {
            let after = Placed { status: Status::Applied, range: Some(new.clone()) };
            self.annotations.history.insert(step, StatusChange { id: id.to_owned(), before, after });
        }
        self.annotations.annotations.set_status(id, Status::Applied);
        // The edit reaches the annotations with the input's events, after
        // this; then the suggestion is put on its replacement.
        let id = id.to_owned();
        cx.defer_in(window, move |this, _, cx| {
            if this.text.get(new.clone()).is_some() {
                this.annotations.annotations.place(&id, new, &this.text);
            }
            this.annotations_changed(cx);
        });
    }

    fn on_resolve_comment(&mut self, _: &ResolveComment, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.annotation_for_command(is_comment_thread, cx) {
            self.set_annotation_status(&id, Status::Resolved, cx);
        }
    }

    /// The suggestion or revision mark Apply and Reject (Accept and Revert
    /// on a mark) act on.
    pub(in crate::editor) fn suggestion_or_mark(&self, cx: &App) -> Option<(String, bool)> {
        let marks = self.visibility.revisions();
        let id = self.annotation_for_command(|a| is_open_suggestion(a) || marks && is_mark(a), cx)?;
        let mark = self.annotations.annotations.get(&id).is_some_and(is_mark);
        Some((id, mark))
    }

    fn on_apply_suggestion(&mut self, _: &ApplySuggestion, window: &mut Window, cx: &mut Context<Self>) {
        match self.suggestion_or_mark(cx) {
            Some((id, true)) => self.accept_revision_mark(&id, cx),
            Some((id, false)) => self.apply_suggestion(&id, window, cx),
            None => {}
        }
    }

    fn on_reject_suggestion(&mut self, _: &RejectSuggestion, window: &mut Window, cx: &mut Context<Self>) {
        match self.suggestion_or_mark(cx) {
            Some((id, true)) => self.revert_revision_mark(&id, window, cx),
            Some((id, false)) => self.set_annotation_status(&id, Status::Rejected, cx),
            None => {}
        }
    }

    fn on_delete_annotation(&mut self, _: &DeleteAnnotation, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.annotation_for_command(is_deletable, cx) {
            self.delete_annotation(&id, window, cx);
        }
    }

    fn on_clear_draft_mark(&mut self, _: &ClearDraftMark, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.annotation_for_command(|a| a.status.is_open() && a.is_draft_mark(), cx) {
            self.remove_annotation(&id, cx);
        }
    }

    fn on_remove_link_override(&mut self, _: &RemoveLinkOverride, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.annotation_for_command(is_link_override, cx) {
            self.remove_annotation(&id, cx);
        }
    }

    fn on_next_annotation(&mut self, _: &NextAnnotation, window: &mut Window, cx: &mut Context<Self>) {
        self.step_annotation(true, window, cx);
    }

    fn on_previous_annotation(&mut self, _: &PreviousAnnotation, window: &mut Window, cx: &mut Context<Self>) {
        self.step_annotation(false, window, cx);
    }

    /// Whether there is an open comment or suggestion to move to.
    pub(in crate::editor) fn has_open_notes(&self) -> bool {
        !self.annotations.navigable().is_empty()
    }

    /// Move to the next or previous open comment or suggestion, wrapping
    /// around, and show its card.
    fn step_annotation(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let all = self.annotations.navigable();
        let at = self.selection(cx).start;
        let found = if forward {
            all.iter().find(|(_, r)| r.start > at).or_else(|| all.first())
        } else {
            all.iter().rev().find(|(_, r)| r.start < at).or_else(|| all.last())
        };
        if let Some((id, _)) = found.cloned() {
            self.reveal_annotation(&id, window, cx);
        }
    }

    /// The range a link override goes on, and what's linked there now: the
    /// selection, or else the name under the cursor.
    pub(in crate::editor) fn link_override_range(&self, cx: &App) -> Option<(Range<usize>, Option<Target>)> {
        let selection = self.selection(cx);
        if !selection.is_empty() {
            return Some((selection, None));
        }
        let at = selection.start;
        let name = self
            .links
            .as_ref()
            .and_then(|_| self.target_at(at))
            .filter(|t| matches!(t, Target::Entity { .. } | Target::Ambiguous { .. }));
        match name {
            Some(target) => Some((target.range().clone(), Some(target))),
            None => self.annotation_range(cx).map(|r| (r, None)),
        }
    }

    /// Replace the link overrides that overlap `range` with `annotation`.
    fn set_link_override(&mut self, range: Range<usize>, annotation: Annotation, cx: &mut Context<Self>) {
        let overlapping: Vec<String> = self
            .annotations
            .annotations
            .iter()
            .filter(|(a, r)| is_link_override(a) && r.is_some_and(|r| r.start < range.end && range.start < r.end))
            .map(|(a, _)| a.id.clone())
            .collect();
        for id in overlapping {
            self.annotations.annotations.remove(&id);
        }
        self.add_annotation(annotation, Some(range), cx);
    }

    fn on_dont_link_here(&mut self, _: &DontLinkHere, _: &mut Window, cx: &mut Context<Self>) {
        if !self.annotations.enabled {
            return;
        }
        let Some((range, _)) = self.link_override_range(cx) else { return };
        self.set_link_override(range, Annotation::new(Kind::NoLink, AUTHOR_HUMAN), cx);
    }

    /// `LinkSelectionToEntity`: pick an entity (ambiguous candidates and
    /// entries with matching field values first), then optionally pick a
    /// specific field on that entry (or the entry as a whole).
    fn on_link_selection(&mut self, _: &LinkSelectionToEntity, window: &mut Window, cx: &mut Context<Self>) {
        if !self.annotations.enabled {
            return;
        }
        let Some(cards) = self.entity_cards() else { return };
        let Some((range, name)) = self.link_override_range(cx) else { return };
        let (current, candidates) = match &name {
            Some(Target::Entity { id, .. }) => (Some(id.clone()), Vec::new()),
            Some(Target::Ambiguous { name, .. }) => (None, self.ambiguous_entities(*name)),
            _ => (None, Vec::new()),
        };
        let raw_selected = self.text.get(range.clone()).unwrap_or_default().to_owned();
        let mut entities: Vec<_> = cards.values().collect();
        entities.sort_by_cached_key(|c| {
            (!candidates.contains(&c.id), !c.has_matching_field(&raw_selected), c.name.to_lowercase())
        });
        let targets: Vec<Slug> = entities.iter().map(|c| c.id.clone()).collect();
        let items = entities
            .iter()
            .map(|c| {
                let mut detail = c.type_name.clone();
                if candidates.contains(&c.id) {
                    detail.push_str(" · uses this name");
                } else if current.as_ref() == Some(&c.id) {
                    detail.push_str(" · linked now");
                } else if let Some(f) = c.fields.iter().find(|f| f.matches_prose(&raw_selected)) {
                    detail.push_str(&format!(" · matches {}", f.label));
                }
                PickerItem::new(c.name.clone()).detail(detail)
            })
            .collect();
        let quote = excerpt(&raw_selected, 40);
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            format!("Link “{quote}” to…"),
            items,
            "New entry",
            move |picked, window, cx| {
                let linked = this.update(cx, |this, cx| match picked {
                    Picked::Item(ix) => {
                        let Some(target) = targets.get(ix).cloned() else { return };
                        this.pick_link_field(range, target, &raw_selected, window, cx);
                    }
                    Picked::New(name) => {
                        let this = cx.entity().downgrade();
                        cx.emit(SceneEditorEvent::Create(Create::new(What::Entry(None), name, move |id, _, cx| {
                            let linked = this.update(cx, |this, cx| this.link_to(range.clone(), id, None, None, cx));
                            linked.ok(); // closed since
                        })));
                    }
                });
                linked.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// Second step of `LinkSelectionToEntity`: choose whether to link to the
    /// whole entry or to a specific field on `target`.
    fn pick_link_field(
        &mut self,
        range: Range<usize>,
        target: Slug,
        selected_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cards) = self.entity_cards() else {
            return self.link_to(range, target, None, None, cx);
        };
        let Some(card) = cards.get(&target).cloned() else {
            return self.link_to(range, target, None, None, cx);
        };
        if card.fields.is_empty() {
            return self.link_to(range, target, None, None, cx);
        }
        let mut matching = Vec::new();
        let mut others = Vec::new();
        for f in &card.fields {
            if f.matches_prose(selected_text) {
                matching.push(f.clone());
            } else {
                others.push(f.clone());
            }
        }
        let mut choices: Vec<(Option<String>, Option<String>, PickerItem)> = Vec::new();
        let whole = (None, None, PickerItem::new("Whole entry").detail(format!("General link to {}", card.name)));
        if matching.is_empty() {
            choices.push(whole);
        } else {
            for f in matching {
                let detail = format!("{} · matches selection", f.value);
                choices.push((Some(f.key), f.item_value, PickerItem::new(f.label).detail(detail)));
            }
            choices.push(whole);
        }
        for f in others {
            choices.push((Some(f.key), f.item_value, PickerItem::new(f.label).detail(f.value)));
        }
        let items: Vec<PickerItem> = choices.iter().map(|(_, _, item)| item.clone()).collect();
        let fields: Vec<(Option<String>, Option<String>)> =
            choices.into_iter().map(|(k, v, _)| (k, v)).collect();
        let quote = excerpt(selected_text, 40);
        let this = cx.entity().downgrade();
        Picker::open(
            format!("Link “{quote}” to {} › field…", card.name),
            items,
            move |ix, _, cx| {
                if let Some((field, field_value)) = fields.get(ix).cloned() {
                    this.update(cx, |this, cx| this.link_to(range.clone(), target.clone(), field, field_value, cx))
                        .ok();
                }
            },
            window,
            cx,
        );
    }

    /// Link `range` to an entry (and optional field), unless an automatic link
    /// already did the exact same thing.
    fn link_to(
        &mut self,
        range: Range<usize>,
        target: Slug,
        field: Option<String>,
        field_value: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if field.is_none()
            && let Some(Target::Entity { range: existing, id, mentions }) =
                self.links.as_ref().and_then(|links| links.target_at(range.start))
            && existing == range
            && id == target
            && mentions.iter().all(|m| !m.manual)
        {
            return;
        }
        let mut link = Annotation::new(Kind::Link, AUTHOR_HUMAN);
        link.target = Some(target);
        link.field = field;
        link.field_value = field_value;
        self.set_link_override(range, link, cx);
    }

    /// Register the annotation commands on the editor's root element.
    pub(in crate::editor) fn annotation_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div.on_action(cx.listener(Self::on_toggle_highlight))
            .on_action(cx.listener(Self::on_highlight_color))
            .on_action(cx.listener(Self::on_resolve_comment))
            .on_action(cx.listener(Self::on_apply_suggestion))
            .on_action(cx.listener(Self::on_reject_suggestion))
            .on_action(cx.listener(Self::on_delete_annotation))
            .on_action(cx.listener(Self::on_clear_draft_mark))
            .on_action(cx.listener(Self::on_remove_link_override))
            .on_action(cx.listener(Self::on_next_annotation))
            .on_action(cx.listener(Self::on_previous_annotation))
            .on_action(cx.listener(Self::on_dont_link_here))
            .on_action(cx.listener(Self::on_link_selection))
    }
}
