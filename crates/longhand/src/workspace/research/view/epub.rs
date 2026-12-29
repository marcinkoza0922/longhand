//! Reading a reflowable EPUB inside a Notes or Research pane.
use super::*;
use crate::picker::{Picker, PickerItem};
use research::epub::{Book, Destination};
use std::collections::BTreeMap;
use std::ops::Range;

mod render;

const DEFAULT_SIZE: u8 = 18;
const MIN_SIZE: u8 = 12;
const MAX_SIZE: u8 = 36;

#[derive(serde::Serialize, serde::Deserialize)]
struct Position {
    digest: String,
    section: usize,
    paragraph: usize,
    size: u8,
}

pub(super) enum Reader {
    Opening,
    Failed(String),
    Ready(Box<Reading>),
}

pub(super) struct Reading {
    book: Arc<Book>,
    pictures: BTreeMap<String, Arc<RenderImage>>,
    section: usize,
    size: u8,
    list: ListState,
    found: Option<(usize, Range<usize>)>,
    searching: bool,
    message: String,
}

impl Reading {
    fn new(
        book: Book,
        pictures: BTreeMap<String, Arc<RenderImage>>,
        saved: Option<Position>,
    ) -> Self {
        let mut reading = Self {
            book: Arc::new(book),
            pictures,
            section: 0,
            size: DEFAULT_SIZE,
            list: ListState::new(0, ListAlignment::Top, px(800.)),
            found: None,
            searching: false,
            message: String::new(),
        };
        if let Some(saved) = saved
            && saved.digest == reading.book.digest()
            && reading
                .book
                .sections()
                .get(saved.section)
                .is_some_and(|s| saved.paragraph < s.paragraphs().len())
        {
            reading.size = saved.size.clamp(MIN_SIZE, MAX_SIZE);
            reading.go(saved.section, saved.paragraph, None);
        } else {
            reading.go(0, 0, None);
        }
        reading
    }

    pub(super) fn go(&mut self, section: usize, paragraph: usize, found: Option<Range<usize>>) {
        let Some(part) = self.book.sections().get(section) else {
            return;
        };
        self.section = section;
        self.found = found.map(|range| (paragraph, range));
        self.message.clear();
        // Estimate three lines per paragraph until a row is measured.
        self.list
            .reset_with_uniform_height(part.paragraphs().len(), px(f32::from(self.size) * 4.8));
        self.list.scroll_to(ListOffset {
            item_ix: paragraph,
            offset_in_item: px(0.),
        });
    }

    fn change_size(&mut self, size: u8) {
        self.size = size.clamp(MIN_SIZE, MAX_SIZE);
        self.list.remeasure();
    }

    fn scroll(&mut self, down: bool) {
        let bounds = self.list.viewport_bounds();
        let first = self.list.logical_scroll_top();
        if down
            && self
                .list
                .bounds_for_item(self.list.item_count().saturating_sub(1))
                .is_some_and(|last| last.bottom() <= bounds.bottom())
        {
            self.go(self.section + 1, 0, None);
        } else if !down && first.item_ix == 0 && first.offset_in_item <= px(0.) && self.section > 0
        {
            self.go(self.section - 1, 0, None);
            self.list.scroll_to_end();
        } else {
            let distance = bounds.size.height * 0.9;
            self.list.scroll_by(if down { distance } else { -distance });
        }
    }
}

impl ResearchView {
    pub(super) fn epub_busy(&self) -> bool {
        matches!(&self.epub, Some(Reader::Ready(reader)) if reader.searching)
    }

    fn epub_state_key(&self) -> String {
        format!(
            "epub-{}",
            self.identity
                .map_or_else(|| self.path.clone(), |id| id.to_string())
        )
    }

    pub(super) fn remember_epub(&self, states: &mut BTreeMap<String, toml::Table>) {
        let Some(Reader::Ready(reader)) = &self.epub else {
            return;
        };
        let position = Position {
            digest: reader.book.digest().into(),
            section: reader.section,
            paragraph: reader
                .list
                .logical_scroll_top()
                .item_ix
                .min(reader.list.item_count().saturating_sub(1)),
            size: reader.size,
        };
        if let Ok(table) = toml::Table::try_from(position) {
            states.insert(self.epub_state_key(), table);
        }
    }

    pub(super) fn release_epub(&mut self, cx: &mut App) {
        if let Some(Reader::Ready(reader)) = self.epub.take() {
            for picture in reader.pictures.into_values() {
                cx.drop_image(picture, None);
            }
        }
    }

