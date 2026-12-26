//! Review writes highlights immediately. Undo replays one stroke at a time
//! in book-wide order, after the same disk checks as a fresh edit.

use std::ops::Range;

use gpui_kit::component::Theme;
use gpui_kit::*;
use super::book::{MarkKind, Row};
use super::pages::Line;
use super::ReviewColors;
use longhand_core::Slug;
use longhand_core::annotation::{HighlightChange, HighlightColor, SceneAnnotations};

use super::super::{Doc, OpenDoc};
use super::{ReviewSession, Workspace};
use crate::editor::{SceneEditor, highlight};
use crate::manuscript::ManuscriptDoc;

#[derive(Default)]
pub(super) struct History {
    edits: Vec<(Slug, HighlightChange)>,
    cursor: usize,
}

impl ReviewSession {
    pub(super) fn selected_highlight(&self) -> Option<HighlightColor> {
        let (id, selection) = self.selected_target().ok()?;
        self.content
            .highlights
            .get(&id)?
            .iter()
            .find(|(range, _)| *range == selection)
            .map(|(_, color)| *color)
    }
}

impl Workspace {
    pub(super) fn review_editor(open: &OpenDoc, scene: &Slug, cx: &App) -> Option<Entity<SceneEditor>> {
        if let Doc::Scene(editor) = &open.doc
            && open.scene_id() == Some(scene)
        {
            return Some(editor.clone());
        }
        if let Doc::Manuscript(ManuscriptDoc::Reading(view)) = &open.doc {
            return view.read(cx).mounted_editor(scene);
        }
        None
    }

    pub(in crate::workspace) fn review_highlight_enabled(&self, window: &Window, cx: &App) -> bool {
        self.review_mode
            .open
            .as_ref()
            .is_some_and(|s| s.focus.contains_focused(window, cx))
    }

    pub(super) fn toggle_review_highlighter(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &mut self.review_mode.open else {
            return;
        };
        session.highlighter = !session.highlighter;
        session.painting = false;
        cx.notify();
    }

    pub(super) fn cancel_review_stroke(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.button == MouseButton::Right {
            self.toggle_review_highlighter(cx);
            cx.stop_propagation();
        }
    }

    pub(super) fn finish_review_stroke(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &mut self.review_mode.open else {
            return;
        };
        if event.button != MouseButton::Left || !std::mem::take(&mut session.painting) {
            return;
        }
        if session.range().is_some() {
            self.review_mode_highlight(Some(highlight::pen(cx)), cx);
            if let Some(session) = &mut self.review_mode.open {
                session.selection = session.selection.map(|(_, end)| (end, end));
                self.inspector_dirty = true;
            }
        }
        cx.notify();
    }

    pub(super) fn apply_review_color(&mut self, color: HighlightColor, cx: &mut Context<Self>) {
        let Some(session) = &mut self.review_mode.open else {
            return;
        };
        highlight::remember(color, cx);
        if session.highlighter || session.range().is_none() {
            session.highlighter = true;
        } else {
            self.review_mode_highlight(Some(color), cx);
        }
        cx.notify();
    }

    pub(super) fn review_highlight_color(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let paint = session.highlighter || session.range().is_none();
        let current = if paint {
            Some(highlight::pen(cx))
        } else {
            session.selected_highlight()
        };
        let target = session.selection;
        let ws = cx.weak_entity();
        highlight::choose(current, window, cx, move |color, cx| {
            if let Some(ws) = ws.upgrade() {
                ws.update(cx, |ws, cx| {
                    if ws
                        .review_mode
                        .open
                        .as_ref()
                        .is_some_and(|session| session.selection == target)
                    {
                        ws.apply_review_color(color, cx);
                    }
                });
            }
        });
    }

    pub(super) fn review_mode_highlight(&mut self, choice: Option<HighlightColor>, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        if choice.is_none() && session.range().is_none() {
            return self.toggle_review_highlighter(cx);
        }
        let (scene, range) = match session.selected_target() {
            Ok(target) => target,
            Err(error) => return self.review_message(error, cx),
        };
        if let Err(error) = self.verify_review_target(&scene, &range, cx) {
            return self.review_message(error, cx);
        }
        let Some(file) = self.project.scene(&scene) else { return };
        let mut notes = self.project.annotations(&scene);
        if let Some(change) = notes.highlight(range, file.prose(), highlight::pen(cx), choice) {
            self.save_highlight(&scene, notes, change, cx);
        }
    }

    pub(super) fn erase_review_highlight(&mut self, scene: &Slug, at: usize, cx: &mut Context<Self>) {
        let mut notes = self.project.annotations(scene);
        let Some(change) = notes.erase_highlight(at) else { return };
        if let Err(error) = self.verify_review_target(scene, change.range(), cx) {
            return self.review_message(error, cx);
        }
        self.save_highlight(scene, notes, change, cx);
    }

