//! Reader mode temporarily replaces the workspace's rendering. Both panes,
//! their editors, undo histories, focus and layout stay alive underneath.

use std::collections::BTreeMap;
use std::ops::Range;

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::annotation::Anchor;
use longhand_core::manuscript::sample::{Sample, Selection};
use longhand_core::scene::SceneStatus;
use serde::{Deserialize, Serialize};

use super::Workspace;
use crate::binder::BinderRef;
use book::{Content, Point as Place};
use pages::Pages;

mod book;
mod marks;
mod navigation;
mod pages;
mod render;
#[cfg(test)]
mod tests;

actions!(workspace, [ReaderMode]);

#[derive(Default)]
pub(super) struct State {
    open: Option<Reader>,
    back: Option<(BinderRef, Option<Slug>)>,
    copies: Vec<tempfile::TempPath>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Settings {
    size: u8,
    sans: bool,
    margins: u8,
    paper: u8,
    continuous: bool,
    status: Option<SceneStatus>,
    place: Option<(Slug, Anchor)>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            size: 21,
            sans: false,
            margins: 1,
            paper: 0,
            continuous: false,
            status: None,
            place: None,
        }
    }
}

struct Reader {
    book: Option<Slug>,
    sample: Sample,
    content: Content,
    settings: Settings,
    pages: Pages,
    pending: Option<Place>,
    selection: Option<(Place, Place)>,
    returns: Vec<Place>,
    controls: bool,
    stale: bool,
    message: Option<String>,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}

fn key(book: Option<&Slug>) -> String {
    book.map_or_else(|| "reader".into(), |id| format!("reader:{id}"))
}

impl Reader {
    fn range(&self) -> Option<Range<Place>> {
        let (start, end) = self.selection?;
        (start != end).then_some(start.min(end)..start.max(end))
    }

    fn jump(&mut self, point: Place) {
        self.selection = None;
        self.pending = Some(point);
        self.message = None;
    }

    fn settings(&self) -> Settings {
        let mut saved = self.settings.clone();
        let start = self.pending.unwrap_or_else(|| self.pages.top());
        for (i, row) in self.content.rows.iter().enumerate().skip(start.row) {
            let Some((id, _)) = &row.passage else { continue };
            let Some(source) = self.content.sources.get(id) else {
                continue;
            };
            let at = if i == start.row { start.byte } else { 0 };
            let end = row.text.floor_char_boundary((at + 64).min(row.text.len()));
            if let Some(span) = row.source(at..end) {
                saved.place = Some((id.clone(), Anchor::new(source, span)));
                break;
            }
        }
        saved
    }

    fn resume(&mut self) {
        if let Some((id, anchor)) = &self.settings.place
            && let Some(source) = self.content.sources.get(id)
        {
            let at = anchor.locate(source).map_or(anchor.hint, |r| r.start);
            self.pending = self.content.locate(id, at);
        }
    }
}

impl Workspace {
    pub(crate) fn in_reader(&self) -> bool {
        self.reader.open.is_some()
    }

    pub(super) fn save_reader_place(&self, states: &mut BTreeMap<String, toml::Table>) {
        if let Some(reader) = &self.reader.open
            && let Ok(table) = toml::Table::try_from(reader.settings())
        {
            states.insert(key(reader.book.as_ref()), table);
        }
    }

