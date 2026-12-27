//! Page turns and scrolling share measured line breaks sized to the center
//! pane. Margins use explicit em-based column measures so every choice
//! visibly changes line length.

use gpui_kit::*;
use longhand_core::num::LossyFrom;

use super::{MARGINS, Place, ReadingSession};

/// Chrome inside Reading mode: top bar (36) + progress (3) + bottom bar (36) + vertical padding (32).
const CHROME_HEIGHT: Pixels = px(107.);
const HORIZONTAL_PADDING: Pixels = px(48.);

#[derive(Default)]
pub(super) struct Pages {
    pub lines: Vec<Line>,
    pub first: usize,
    pub count: usize,
    pub height: Pixels,
    pub width: Pixels,
    pub offset: Pixels,
    pub font: SharedString,
}

pub(super) struct Line {
    pub point: Place,
    pub end: usize,
}

impl Pages {
    pub fn top(&self) -> Place {
        self.lines
            .get(self.first)
            .map_or_else(Place::default, |line| line.point)
    }

    pub fn reveal(&mut self, point: Place) {
        self.first = self.lines.partition_point(|l| l.point <= point).saturating_sub(1);
        self.offset = px(0.);
    }

    pub fn scroll(&mut self, amount: Pixels) {
        let total = self.offset + amount;
        let delta = (total / self.height).floor();
        let last = self.lines.len().saturating_sub(self.count);
        let next = f32::lossy_from(self.first) + delta;
        self.first = usize::lossy_from(next).min(last);
        self.offset = if next < 0. || self.first == last {
            px(0.)
        } else {
            total - self.height * delta
        };
    }

    pub fn turn(&mut self, next: bool) {
        if next {
            if self.first + self.count < self.lines.len() {
                self.first += self.count;
            }
        } else {
            self.first = self.first.saturating_sub(self.count);
        }
        self.offset = px(0.);
    }
}

impl ReadingSession {
    pub(super) fn layout(&mut self, pane_width: Pixels, pane_height: Pixels, window: &Window) {
        let font: SharedString = self
            .settings
            .font
            .clone()
            .unwrap_or_else(|| crate::assets::BOOK_FONT.to_owned())
            .into();
        let size = px(f32::from(self.settings.size));
        let height = (size * 1.55).ceil();
        let ems = MARGINS
            .get(usize::from(self.settings.margins))
            .map_or(36., |(_, m)| *m);
        let available = (pane_width - HORIZONTAL_PADDING).max(px(160.));
        let width = (size * ems).min(available).max(px(160.));
        let pages = &mut self.pages;
        let count = usize::lossy_from((pane_height - CHROME_HEIGHT) / height).max(1);
        pages.count = count;
        if (pages.width, pages.height, &pages.font) != (width, height, &font) {
            self.pending.get_or_insert_with(|| pages.top());
            pages.height = height;
            pages.width = width;
            pages.font = font.clone();
            pages.lines.clear();
            let base = TextStyle {
                font_family: font,
                ..Default::default()
            };
            for (row, p) in self.content.rows.iter().enumerate() {
                if row > 0 && p.delimiter.is_none() {
                    let previous = row - 1;
                    if let Some(prev) = self.content.rows.get(previous)
                        && prev.delimiter.is_none()
                    {
                        let byte = prev.text.len();
                        pages.lines.push(Line {
                            point: Place { row: previous, byte },
                            end: byte,
                        });
                    }
                }
                if p.delimiter.is_some() || p.figure.is_some() {
                    pages.lines.push(Line {
                        point: Place { row, byte: 0 },
                        end: 0,
                    });
                    continue;
                }
                let runs: Vec<_> = p
                    .styles
                    .iter()
                    .map(|(r, s)| base.clone().highlight(*s).to_run(r.len()))
                    .collect();
                let Ok(shaped) = window
                    .text_system()
                    .shape_text(p.text.clone().into(), size, &runs, Some(width), None)
                else {
                    pages.lines.push(Line {
                        point: Place { row, byte: 0 },
                        end: p.text.len(),
                    });
                    continue;
                };
                let mut start = 0;
                for line in shaped {
                    let mut byte = start;
                    let wraps = line.wrap_boundaries().iter().filter_map(|boundary| {
                        Some(line.runs().get(boundary.run_ix)?.glyphs.get(boundary.glyph_ix)?.index)
                    });
                    for stop in wraps.chain([line.len()]) {
                        let end = start + stop;
                        pages.lines.push(Line {
                            point: Place { row, byte },
                            end,
                        });
                        byte = end;
                    }
                    start += line.len() + 1;
                }
            }
        }
        if let Some(point) = self.pending.take() {
            pages.reveal(point);
        }
        if !self.settings.continuous {
            pages.offset = px(0.);
        }
    }

    pub fn scroll(&mut self, amount: Pixels) {
        if self.settings.continuous {
            self.pages.scroll(amount);
        } else {
            self.pages.turn(amount > px(0.));
        }
    }
}
