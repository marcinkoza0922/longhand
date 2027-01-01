//! State and keyboard/selection logic for the Codex update review dialog
//! (rendering lives in `rows.rs`).

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use longhand_core::mentions::rename::{Book, EntrySnapshot, Review};
use longhand_core::{Project, Slug};

use super::Workspace;
use crate::picker::{Picker, PickerItem};

pub(super) enum Row {
    Diff(usize),
    Group { title: String, range: Range<usize>, count: usize, book: bool },
    Hit(usize),
}

pub(super) struct Preview {
    workspace: WeakEntity<Workspace>,
    pub(super) focus: FocusHandle,
    pub(super) review: Review,
    snapshot: EntrySnapshot,
    alias_renames: BTreeMap<String, String>,
    active: Book,
    books: Vec<(Book, String)>,
    scenes: Vec<String>,
    /// Indices into `review.diffs` that have at least one occurrence in the manuscript.
    pub(super) active_diffs: Vec<usize>,
    /// Optional replacement override per diff index (e.g. for a removed alias).
    pub(super) diff_overrides: BTreeMap<usize, String>,
    /// Optional custom replacement string per individual occurrence index.
    custom_replacements: BTreeMap<usize, String>,
    /// Selected occurrence indices.
    pub(super) selected: BTreeSet<usize>,
    pub(super) rows: Vec<Row>,
    pub(super) total: usize,
    pub(super) current: usize,
    pub(super) scroll: UniformListScrollHandle,
    /// Inline replacement editor `(hit_index, input_state)` when editing a single occurrence.
    pub(super) editing_hit: Option<(usize, Entity<InputState>, Subscription)>,
    pub(super) error: Option<String>,
    /// True when the Codex entry has not yet been saved to disk; Skip/Update
    /// save it, whereas dismissing the modal (`x` / `Escape`) leaves it unsaved.
    defer_save: bool,
    /// Continuation run after saving completes (e.g. finishing quit or opening
    /// the next document when Save was chosen from the leave prompt).
    after_save: Option<super::AfterCodexSave>,
    /// Marks that the dialog closed via Skip, Update, Find, or Refresh rather
    /// than dismissing via `x` / `Escape`.
    handled: Rc<Cell<bool>>,
}

impl Preview {
    #[expect(clippy::too_many_arguments, reason = "dialog preview state initialized from workspace review context")]
    pub(super) fn new(
        workspace: WeakEntity<Workspace>,
        project: &Project,
        review: Review,
        snapshot: EntrySnapshot,
        alias_renames: BTreeMap<String, String>,
        active: Option<&Slug>,
        defer_save: bool,
        after_save: Option<super::AfterCodexSave>,
        handled: Rc<Cell<bool>>,
        cx: &Context<Self>,
    ) -> Self {
        let mut books: Vec<_> =
            project.manuscripts().map(|b| (Book::Manuscript(b.id.clone()), b.title.clone())).collect();
        if project.manuscripts().next().is_none() {
            books.push((Book::Single, project.manifest.title.clone()));
        }
        books.push((Book::Unplaced, "Unplaced scenes".into()));
        let scenes = review
            .scenes
            .iter()
            .map(|s| project.document(&s.id).map(crate::scene_title::label).unwrap_or_else(|| s.id.to_string()))
            .collect();
        let active_diffs: Vec<usize> = (0..review.diffs.len())
            .filter(|&d| review.hits.iter().any(|h| h.diff == d))
            .collect();
        let mut this = Self {
            workspace,
            focus: cx.focus_handle(),
            review,
            snapshot,
            alias_renames,
            active: active.cloned().map_or(Book::Single, Book::Manuscript),
            books,
            scenes,
            active_diffs,
            diff_overrides: BTreeMap::new(),
            custom_replacements: BTreeMap::new(),
            selected: BTreeSet::new(),
            rows: Vec::new(),
            total: 0,
            current: 0,
            scroll: UniformListScrollHandle::new(),
            editing_hit: None,
            error: None,
            defer_save,
            after_save,
            handled,
        };
        this.rebuild_rows();
        this.select_defaults();
        this
    }

