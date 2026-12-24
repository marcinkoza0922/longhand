//! Reader marks and regular comments. Validate all the selected passages
//! and both panes again after any prompt, before writing an annotation.

use std::ops::Range;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};

use super::super::Doc;
use super::{Reader, Workspace};
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

type Targets = Vec<(Slug, Range<usize>)>;

impl Reader {
    /// When there is no selection, use the first visible passage.
    pub(super) fn targets(&self) -> Result<Targets, String> {
        if let Some(range) = self.range() {
            return self.content.anchors(range);
        }
        let point = self.selection.map_or_else(|| self.pages.top(), |(_, p)| p);
        for (row, text) in self.content.rows.iter().enumerate().skip(point.row) {
            let Some((id, _)) = &text.passage else { continue };
            let start = if row == point.row { point.byte } else { 0 };
            if let Some(range) = text.source(start..text.text.len()) {
                return Ok(vec![(id.clone(), range)]);
            }
        }
        Err("Select a passage in the book first.".into())
    }
}

impl Workspace {
    fn verified_reader(&self, anchors: &[(Slug, Range<usize>)], cx: &App) -> Result<(), String> {
        let Some(reader) = &self.reader.open else {
            return Err("Reader closed.".into());
        };
        let changed = "The draft changed. Refresh and select the passage again to place the mark.";
        if reader.stale {
            return Err(changed.into());
        }
        for (id, range) in anchors {
            let source = reader.content.sources.get(id).ok_or(changed)?;
            if !self.project.scene(id).is_some_and(|s| s.prose() == source)
                || source.get(range.clone()).is_none()
                || self.project.check_review_target(id).is_err()
            {
                return Err(changed.into());
            }
            for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
                if open.scene_id() == Some(id)
                    && let Doc::Scene(editor) = &open.doc
                    && editor.read(cx).text(cx) != *source
                {
                    return Err(changed.into());
                }
            }
        }
        Ok(())
    }

    pub(super) fn mark_reader(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reader) = &self.reader.open else { return };
        let anchors = match reader.targets() {
            Ok(anchors) => anchors,
            Err(error) => return self.reader_message(error, cx),
        };
        let description = anchors.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>().join(", ");
        if kind == Kind::Comment {
            let detail = if anchors.len() == 1 {
                let passage = anchors
                    .first()
                    .and_then(|(id, r)| reader.content.sources.get(id)?.get(r.clone()));
                format!(
                    "On “{}”",
                    passage.unwrap_or_default().chars().take(70).collect::<String>()
                )
            } else {
                format!("This crosses a boundary. Save a separate comment in each passage ({description}).")
            };
            let label = if anchors.len() > 1 {
                "Comment separately"
            } else {
                "Comment"
            };
            self.prompt_text(
                "Add a comment",
                detail,
                String::new(),
                label,
                move |this, body, _, cx| {
                    if body.trim().is_empty() {
                        this.reader_message("A comment needs text.", cx);
                    } else {
                        this.write_reader_marks(&anchors, Kind::Comment, body.trim(), cx);
                    }
                    Ok(())
                },
                window,
                cx,
            );
        } else if anchors.len() > 1 {
            let this = cx.entity().downgrade();
            window.open_alert_dialog(cx, move |alert, _, _| {
                let (this, kind, anchors) = (this.clone(), kind.clone(), anchors.clone());
                alert
                    .confirm()
                    .title("Mark each passage separately?")
                    .description(format!(
                        "This selection crosses a boundary in {description}. Each passage gets its own mark."
                    ))
                    .ok_text("Mark separately")
                    .on_ok(move |_, _, cx| {
                        // The workspace may have closed while the question was open.
                        this.update(cx, |ws, cx| ws.write_reader_marks(&anchors, kind.clone(), "", cx))
                            .ok();
                        true
                    })
            });
        } else {
            self.write_reader_marks(&anchors, kind, "", cx);
        }
    }

    fn write_reader_marks(&mut self, anchors: &Targets, kind: Kind, body: &str, cx: &mut Context<Self>) {
        if let Err(message) = self.verified_reader(anchors, cx) {
            return self.reader_message(message, cx);
        }
        let mut removed = false;
        for (index, (id, range)) in anchors.iter().enumerate() {
            let Some(scene) = self.project.scene(id) else { return };
            let mut notes = self.project.annotations(id);
            let duplicate = notes
                .iter()
                .find(|(a, r)| kind != Kind::Comment && a.kind == kind && a.author == AUTHOR_HUMAN && *r == Some(range))
                .map(|(a, _)| a.id.clone());
            if let Some(existing) = duplicate {
                if anchors.len() > 1 {
                    continue;
                }
                notes.remove(&existing);
                removed = true;
            } else {
                let mut note = Annotation::new(kind.clone(), AUTHOR_HUMAN);
                note.body = body.to_owned();
                notes.add(note, Some(range.clone()), scene.prose());
            }
            if let Err(e) = self.project.set_annotations(id, notes) {
                return self.reader_message(format!("Saved {index} passages. Couldn’t mark {id}. {e}"), cx);
            }
            self.sync_reader_marks(id, cx);
        }
        let message = if removed {
            "Mark removed."
        } else if kind == Kind::Comment {
            "Comment saved."
        } else {
            "Mark saved. Select it again to remove it."
        };
        self.reader_message(message, cx);
    }

    fn sync_reader_marks(&mut self, id: &Slug, cx: &mut Context<Self>) {
        if let Some(reader) = &mut self.reader.open {
            reader.content.refresh_highlights(&self.project, id);
        }
        for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
            if open.scene_id() == Some(id) && let Doc::Scene(editor) = &open.doc {
                let notes = self.project.annotations(id);
                editor.update(cx, |editor, cx| editor.set_annotations(notes, cx));
            }
        }
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.schedule_commit(cx);
    }

    fn place_reader_mark(&mut self, scene: &Slug, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reader) = &self.reader.open else { return };
        let selected = reader.range().and_then(|r| reader.content.anchors(r).ok());
        let Some([(target, range)]) = selected.as_deref().filter(|v| v.first().is_some_and(|(s, _)| s == scene)) else {
            return self.reader_message(
                format!("Select the new words in {} and choose this unplaced mark again.", self.scene_title(scene)), cx,
            );
        };
        let Some(text) = reader.content.sources.get(target).and_then(|s| s.get(range.clone())) else { return };
        let detail = format!("Attach the unplaced mark to “{}”?", text.chars().take(120).collect::<String>());
        let (scene, range, id) = (scene.clone(), range.clone(), id.to_owned());
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let (this, scene, range, id) = (this.clone(), scene.clone(), range.clone(), id.clone());
            dialog.confirm().title("Place this mark?").description(detail.clone()).ok_text("Place mark")
                .on_ok(move |_, _, cx| {
                    this.update(cx, |ws, cx| ws.reattach_mark(&scene, &id, range.clone(), cx)).ok(); // closed
                    true
                })
        });
    }

    pub(super) fn reattach_mark(&mut self, scene: &Slug, id: &str, range: Range<usize>, cx: &mut Context<Self>) {
        if let Err(message) = self.verified_reader(&[(scene.clone(), range.clone())], cx) {
            return self.reader_message(message, cx);
        }
        let Some(file) = self.project.scene(scene) else { return };
        let mut notes = self.project.annotations(scene);
        if notes.range(id).is_some() || !notes.get(id).is_some_and(|a|
            a.author == AUTHOR_HUMAN && matches!(a.kind, Kind::Bookmark | Kind::ReaderHighlight))
        {
            return self.reader_message("The mark changed. Reopen the list of marks.", cx);
        }
        notes.place(id, range, file.prose());
        if let Err(e) = self.project.set_annotations(scene, notes) {
            return self.reader_message(e.to_string(), cx);
        }
        self.sync_reader_marks(scene, cx);
        self.reader_message("Mark placed on the selected passage.", cx);
    }

    pub(super) fn reader_marks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reader) = &self.reader.open else { return };
        let mut marks = Vec::new();
        for scene in reader.sample.scenes() {
            for (note, range) in self.project.annotations(&scene.id).iter() {
                if !matches!(note.kind, Kind::Bookmark | Kind::ReaderHighlight) {
                    continue;
                }
                let label = if note.kind == Kind::Bookmark {
                    "Bookmark"
                } else {
                    "Highlight"
                };
                let quote = note
                    .anchor
                    .as_ref()
                    .map(|a| a.quote.chars().take(58).collect::<String>())
                    .unwrap_or_default();
                let target = range.and_then(|r| {
                    Some((
                        reader.content.locate(&scene.id, r.start)?,
                        reader.content.locate(&scene.id, r.end)?,
                    ))
                });
                let detail = if target.is_none() { "Unplaced" } else { label };
                marks.push((PickerItem::new(quote).detail(detail), (target, scene.id.clone(), note.id.clone())));
            }
        }
        if marks.is_empty() {
            return self.reader_message(
                "No marks here yet. Select a passage and choose Bookmark or Highlight.",
                cx,
            );
        }
        marks.sort_by_key(|(_, (range, ..))| *range);
        let (items, places): (Vec<_>, Vec<_>) = marks.into_iter().unzip();
        let this = cx.entity().downgrade();
        Picker::open(
            "Bookmarks and highlights",
            items,
            move |i, window, cx| {
                // The workspace can close with its picker.
                this.update(cx, |ws, cx| {
                    let Some((target, scene, id)) = places.get(i) else { return };
                    let Some((start, end)) = *target else {
                        return ws.place_reader_mark(scene, id, window, cx);
                    };
                    if let Some(reader) = &mut ws.reader.open {
                        reader.jump(start);
                        reader.selection = Some((start, end));
                        reader.controls = true;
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
        let Some(reader) = &self.reader.open else { return };
        let book = reader.book.clone();
        if let Some(id) = section {
            self.leave_reader(window, cx);
            self.open_item(BinderRef::Section(id), true, window, cx);
        } else {
            let anchors = match reader.targets() {
                Ok(anchors) => anchors,
                Err(e) => return self.reader_message(e, cx),
            };
            if let Err(e) = self.verified_reader(&anchors, cx) {
                return self.reader_message(e, cx);
            }
            let Some((id, range)) = anchors.first() else { return };
            self.leave_reader(window, cx);
            self.open_scene_at(id, range.start, window, cx);
            if self.open_scene_id() == Some(id)
                && let Some(editor) = self.annotated_editor(cx)
            {
                editor.update(cx, |e, cx| e.select_range(range.clone(), window, cx));
            }
        }
        self.reader.back = self.pane.target().cloned().map(|item| (item, book));
    }
}
