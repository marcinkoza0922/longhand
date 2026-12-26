//! Keyboard and pointer controls for Review mode, scoped to Review pane focus.

use gpui_kit::*;

use super::book::JumpKind;
use super::{Place, ReviewSession, Workspace};
use crate::picker::{Picker, PickerItem};

impl ReviewSession {
    pub(super) fn follow(&mut self, n: usize) {
        if let Some(&row) = self.content.notes.get(&n) {
            self.returns.push(self.pages.top());
            self.jump(Place { row, byte: 0 });
        }
    }

    fn extend(&mut self, right: bool) {
        let (from, mut at) = self.selection.unwrap_or_else(|| {
            let top = self.pages.top();
            let first_prose = self
                .content
                .rows
                .iter()
                .enumerate()
                .skip(top.row)
                .find(|(_, r)| r.passage.is_some())
                .map_or(top, |(row, _)| Place {
                    row,
                    byte: if row == top.row { top.byte } else { 0 },
                });
            (first_prose, first_prose)
        });
        let Some(row) = self.content.rows.get(at.row) else {
            return;
        };
        if right {
            if let Some(c) = row.text.get(at.byte..).and_then(|s| s.chars().next()) {
                at.byte += c.len_utf8();
            } else if at.row + 1 < self.content.rows.len() {
                at = Place {
                    row: at.row + 1,
                    byte: 0,
                };
            }
        } else if at.byte > 0 {
            at.byte = row.text.floor_char_boundary(at.byte - 1);
        } else if let Some(i) = at.row.checked_sub(1) {
            at = Place {
                row: i,
                byte: self.content.rows.get(i).map_or(0, |r| r.text.len()),
            };
        }
        let clamped = self.content.clamp_to_scene(from, at);
        self.selection = Some((from, clamped));
        let end = self.pages.lines.get(self.pages.first + self.pages.count);
        if clamped < self.pages.top() || end.is_some_and(|line| line.point <= clamped) {
            self.pages.reveal(clamped);
        }
    }

    fn chapter(&mut self, next: bool) {
        let row = self.pages.top().row;
        let chapters = &self.content.chapters;
        let item = if next {
            chapters.iter().find(|(_, i)| *i > row)
        } else {
            chapters.iter().rfind(|(_, i)| *i < row)
        };
        if let Some((_, row)) = item {
            self.jump(Place { row: *row, byte: 0 });
        }
    }
}

