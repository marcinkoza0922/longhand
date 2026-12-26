//! Single-scene Review mode marks, comments, suggestions and findings.
//! Every write re-verifies the target scene and range after any dialog.

use std::ops::Range;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::annotation::Kind;

use super::{ReviewSession, Workspace};
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};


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
}

impl Workspace {
    pub(in crate::workspace) fn verify_review_target(&self, scene: &Slug, range: &Range<usize>, cx: &App) -> Result<(), String> {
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
            if let Some(editor) = Self::review_editor(open, scene, cx)
                && editor.read(cx).text(cx) != *source
            {
                return Err(changed.into());
            }
        }
        Ok(())
    }

    pub(in crate::workspace) fn sync_review_scene(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        self.refresh_review_mode_marks(Some(scene), cx);
        for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
            if let Some(editor) = Self::review_editor(open, scene, cx) {
                let notes = self.project.annotations(scene);
                editor.update(cx, |editor, cx| editor.set_annotations(notes, cx));
            }
        }
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.schedule_commit(cx);
    }

    pub(in crate::workspace) fn review_mode_feedback(&mut self,action:crate::sheet::FeedbackAction,window:&mut Window,cx:&mut Context<Self>){
        match self.review_target(cx){
            Ok((id,range))=>self.source_feedback(action,longhand_core::review::Target::Scene(id,range),None,window,cx),
            Err(error)=>self.review_message(error,cx),
        }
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
        let Some(change) = notes.place_highlight(id, range, file.prose()) else {
            return self.review_message("The highlight changed. Reopen Highlights.", cx);
        };
        self.save_highlight(scene, notes, change, cx);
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
                    PickerItem::new(quote).detail(format!("{} · {detail}", crate::editor::highlight::label(note.highlight_color()))),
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