    /// Effective replacement string for occurrence `i`, if any.
    pub(super) fn effective_replacement(&self, i: usize) -> Option<String> {
        let hit = self.review.hits.get(i)?;
        if let Some(custom) = self.custom_replacements.get(&i) {
            return (!custom.is_empty() && custom != &hit.context.matched).then(|| custom.clone());
        }
        if let Some(override_to) = self.diff_overrides.get(&hit.diff) {
            let replaced = hit.replacement(override_to);
            return (!replaced.is_empty() && replaced != hit.context.matched).then_some(replaced);
        }
        hit.proposed.clone().filter(|p| !p.is_empty() && p != &hit.context.matched)
    }

    pub(super) fn selected_in(&self, range: Range<usize>) -> usize {
        range.filter(|&i| self.selected.contains(&i) && self.effective_replacement(i).is_some()).count()
    }

    pub(super) fn diff_counts(&self, diff_ix: usize) -> (usize, usize) {
        let mut selected = 0;
        let mut total = 0;
        for (i, hit) in self.review.hits.iter().enumerate() {
            if hit.diff == diff_ix {
                total += 1;
                if self.selected.contains(&i) && self.effective_replacement(i).is_some() {
                    selected += 1;
                }
            }
        }
        (selected, total)
    }

    fn select_defaults(&mut self) {
        self.selected.clear();
        for scene in &self.review.scenes {
            if scene.book != self.active {
                continue;
            }
            for i in scene.hits.clone() {
                if self.effective_replacement(i).is_some() {
                    self.selected.insert(i);
                }
            }
        }
    }

    fn rebuild_rows(&mut self) {
        let mut rows: Vec<Row> = self.active_diffs.iter().copied().map(Row::Diff).collect();
        self.total = 0;
        for (book, label) in &self.books {
            let mut group = Vec::new();
            let mut count = 0;
            let mut range: Option<Range<usize>> = None;
            for (scene, title) in self.review.scenes.iter().zip(&self.scenes).filter(|(s, _)| &s.book == book) {
                let hits: Vec<Row> = scene.hits.clone().map(Row::Hit).collect();
                if !hits.is_empty() {
                    range.get_or_insert_with(|| scene.hits.clone()).end = scene.hits.end;
                    count += hits.len();
                    group.push(Row::Group {
                        title: title.clone(),
                        range: scene.hits.clone(),
                        count: hits.len(),
                        book: false,
                    });
                    group.extend(hits);
                }
            }
            if let Some(range) = range {
                self.total += count;
                rows.push(Row::Group { title: label.clone(), range, count, book: true });
                rows.extend(group);
            }
        }
        self.rows = rows;
    }

    pub(super) fn set_diff_override(&mut self, diff_ix: usize, to: Option<String>, cx: &mut Context<Self>) {
        match to {
            Some(target) => {
                self.diff_overrides.insert(diff_ix, target);
                for scene in &self.review.scenes {
                    if scene.book != self.active {
                        continue;
                    }
                    for i in scene.hits.clone() {
                        if self.review.hits.get(i).is_some_and(|h| h.diff == diff_ix)
                            && self.effective_replacement(i).is_some()
                        {
                            self.selected.insert(i);
                        }
                    }
                }
            }
            None => {
                self.diff_overrides.remove(&diff_ix);
                for (i, hit) in self.review.hits.iter().enumerate() {
                    if hit.diff == diff_ix && self.effective_replacement(i).is_none() {
                        self.selected.remove(&i);
                    }
                }
            }
        }
        cx.notify();
    }

