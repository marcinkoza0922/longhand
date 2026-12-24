//! Single-scene Review mode marks, comments, suggestions and findings.
//! Every write re-verifies the target scene and range after any dialog.

use std::ops::Range;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use longhand_core::finding::{FindingKind, MAX_SUMMARY, PlacedFinding};

use super::super::Doc;
use super::{ReviewSession, Workspace};
use crate::binder::BinderRef;
use crate::editor::annotations::excerpt;
use crate::picker::{Picker, PickerItem};

const QUOTE_CHARS: usize = 60;

impl ReviewSession {
    /// Resolve the current selection into a single `(scene, range)`.
    pub(super) fn selected_target(&self) -> Result<(Slug, Range<usize>), String> {
        let range = self.range().ok_or("Select a passage first.")?;
        self.content.anchor(range)
    }

    /// Resolve the current selection, or the first visible passage for Edit passage.
    pub(super) fn passage_or_top(&self) -> Result<(Slug, Range<usize>), String> {
        if let Some(range) = self.range() {
            return self.content.anchor(range);
        }
        let point = self.pages.top();
        for (row, text) in self.content.rows.iter().enumerate().skip(point.row) {
            let Some((id, _)) = &text.passage else { continue };
            let start = if row == point.row { point.byte } else { 0 };
            if let Some(range) = text.source(start..text.text.len()) {
                return Ok((id.clone(), range));
            }
        }
        Err("Select a passage in the book first.".into())
    }

    pub(super) fn has_exact_highlight(&self, scene: &Slug, range: &Range<usize>, project: &longhand_core::Project) -> bool {
        project
            .annotations(scene)
            .iter()
            .any(|(a, r)| a.kind == Kind::ReaderHighlight && a.author == AUTHOR_HUMAN && r == Some(range))
    }
}