    pub(in crate::workspace) fn edit_listed_highlight(
        &mut self,
        scene: &Slug,
        id: &str,
        color: Option<HighlightColor>,
        cx: &mut Context<Self>,
    ) {
        if !self.in_review_mode()
            && let Some(editor) = self.panes().filter_map(|pane| pane.open.as_ref())
                .find_map(|open| Self::review_editor(open, scene, cx))
        {
            editor.update(cx, |editor, cx| editor.edit_highlight(id, color, cx));
            return;
        }
        let mut notes = self.project.annotations(scene);
        let Some(change) = notes.edit_highlight(id, color) else { return };
        if self.in_review_mode()
            && let Err(error) = self.verify_review_target(scene, change.range(), cx)
        {
            return self.review_message(error, cx);
        }
        self.save_highlight(scene, notes, change, cx);
    }

    pub(super) fn save_highlight(
        &mut self,
        scene: &Slug,
        notes: SceneAnnotations,
        change: HighlightChange,
        cx: &mut Context<Self>,
    ) {
        if let Err(e) = self.project.set_annotations(scene, notes) {
            return self.review_message(format!("Couldn’t update highlight. {e}"), cx);
        }
        let Some(session) = &mut self.review_mode.open else {
            self.sync_review_scene(scene, cx);
            return;
        };
        let message = if change.removed() {
            "Highlight removed."
        } else {
            "Highlight saved."
        };
        let history = &mut session.highlights;
        history.edits.truncate(history.cursor);
        history.edits.push((scene.clone(), change));
        history.cursor += 1;
        self.sync_review_scene(scene, cx);
        self.review_message(message, cx);
    }

    pub(super) fn replay_highlight(&mut self, undo: bool, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let history = &session.highlights;
        let ix = if undo {
            history.cursor.checked_sub(1)
        } else {
            Some(history.cursor)
        };
        let Some((scene, change)) = ix.and_then(|ix| history.edits.get(ix)) else {
            return self.review_message(
                if undo {
                    "No highlight to undo."
                } else {
                    "No highlight to redo."
                },
                cx,
            );
        };
        if let Err(error) = self.verify_review_target(scene, change.range(), cx) {
            return self.review_message(error, cx);
        }
        let mut notes = self.project.annotations(scene);
        if !change.replay(&mut notes, undo) {
            return self.review_message("The highlight changed. Reopen Highlights.", cx);
        }
        if let Err(e) = self.project.set_annotations(scene, notes) {
            return self.review_message(format!("Couldn’t update highlight. {e}"), cx);
        }
        let scene = scene.clone();
        let Some(session) = &mut self.review_mode.open else {
            return;
        };
        if undo {
            session.highlights.cursor -= 1;
        } else {
            session.highlights.cursor += 1;
        }
        self.sync_review_scene(&scene, cx);
        self.review_message(
            if undo {
                "Highlight change undone."
            } else {
                "Highlight change redone."
            },
            cx,
        );
    }
}

pub(super) fn highlights(
    row: &Row,
    line: &Line,
    selected: Range<usize>,
    saved: &[(Range<usize>, HighlightColor)],
    marks: &[(Range<usize>, MarkKind)],
    colors: &ReviewColors,
    theme: &Theme,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let from = line.point.byte;
    let mut result = Vec::new();
    for (range, style) in &row.styles {
        let start = range.start.max(from);
        let end = range.end.min(line.end);
        if start >= end {
            continue;
        }
        let mut cuts = vec![start, end];
        for span in saved.iter().map(|(r, _)| r).chain(marks.iter().map(|(r, _)| r)).chain([&selected]) {
            cuts.extend([span.start.clamp(start, end), span.end.clamp(start, end)]);
        }
        cuts.sort_unstable();
        cuts.dedup();
        for (&s, &e) in cuts.iter().zip(cuts.iter().skip(1)) {
            if e <= s {
                continue;
            }
            let mut style = *style;
            if let Some((_, color)) = saved.iter().rev().find(|(r, _)| r.contains(&s)) {
                let ink = highlight::ink(*color, theme);
                style.background_color = Some(if selected.contains(&s) {
                    colors.selection.blend(ink.opacity(0.55))
                } else {
                    ink.opacity(0.32)
                });
            } else if selected.contains(&s) {
                style.background_color = Some(colors.selection);
            } else if let Some((_, kind)) = marks.iter().find(|(r, _)| r.contains(&s)) {
                let (bg, underline) = match kind {
                    MarkKind::Comment => (theme.info.opacity(0.18), None),
                    MarkKind::Suggestion => (theme.success.opacity(0.18), Some(theme.success)),
                    MarkKind::Finding => (theme.danger.opacity(0.16), Some(theme.danger)),
                    MarkKind::Todo => (theme.warning.opacity(0.28), None),
                    MarkKind::Provisional => (theme.cyan.opacity(0.24), None),
                    MarkKind::Revision => (theme.accent.opacity(0.22), Some(theme.accent)),
                };
                style.background_color = Some(bg);
                if let Some(color) = underline {
                    style.underline = Some(UnderlineStyle {
                        thickness: px(1.5),
                        color: Some(color),
                        wavy: false,
                    });
                }
            }
            result.push((s - from..e - from, style));
        }
    }
    result
}