    pub(super) fn reader_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(reader) = &mut self.reader.open {
            reader.stale = true;
            reader.controls = true;
            reader.message = Some("The draft changed. Refresh, then select your passage again.".into());
            cx.notify();
        }
    }

    pub(super) fn on_reader(&mut self, _: &ReaderMode, window: &mut Window, cx: &mut Context<Self>) {
        self.with_destination(window, cx, |this, book, window, cx| {
            this.start_reader(book, false, window, cx)
        });
    }

    fn start_reader(&mut self, book: Option<Slug>, resume: bool, window: &mut Window, cx: &mut Context<Self>) {
        let settings = self
            .view_states
            .get(&key(book.as_ref()))
            .cloned()
            .and_then(|table| table.try_into::<Settings>().ok())
            .unwrap_or_default();
        if let Err(message) = self.compile_reader(book, settings, resume, window, cx) {
            self.report(format!("Couldn’t open Reader mode. {message}").into(), cx);
        }
    }

    fn compile_reader(
        &mut self,
        book: Option<Slug>,
        mut settings: Settings,
        resume: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.save_both(cx)?;
        self.refresh_from_disk(window, cx);
        settings.size = settings.size.clamp(14, 40);
        settings.margins %= 3;
        settings.paper %= 3;
        let selection = Selection {
            min_status: settings.status,
            ..Default::default()
        };
        let sample = Sample::new(&self.project, book.as_ref(), &selection).map_err(|e| e.to_string())?;
        let content = Content::compile(&self.project, &sample);
        let previous = match &self.reader.open {
            Some(reader) => reader.previous.clone(),
            None => window.focused(cx),
        };
        let mut reader = Reader {
            book,
            sample,
            content,
            settings,
            focus: cx.focus_handle(),
            previous,
            controls: true,
            message: None,
            selection: None,
            pending: None,
            pages: Pages::default(),
            stale: false,
            returns: Vec::new(),
        };
        reader.resume();
        if !resume
            && let Some(BinderRef::Section(id)) = self.pane.target()
            && Some(id) != reader.book.as_ref()
        {
            let mut scenes = self.project.structure.scenes_in(id);
            if let Some(place) = scenes.find_map(|scene| reader.content.locate(scene, 0)) {
                let start = reader
                    .content
                    .rows
                    .iter()
                    .take(place.row)
                    .rposition(|p| p.passage.is_some())
                    .map_or(0, |i| i + 1);
                reader.jump(Place { row: start, byte: 0 });
            } else {
                reader.message = Some("This section has no written scenes in the selected statuses.".into());
            }
        } else if let Some(id) = self.open_scene_id().filter(|_| !resume) {
            if !reader.content.sources.contains_key(id) {
                reader.message = Some(
                    if self.project.structure.section_of(id).is_none() {
                        "This scene is unplaced. Place it in the book to include it."
                    } else if self.project.scene(id).is_some_and(|s| s.prose().trim().is_empty()) {
                        "This scene is empty. Reader mode shows written scenes."
                    } else {
                        "This scene is excluded. Choose All statuses to include it."
                    }
                    .into(),
                );
            } else if reader.settings.place.is_none() {
                let cursor = self.annotated_editor(cx).map_or(0, |e| e.read(cx).cursor(cx));
                if cursor > 0 {
                    reader.pending = reader.content.locate(id, cursor);
                }
            }
        }
        if reader.content.rows.is_empty() {
            reader.message = Some("No written scenes here. Check the statuses or place a scene in the book.".into());
        }
        reader.focus.focus(window, cx);
        self.reader.open = Some(reader);
        self.reader.back = None;
        cx.refresh_windows();
        Ok(())
    }

    fn reader_message(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        if let Some(reader) = &mut self.reader.open {
            reader.controls = true;
            reader.message = Some(text.into());
            cx.notify();
        }
    }

    fn leave_reader(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reader) = self.reader.open.take() else { return };
        if let Ok(table) = toml::Table::try_from(reader.settings()) {
            self.view_states.insert(key(reader.book.as_ref()), table);
        }
        if let Some(previous) = reader.previous {
            previous.focus(window, cx);
        } else {
            self.focus_open(window, cx);
        }
        self.persist_ui_state(cx);
        cx.refresh_windows();
    }

    pub(super) fn can_resume_reader(&self) -> bool {
        self.reader
            .back
            .as_ref()
            .is_some_and(|(item, _)| Some(item) == self.pane.target())
    }

    pub(super) fn back_to_reader(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.can_resume_reader() {
            return false;
        }
        let Some((_, book)) = self.reader.back.clone() else {
            return false;
        };
        self.start_reader(book, true, window, cx);
        true
    }

    fn external_copy(&mut self, cx: &mut Context<Self>) -> Result<()> {
        use std::io::Write;
        let Some(reader) = &self.reader.open else { return Ok(()) };
        let bytes = longhand_core::export::epub(&reader.sample.book, &Default::default())?;
        let mut file = tempfile::Builder::new()
            .prefix("longhand-")
            .suffix(".epub")
            .tempfile()?;
        file.write_all(&bytes)?;
        file.flush()?;
        let path = file.into_temp_path();
        cx.open_with_system(&path);
        self.reader.copies.push(path);
        self.reader_message(
            "Opened a temporary EPUB. Marks made in the external reader stay there.",
            cx,
        );
        Ok(())
    }
}