impl Workspace {
    fn verify_review_target(&self, scene: &Slug, range: &Range<usize>, cx: &App) -> Result<(), String> {
        let Some(session) = &self.review_mode.open else {
            return Err("Review mode is closed.".into());
        };
        let changed = "The draft changed. Try selecting the passage again.";
        let source = session.content.sources.get(scene).ok_or(changed)?;
        if !self.project.scene(scene).is_some_and(|s| s.prose() == source)
            || source.get(range.clone()).is_none()
            || self.project.check_review_target(scene).is_err()
        {
            return Err(changed.into());
        }
        for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
            if open.scene_id() == Some(scene)
                && let Doc::Scene(editor) = &open.doc
                && editor.read(cx).text(cx) != *source
            {
                return Err(changed.into());
            }
        }
        Ok(())
    }

    fn sync_review_scene(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        self.refresh_review_mode_marks(Some(scene), cx);
        for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
            if open.scene_id() == Some(scene)
                && let Doc::Scene(editor) = &open.doc
            {
                let notes = self.project.annotations(scene);
                editor.update(cx, |editor, cx| editor.set_annotations(notes, cx));
            }
        }
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.schedule_commit(cx);
    }

    pub(super) fn review_mode_highlight(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let (scene, range) = match session.selected_target() {
            Ok(target) => target,
            Err(error) => return self.review_message(error, cx),
        };
        if let Err(error) = self.verify_review_target(&scene, &range, cx) {
            return self.review_message(error, cx);
        }
        let Some(file) = self.project.scene(&scene) else { return };
        let mut notes = self.project.annotations(&scene);
        let duplicate = notes
            .iter()
            .find(|(a, r)| a.kind == Kind::ReaderHighlight && a.author == AUTHOR_HUMAN && *r == Some(&range))
            .map(|(a, _)| a.id.clone());
        let removed = if let Some(existing) = duplicate {
            notes.remove(&existing);
            true
        } else {
            let note = Annotation::new(Kind::ReaderHighlight, AUTHOR_HUMAN);
            notes.add(note, Some(range), file.prose());
            false
        };
        if let Err(e) = self.project.set_annotations(&scene, notes) {
            return self.review_message(format!("Couldn’t update highlight: {e}"), cx);
        }
        self.sync_review_scene(&scene, cx);
        self.review_message(
            if removed { "Highlight removed." } else { "Highlight saved." },
            cx,
        );
    }

    pub(in crate::workspace) fn review_mode_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let (scene, range) = match session.selected_target() {
            Ok(target) => target,
            Err(error) => return self.review_message(error, cx),
        };
        let quote = session
            .content
            .sources
            .get(&scene)
            .and_then(|s| s.get(range.clone()))
            .unwrap_or_default();
        let detail = format!("On “{}”", excerpt(quote, QUOTE_CHARS));
        self.prompt_text(
            "Add a comment",
            detail,
            String::new(),
            "Comment",
            move |this, body, _, cx| {
                let body = body.trim();
                if body.is_empty() {
                    return Err("A comment needs some text.".into());
                }
                this.verify_review_target(&scene, &range, cx)?;
                let Some(file) = this.project.scene(&scene) else {
                    return Err("Scene no longer exists.".into());
                };
                let mut notes = this.project.annotations(&scene);
                let mut comment = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
                comment.body = body.to_owned();
                notes.add(comment, Some(range.clone()), file.prose());
                this.project.set_annotations(&scene, notes).map_err(|e| e.to_string())?;
                this.sync_review_scene(&scene, cx);
                this.review_message("Comment saved.", cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(in crate::workspace) fn review_mode_suggest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let (scene, range) = match session.selected_target() {
            Ok(target) => target,
            Err(error) => return self.review_message(error, cx),
        };
        let source = session
            .content
            .sources
            .get(&scene)
            .and_then(|s| s.get(range.clone()))
            .unwrap_or_default()
            .to_owned();
        let detail = format!("Replace “{}” with", excerpt(&source, QUOTE_CHARS));
        self.prompt_text(
            "Suggest a replacement",
            detail,
            source.clone(),
            "Suggest",
            move |this, replacement, _, cx| {
                if replacement == source {
                    return Err("The replacement is the same as the text.".into());
                }
                this.verify_review_target(&scene, &range, cx)?;
                let Some(file) = this.project.scene(&scene) else {
                    return Err("Scene no longer exists.".into());
                };
                let mut notes = this.project.annotations(&scene);
                let mut suggestion = Annotation::new(Kind::Suggestion, AUTHOR_HUMAN);
                suggestion.replacement = Some(replacement);
                notes.add(suggestion, Some(range.clone()), file.prose());
                this.project.set_annotations(&scene, notes).map_err(|e| e.to_string())?;
                this.sync_review_scene(&scene, cx);
                this.review_message("Suggestion saved.", cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(in crate::workspace) fn review_mode_new_finding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let (scene, range) = match session.selected_target() {
            Ok(target) => target,
            Err(error) => return self.review_message(error, cx),
        };
        let quote = session
            .content
            .sources
            .get(&scene)
            .and_then(|s| s.get(range.clone()))
            .unwrap_or_default()
            .to_owned();
        let items = FindingKind::ALL
            .map(|kind| PickerItem::new(kind.label()).detail(kind.meaning()))
            .into();
        let this = cx.entity().downgrade();
        Picker::open(
            "What kind of problem is it?",
            items,
            move |ix, window, cx| {
                let Some(kind) = FindingKind::ALL.get(ix).copied() else { return };
                let (scene, range, quote) = (scene.clone(), range.clone(), quote.clone());
                this.update(cx, |ws, cx| {
                    let title = format!("New finding: {}", kind.label().to_lowercase());
                    let detail = format!("What is wrong with “{}”?", excerpt(&quote, QUOTE_CHARS));
                    ws.prompt_text(
                        title,
                        detail,
                        String::new(),
                        "Add",
                        move |this, summary, _, cx| {
                            let summary = summary.trim();
                            if summary.is_empty() {
                                return Err("A finding needs a summary: what is wrong.".into());
                            }
                            if summary.chars().count() > MAX_SUMMARY {
                                return Err(format!("Keep it under {MAX_SUMMARY} characters."));
                            }
                            this.verify_review_target(&scene, &range, cx)?;
                            let passage = (scene.clone(), range.clone(), String::new());
                            this.project
                                .create_finding(kind, summary, AUTHOR_HUMAN, &[passage], Vec::new())
                                .map_err(|e| e.to_string())?;
                            this.findings_changed(cx);
                            this.review_message("Finding saved.", cx);
                            Ok(())
                        },
                        window,
                        cx,
                    );
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(in crate::workspace) fn review_mode_add_to_finding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let (scene, range) = match session.selected_target() {
            Ok(target) => target,
            Err(error) => return self.review_message(error, cx),
        };
        let (ids, items): (Vec<Slug>, Vec<PickerItem>) = self
            .project
            .findings()
            .into_iter()
            .map(PlacedFinding::finding)
            .filter(|f| f.status.is_open())
            .map(|f| (f.id.clone(), PickerItem::new(f.summary.clone()).detail(f.kind.label())))
            .unzip();
        if ids.is_empty() {
            return self.review_mode_new_finding(window, cx);
        }
        let this = cx.entity().downgrade();
        Picker::open(
            "Add the selection to which finding?",
            items,
            move |ix, _, cx| {
                let Some(id) = ids.get(ix) else { return };
                let (scene, range) = (scene.clone(), range.clone());
                this.update(cx, |ws, cx| {
                    let added = ws.verify_review_target(&scene, &range, cx).and_then(|()| {
                        ws.project
                            .add_passage(id, &scene, range.clone(), "")
                            .map_err(|e| e.to_string())
                    });
                    match added {
                        Ok(()) => {
                            ws.findings_changed(cx);
                            ws.review_message("Added selection to finding.", cx);
                        }
                        Err(message) => ws.review_message(message, cx),
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }

    fn place_highlight(&mut self, scene: &Slug, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let selected = session.selected_target().ok().filter(|(s, _)| s == scene);
        let Some((target, range)) = selected else {
            return self.review_message(
                format!(
                    "Select the new words in {} and choose this unplaced highlight again.",
                    self.scene_title(scene)
                ),
                cx,
            );
        };
        let Some(text) = session.content.sources.get(&target).and_then(|s| s.get(range.clone())) else {
            return;
        };
        let detail = format!(
            "Attach the unplaced highlight to “{}”?",
            text.chars().take(120).collect::<String>()
        );
        let (scene, range, id) = (scene.clone(), range.clone(), id.to_owned());
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let (this, scene, range, id) = (this.clone(), scene.clone(), range.clone(), id.clone());
            dialog
                .confirm()
                .title("Place this highlight?")
                .description(detail.clone())
                .ok_text("Place highlight")
                .on_ok(move |_, _, cx| {
                    this.update(cx, |ws, cx| ws.reattach_highlight(&scene, &id, range.clone(), cx))
                        .ok();
                    true
                })
        });
    }

    pub(super) fn reattach_highlight(&mut self, scene: &Slug, id: &str, range: Range<usize>, cx: &mut Context<Self>) {
        if let Err(message) = self.verify_review_target(scene, &range, cx) {
            return self.review_message(message, cx);
        }
        let Some(file) = self.project.scene(scene) else { return };
        let mut notes = self.project.annotations(scene);
        if notes.range(id).is_some()
            || !notes
                .get(id)
                .is_some_and(|a| a.author == AUTHOR_HUMAN && a.kind == Kind::ReaderHighlight)
        {
            return self.review_message("The highlight changed. Reopen Highlights.", cx);
        }
        notes.place(id, range, file.prose());
        if let Err(e) = self.project.set_annotations(scene, notes) {
            return self.review_message(e.to_string(), cx);
        }
        self.sync_review_scene(scene, cx);
        self.review_message("Highlight placed on the selected passage.", cx);
    }

    pub(super) fn review_mode_highlights(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let mut highlights = Vec::new();
        for scene in session.sample.scenes() {
            for (note, range) in self.project.annotations(&scene.id).iter() {
                if note.kind != Kind::ReaderHighlight {
                    continue;
                }
                let quote = note
                    .anchor
                    .as_ref()
                    .map(|a| a.quote.chars().take(58).collect::<String>())
                    .unwrap_or_default();
                let target = range.and_then(|r| {
                    Some((
                        session.content.locate(&scene.id, r.start)?,
                        session.content.locate(&scene.id, r.end)?,
                    ))
                });
                let detail = if target.is_none() {
                    "Unplaced".to_owned()
                } else {
                    self.scene_title(&scene.id)
                };
                highlights.push((
                    PickerItem::new(quote).detail(detail),
                    (target, scene.id.clone(), note.id.clone()),
                ));
            }
        }
        if highlights.is_empty() {
            return self.review_message("No highlights yet. Select a passage and choose Highlight.", cx);
        }
        highlights.sort_by_key(|(_, (range, ..))| *range);
        let (items, places): (Vec<_>, Vec<_>) = highlights.into_iter().unzip();
        let this = cx.entity().downgrade();
        Picker::open(
            "Highlights",
            items,
            move |i, window, cx| {
                this.update(cx, |ws, cx| {
                    let Some((target, scene, id)) = places.get(i) else { return };
                    let Some((start, end)) = *target else {
                        return ws.place_highlight(scene, id, window, cx);
                    };
                    if let Some(session) = &mut ws.review_mode.open {
                        session.jump(start);
                        session.selection = Some((start, end));
                        ws.inspector_dirty = true;
                        cx.notify();
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn edit_passage(&mut self, section: Option<Slug>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let book = session.book.clone();
        if let Some(id) = section {
            self.leave_review_mode(window, cx);
            self.open_item(BinderRef::Section(id), true, window, cx);
        } else {
            let (id, range) = match session.passage_or_top() {
                Ok(target) => target,
                Err(e) => return self.review_message(e, cx),
            };
            if let Err(e) = self.verify_review_target(&id, &range, cx) {
                return self.review_message(e, cx);
            }
            self.leave_review_mode(window, cx);
            self.open_scene_at(&id, range.start, window, cx);
            if self.open_scene_id() == Some(&id)
                && let Some(editor) = self.annotated_editor(cx)
            {
                editor.update(cx, |e, cx| e.select_range(range.clone(), window, cx));
            }
        }
        self.review_mode.back = self.pane.target().cloned().map(|item| (item, book));
    }
}