impl Workspace {
    pub(super) fn review_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if (key.modifiers.control || key.modifiers.platform) && !key.modifiers.alt && matches!(key.key.as_str(), "z" | "y") {
            self.replay_highlight(key.key == "z" && !key.modifiers.shift, cx);
            cx.stop_propagation();
            return;
        }
        if key.modifiers.control || key.modifiers.platform || key.modifiers.alt {
            return;
        }
        let value = match key.key.as_str() {
            "h" if key.modifiers.shift => "highlight-color",
            "left" if key.modifiers.shift => "extend-left",
            "right" if key.modifiers.shift => "extend-right",
            "space" if key.modifiers.shift => "pageup",
            "f10" if key.modifiers.shift => "context-menu",
            "contextmenu" | "menu" => "context-menu",
            other => other,
        };
        if self.review_action(value, window, cx) {
            cx.stop_propagation();
        }
    }

    pub(super) fn review_action(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(session) = &mut self.review_mode.open else {
            return false;
        };
        match key {
            "escape" if session.highlighter => self.toggle_review_highlighter(cx),
            "escape" | "close" => self.leave_review_mode(window, cx),
            "left" | "pageup" | "right" | "pagedown" | "space" => {
                session.pages.turn(matches!(key, "right" | "pagedown" | "space"));
                session.selection = None;
                self.inspector_dirty = true;
            }
            "down" | "j" | "up" | "k" => {
                let amount = if matches!(key, "down" | "j") { 1. } else { -1. };
                session.scroll(session.pages.height * amount);
                session.selection = None;
                self.inspector_dirty = true;
            }
            "extend-right" | "extend-left" => {
                session.extend(key == "extend-right");
                self.inspector_dirty = true;
            }
            "home" => {
                session.jump(Place::default());
                self.inspector_dirty = true;
            }
            "end" => {
                session.pages.first = session.pages.lines.len().saturating_sub(session.pages.count);
                session.pages.offset = px(0.);
                session.selection = None;
                self.inspector_dirty = true;
            }
            "]" | "[" => {
                session.chapter(key == "]");
                self.inspector_dirty = true;
            }
            "s" => {
                session.settings.continuous = !session.settings.continuous;
                self.persist_review_settings(cx);
            }
            "marks" => {
                session.settings.show_marks = !session.settings.show_marks;
                self.persist_review_settings(cx);
            }
            "-" => {
                session.settings.size = session.settings.size.saturating_sub(2).max(14);
                self.persist_review_settings(cx);
            }
            "+" | "=" => {
                session.settings.size = (session.settings.size + 2).min(40);
                self.persist_review_settings(cx);
            }
            "f" => self.review_pick_font(window, cx),
            "z" => self.review_pick_size(window, cx),
            "w" => self.review_pick_margins(window, cx),
            "p" => self.review_pick_theme(window, cx),
            "backspace" => {
                if let Some(p) = session.returns.pop() {
                    session.jump(p);
                    self.inspector_dirty = true;
                }
            }
            "h" => self.review_mode_highlight(None, cx),
            "highlight-color" => self.review_highlight_color(window, cx),
            "c" => self.review_mode_feedback(crate::sheet::FeedbackAction::Comment,window, cx),
            "g" => self.review_mode_feedback(crate::sheet::FeedbackAction::Suggest,window, cx),
            "d" => self.review_mode_feedback(crate::sheet::FeedbackAction::Report,window, cx),
            "enter" | "e" => self.edit_passage(None, window, cx),
            "m" => self.review_mode_highlights(window, cx),
            "t" => self.review_jump_to(window, cx),
            "n" => self.review_notes_picker(window, cx),
            "context-menu" => self.show_review_context_menu(window.mouse_position(), window, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    fn review_jump_to(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        if session.content.jump_targets.is_empty() {
            return self.review_message("Nothing included in the manuscript yet.", cx);
        }
        let items: Vec<PickerItem> = session
            .content
            .jump_targets
            .iter()
            .map(|target| {
                let label = match target.kind {
                    JumpKind::Division => target.label.clone(),
                    JumpKind::Chapter => target.label.clone(),
                    JumpKind::Scene => format!("  {}", target.label),
                };
                PickerItem::new(label).detail(target.detail.clone())
            })
            .collect();
        let rows: Vec<usize> = session.content.jump_targets.iter().map(|t| t.row).collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Jump to…",
            items,
            move |index, window, cx| {
                this.update(cx, |ws, cx| {
                    if let Some(session) = &mut ws.review_mode.open
                        && let Some(&row) = rows.get(index)
                    {
                        session.jump(Place { row, byte: 0 });
                        session.focus.focus(window, cx);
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

    fn review_notes_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        if session.content.notes.is_empty() {
            return self.review_message("No footnotes in this manuscript.", cx);
        }
        let items: Vec<PickerItem> = session
            .content
            .notes
            .keys()
            .map(|n| PickerItem::new(format!("Note {n}")))
            .collect();
        let numbers: Vec<usize> = session.content.notes.keys().copied().collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Footnotes",
            items,
            move |index, window, cx| {
                this.update(cx, |ws, cx| {
                    if let Some(session) = &mut ws.review_mode.open
                        && let Some(&n) = numbers.get(index)
                    {
                        session.follow(n);
                        session.focus.focus(window, cx);
                        cx.notify();
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }
}
