//! Keyboard and pointer controls shared by the three editor presets.

use gpui_kit::*;
use longhand_core::annotation::Kind;
use longhand_core::scene::SceneStatus;

use super::{Place, Reader, Workspace};
use crate::picker::{Picker, PickerItem};

const STATUSES: &[(Option<SceneStatus>, &str)] = &[
    (None, "All statuses"),
    (Some(SceneStatus::Outline), "Outline and up"),
    (Some(SceneStatus::Draft), "Draft and up"),
    (Some(SceneStatus::Revised), "Revised and up"),
    (Some(SceneStatus::Final), "Final only"),
];

impl Reader {
    pub(super) fn status(&self) -> &'static str {
        STATUSES
            .iter()
            .find(|(s, _)| *s == self.settings.status)
            .map_or("All statuses", |(_, label)| *label)
    }

    pub(super) fn follow(&mut self, n: usize) {
        if let Some(&row) = self.content.notes.get(&n) {
            self.returns.push(self.pages.top());
            self.jump(Place { row, byte: 0 });
            self.controls = true;
        }
    }

    fn extend(&mut self, right: bool) {
        let (from, mut at) = self.selection.unwrap_or_else(|| {
            let p = self.pages.top();
            (p, p)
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
        self.selection = Some((from, at));
        let end = self.pages.lines.get(self.pages.first + self.pages.count);
        if at < self.pages.top() || end.is_some_and(|line| line.point <= at) {
            self.pages.reveal(at);
        }
        self.controls = true;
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
    pub(super) fn reader_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let value = match key.key.as_str() {
            "left" if key.modifiers.shift => "extend-left",
            "right" if key.modifiers.shift => "extend-right",
            "space" if key.modifiers.shift => "pageup",
            other => other,
        };
        if self.reader_action(value, window, cx) {
            cx.stop_propagation();
        }
    }

    pub(super) fn reader_action(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(reader) = &mut self.reader.open else {
            return false;
        };
        let settings = &mut reader.settings;
        match key {
            "escape" => self.leave_reader(window, cx),
            "tab" => {
                reader.controls = !reader.controls;
                reader.message = None;
            }
            "left" | "pageup" | "right" | "pagedown" | "space" => {
                reader.pages.turn(matches!(key, "right" | "pagedown" | "space"));
                reader.selection = None;
                reader.message = None;
                reader.controls = false;
            }
            "down" | "j" | "up" | "k" => {
                let amount = if matches!(key, "down" | "j") { 1. } else { -1. };
                reader.scroll(reader.pages.height * amount);
                reader.selection = None;
            }
            "extend-right" | "extend-left" => reader.extend(key == "extend-right"),
            "home" => reader.jump(Place::default()),
            "end" => {
                reader.pages.first = reader.pages.lines.len().saturating_sub(reader.pages.count);
                reader.pages.offset = px(0.);
                reader.selection = None;
            }
            "]" | "[" => reader.chapter(key == "]"),
            "s" => settings.continuous = !settings.continuous,
            "f" => settings.sans = !settings.sans,
            "-" => settings.size = settings.size.saturating_sub(2).max(14),
            "+" | "=" => settings.size = (settings.size + 2).min(40),
            "w" => settings.margins = (settings.margins + 1) % 3,
            "p" => settings.paper = (settings.paper + 1) % 3,
            "backspace" => {
                if let Some(p) = reader.returns.pop() {
                    reader.jump(p);
                }
            }
            "b" => self.mark_reader(Kind::Bookmark, window, cx),
            "h" => self.mark_reader(Kind::ReaderHighlight, window, cx),
            "c" => self.mark_reader(Kind::Comment, window, cx),
            "enter" | "e" => self.edit_passage(None, window, cx),
            "m" => self.reader_marks(window, cx),
            "o" => {
                if let Err(e) = self.external_copy(cx) {
                    self.reader_message(e.to_string(), cx);
                }
            }
            "r" => self.reload_reader(None, window, cx),
            "i" | "t" | "n" => self.reader_picker(key, window, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    fn reload_reader(&mut self, status: Option<Option<SceneStatus>>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reader) = &self.reader.open else { return };
        let mut settings = reader.settings();
        if let Some(new) = status {
            settings.status = new;
        }
        if let Err(error) = self.compile_reader(reader.book.clone(), settings, true, window, cx) {
            self.reader_message(error, cx);
        }
    }

    fn reader_picker(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = &self.reader.open else { return };
        let status = key == "i";
        let notes = key == "n";
        let (label, items): (_, Vec<_>) = if status {
            (
                "Include scenes",
                STATUSES.iter().map(|(_, label)| PickerItem::new(*label)).collect(),
            )
        } else if notes {
            (
                "Footnotes",
                r.content
                    .notes
                    .keys()
                    .map(|n| PickerItem::new(format!("Note {n}")))
                    .collect(),
            )
        } else {
            (
                "Contents",
                r.content
                    .chapters
                    .iter()
                    .map(|(text, _)| PickerItem::new(text.clone()))
                    .collect(),
            )
        };
        if items.is_empty() {
            return self.reader_message(format!("No {} in this selection.", label.to_lowercase()), cx);
        }
        let this = cx.entity().downgrade();
        Picker::open(
            label,
            items,
            move |index, window, cx| {
                // The workspace can close while its picker is open.
                this.update(cx, |ws, cx| {
                    if status {
                        ws.reload_reader(STATUSES.get(index).map(|(s, _)| *s), window, cx);
                    } else if let Some(r) = &mut ws.reader.open {
                        if notes {
                            r.follow(index + 1);
                        } else if let Some((_, row)) = r.content.chapters.get(index) {
                            r.jump(Place { row: *row, byte: 0 });
                        }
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