    pub(super) fn open_epub(&mut self, ws: &Workspace, cx: &mut Context<Self>) {
        let saved = ws
            .view_states
            .get(&self.epub_state_key())
            .and_then(|t| t.clone().try_into().ok());
        self.epub = Some(Reader::Opening);
        let (root, path, cancel) = (self.root.clone(), self.path.clone(), self.cancel.clone());
        let task = cx.background_spawn(async move {
            let mut book = Book::open(&root, &path, &cancel)?;
            let pictures = book
                .take_pictures()
                .into_iter()
                .map(|(path, mut data)| {
                    for pixel in data.pixels_mut() {
                        pixel.0.swap(0, 2);
                    }
                    (
                        path,
                        Arc::new(RenderImage::new(vec![image::Frame::new(data)])),
                    )
                })
                .collect();
            Ok::<_, longhand_core::Error>((book, pictures))
        });
        self.preview = Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            // The document may have closed.
            this.update(cx, |view, cx| {
                view.epub = Some(match result {
                    Ok((book, pictures)) => {
                        Reader::Ready(Box::new(Reading::new(book, pictures, saved)))
                    }
                    Err(e) => {
                        view.show_details = true;
                        Reader::Failed(e.to_string())
                    }
                });
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn epub_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key != "/"
            && !event.keystroke.modifiers.modified()
            && self.epub_command(&event.keystroke.key, window, cx)
        {
            cx.stop_propagation();
        }
    }

    pub(super) fn epub_command(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(Reader::Ready(reader)) = &mut self.epub else {
            return false;
        };
        let count = reader.book.sections().len();
        match key {
            "left" if reader.section > 0 => reader.go(reader.section - 1, 0, None),
            "right" => reader.go(reader.section + 1, 0, None),
            "home" => reader.go(0, 0, None),
            "end" => reader.go(count - 1, 0, None),
            "pageup" | "pagedown" => reader.scroll(key == "pagedown"),
            "up" | "down" => reader.list.scroll_by(px(
                f32::from(reader.size) * if key == "up" { -1.6 } else { 1.6 }
            )),
            "-" => reader.change_size(reader.size - 2),
            "=" | "+" => reader.change_size(reader.size + 2),
            "0" => reader.change_size(DEFAULT_SIZE),
            "o" => Self::epub_picker("Contents", reader.book.contents(), window, cx),
            "g" | "/" if !reader.searching => self.epub_prompt(key == "g", count, window, cx),
            "escape" if reader.found.is_some() || !reader.message.is_empty() => {
                self.matches.clear();
                reader.found = None;
                reader.message.clear();
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    fn epub_prompt(&self, jump: bool, count: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (title, label, button) = if jump {
            ("Go to section", format!("Section (1–{count}) *"), "Go")
        } else {
            ("Find in EPUB", "Text *".into(), "Find")
        };
        let view = cx.entity().downgrade();
        // The workspace owns the same prompt used for PDF page jumps.
        self.workspace
            .update(cx, |ws, cx| {
                ws.prompt(
                    title,
                    label,
                    String::new(),
                    button,
                    move |_, input, window, cx| {
                        let value = input.trim();
                        if jump {
                            let section = value
                                .parse::<usize>()
                                .ok()
                                .filter(|n| (1..=count).contains(n))
                                .ok_or_else(|| format!("Enter a section from 1 to {count}."))?;
                            view.update(cx, |v, cx| {
                                if let Some(Reader::Ready(reader)) = &mut v.epub {
                                    reader.go(section - 1, 0, None);
                                    cx.notify();
                                }
                            })
                            .ok();
                        } else {
                            if value.is_empty() {
                                return Err("Enter text to find.".into());
                            }
                            view.update(cx, |v, cx| v.find_epub(value.into(), window, cx))
                                .ok();
                        }
                        Ok(())
                    },
                    window,
                    cx,
                );
            })
            .ok();
    }

    fn find_epub(&mut self, query: String, window: &Window, cx: &mut Context<Self>) {
        let Some(Reader::Ready(reader)) = &mut self.epub else {
            return;
        };
        self.matches.clear();
        reader.searching = true;
        reader.message.clear();
        let book = reader.book.clone();
        let cancel = self.cancel.clone();
        let task = cx.background_spawn(async move { book.find(&query, &cancel) });
        self.preview = Some(cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            // Never open a picker over the writer's draft after a focus change.
            this.update_in(cx, |view, window, cx| {
                let Some(Reader::Ready(reader)) = &mut view.epub else {
                    return;
                };
                reader.searching = false;
                match result {
                    Err(e) => reader.message = e.to_string(),
                    Ok(rows) if view.focus.is_focused(window) => {
                        view.show_matches(rows.into_iter().map(search::Hit::Epub).collect(), window, cx)
                    }
                    Ok(_) => reader.message = "Return to the EPUB and choose Find… again.".into(),
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn epub_picker(
        title: &'static str,
        rows: &[Destination],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity().downgrade();
        let items = rows
            .iter()
            .map(|d| {
                PickerItem::new(d.label().to_owned()).detail(format!("Section {}", d.section() + 1))
            })
            .collect();
        let targets: Vec<_> = rows
            .iter()
            .map(|d| (d.section(), d.paragraph(), d.found()))
            .collect();
        Picker::open(
            title,
            items,
            move |i, _, cx| {
                if let Some((section, paragraph, found)) = targets.get(i) {
                    // The document may have closed with the picker open.
                    view.update(cx, |v, cx| {
                        if let Some(Reader::Ready(reader)) = &mut v.epub {
                            reader.go(*section, *paragraph, found.clone());
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
            window,
            cx,
        );
    }
}