    fn choose_alias_mapping(&self, diff_ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(diff) = self.review.diffs.get(diff_ix) else { return };
        let mut items = vec![PickerItem::new("Leave unchanged")];
        items.extend(self.review.current_spellings.iter().map(|s| PickerItem::new(s.clone())));
        let spellings = self.review.current_spellings.clone();
        let this = cx.entity().downgrade();
        Picker::open(
            format!("Replace “{}” with…", diff.old_display),
            items,
            move |i, _, cx| {
                this.update(cx, |this, cx| {
                    let target = i.checked_sub(1).and_then(|ix| spellings.get(ix).cloned());
                    this.set_diff_override(diff_ix, target, cx);
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn edit_replacement(&mut self, hit_ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hit) = self.review.hits.get(hit_ix) else { return };
        let current = self.effective_replacement(hit_ix).unwrap_or_else(|| hit.context.matched.clone());
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Replacement text").default_value(current));
        let sub = cx.subscribe_in(&input, window, move |this, input, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                let text = input.read(cx).value().to_string();
                this.commit_edit_replacement(hit_ix, text, window, cx);
            }
        });
        input.update(cx, |inp, cx| inp.focus(window, cx));
        self.editing_hit = Some((hit_ix, input, sub));
        cx.notify();
    }

    pub(super) fn commit_edit_replacement(
        &mut self,
        hit_ix: usize,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editing_hit = None;
        let trimmed = text.trim().to_owned();
        if trimmed.is_empty() {
            self.custom_replacements.remove(&hit_ix);
            if self.effective_replacement(hit_ix).is_none() {
                self.selected.remove(&hit_ix);
            }
        } else {
            self.custom_replacements.insert(hit_ix, trimmed);
            if self.effective_replacement(hit_ix).is_some() {
                self.selected.insert(hit_ix);
            }
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn cancel_edit_replacement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing_hit = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn selectable_count(&self) -> usize {
        (0..self.review.hits.len()).filter(|&i| self.effective_replacement(i).is_some()).count()
    }

    pub(super) fn selected_count(&self) -> usize {
        self.selected.iter().filter(|&&i| self.effective_replacement(i).is_some()).count()
    }

    pub(super) fn toggle_all(&mut self, cx: &mut Context<Self>) {
        let all = self.selectable_count();
        if self.selected_count() == all && all > 0 {
            self.selected.clear();
        } else {
            self.selected.clear();
            for i in 0..self.review.hits.len() {
                if self.effective_replacement(i).is_some() {
                    self.selected.insert(i);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn toggle(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.current = row;
        match self.rows.get(row) {
            Some(Row::Diff(diff_ix)) => {
                let diff_ix = *diff_ix;
                let unmapped_alias = self
                    .review
                    .diffs
                    .get(diff_ix)
                    .is_some_and(|d| d.old_alias.is_some() && d.default_replacement.is_none());
                if unmapped_alias && !self.diff_overrides.contains_key(&diff_ix) {
                    return self.choose_alias_mapping(diff_ix, window, cx);
                }
                let hits: Vec<usize> = self
                    .review
                    .hits
                    .iter()
                    .enumerate()
                    .filter_map(|(i, h)| (h.diff == diff_ix && self.effective_replacement(i).is_some()).then_some(i))
                    .collect();
                let select = hits.iter().any(|i| !self.selected.contains(i));
                for i in hits {
                    if select {
                        self.selected.insert(i);
                    } else {
                        self.selected.remove(&i);
                    }
                }
            }
            Some(Row::Group { range, .. }) => {
                let range = range.clone();
                let select = range
                    .clone()
                    .any(|i| self.effective_replacement(i).is_some() && !self.selected.contains(&i));
                for i in range {
                    if select && self.effective_replacement(i).is_some() {
                        self.selected.insert(i);
                    } else {
                        self.selected.remove(&i);
                    }
                }
            }
            Some(Row::Hit(i)) => {
                let i = *i;
                if self.effective_replacement(i).is_none() {
                    return self.edit_replacement(i, window, cx);
                }
                if !self.selected.remove(&i) {
                    self.selected.insert(i);
                }
            }
            None => return,
        }
        cx.notify();
    }

    pub(super) fn find(&self, window: &mut Window, cx: &mut Context<Self>) {
        let query = match self.rows.get(self.current) {
            Some(Row::Diff(d)) => self.review.diffs.get(*d).map(|d| d.old_display.clone()),
            Some(Row::Hit(i)) => self.review.hits.get(*i).map(|h| h.context.matched.clone()),
            Some(Row::Group { .. }) | None => self.review.diffs.first().map(|d| d.old_display.clone()),
        };
        let Some(query) = query.filter(|q| !q.is_empty()) else { return };
        self.handled.set(true);
        window.close_dialog(cx);
        self.workspace.update(cx, |ws, cx| ws.find_old_text(&query, window, cx)).ok();
    }

    pub(super) fn skip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.handled.set(true);
        let saved = if self.defer_save {
            let id = self.review.id.clone();
            self.workspace
                .update(cx, |ws, cx| ws.complete_deferred_codex_save(&id, window, cx))
                .unwrap_or(false)
        } else {
            true
        };
        let after = if saved { self.after_save.take() } else { None };
        window.close_dialog(cx);
        if let Some(after) = after {
            window.defer(cx, move |window, cx| after(window, cx));
        }
    }

    pub(super) fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choices: BTreeMap<usize, String> = self
            .selected
            .iter()
            .filter_map(|&i| Some((i, self.effective_replacement(i)?)))
            .collect();
        if choices.is_empty() || self.error.is_some() {
            return;
        }
        let id = self.review.id.clone();
        let defer_save = self.defer_save;
        match self.workspace.update(cx, |ws, cx| {
            ws.apply_mentions_for_save(&self.review, &choices, defer_save, &id, window, cx)
        }) {
            Ok(Err(e)) => {
                self.error = Some(e);
                cx.notify();
            }
            Ok(Ok(())) | Err(_) => {
                self.handled.set(true);
                let after = self.after_save.take();
                window.close_dialog(cx);
                if let Some(after) = after {
                    window.defer(cx, move |window, cx| after(window, cx));
                }
            }
        }
    }

    pub(super) fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.review.id.clone();
        let snapshot = self.snapshot.clone();
        let alias_renames = self.alias_renames.clone();
        let defer_save = self.defer_save;
        let after_save = self.after_save.take();
        self.handled.set(true);
        window.close_dialog(cx);
        self.workspace
            .update(cx, |ws, cx| {
                if defer_save {
                    ws.refresh_deferred_codex_review(&id, after_save, window, cx);
                } else {
                    ws.maybe_open_codex_review(&id, snapshot, alias_renames, window, cx);
                }
            })
            .ok();
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing_hit.is_some() {
            if event.keystroke.key.as_str() == "escape" {
                self.cancel_edit_replacement(window, cx);
                cx.stop_propagation();
            }
            return;
        }
        let key = &event.keystroke;
        match key.key.as_str() {
            "up" => self.current = self.current.saturating_sub(1),
            "down" => self.current = (self.current + 1).min(self.rows.len().saturating_sub(1)),
            "home" => self.current = 0,
            "end" => self.current = self.rows.len().saturating_sub(1),
            "space" => self.toggle(self.current, window, cx),
            "a" if !key.modifiers.control && !key.modifiers.platform => self.toggle_all(cx),
            "e" => {
                if let Some(Row::Hit(i)) = self.rows.get(self.current) {
                    let i = *i;
                    self.edit_replacement(i, window, cx);
                }
            }
            "enter" if key.modifiers.control => self.confirm(window, cx),
            "f" => self.find(window, cx),
            "r" if self.error.is_some() => self.refresh(window, cx),
            _ => return,
        }
        self.scroll.scroll_to_item(self.current, ScrollStrategy::Nearest);
        cx.stop_propagation();
        cx.notify();
    }
}
