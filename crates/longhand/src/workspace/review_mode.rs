//! Review mode: a read-only, compiled view of the book inside the center pane.
//! Sidebars, menu bar, bottom panel and status bar stay live and toggleable.

use std::collections::BTreeMap;
use std::ops::Range;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::annotation::Anchor;
use longhand_core::manuscript::sample::{Sample, Selection};
use serde::{Deserialize, Serialize};

use super::Workspace;
use crate::binder::BinderRef;
use book::{Content, Point as Place};
use pages::Pages;

mod book;
mod highlights;
mod images;
mod context_menu;
mod controls;
mod marks;
mod navigation;
mod pages;
mod render;
#[cfg(test)]
mod tests;

actions!(workspace, [ReviewMode]);

pub(super) const SIZES: &[u8] = &[14, 16, 18, 20, 22, 24, 28, 32, 36, 40];
pub(super) const MARGINS: &[(&str, f32)] = &[("Narrow", 28.), ("Medium", 36.), ("Wide", 46.)];

#[derive(Default)]
pub(super) struct State {
    open: Option<ReviewSession>,
    back: Option<(BinderRef, Option<Slug>)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    /// Custom font family; `None` uses the bundled book serif.
    font: Option<String>,
    size: u8,
    /// Index into [`MARGINS`]: 0 = Narrow, 1 = Medium, 2 = Wide.
    margins: u8,
    /// Independent reading theme name; `None` follows the app theme.
    theme: Option<String>,
    continuous: bool,
    show_marks: bool,
    place: Option<(Slug, Anchor)>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            font: None,
            size: 20,
            margins: 1,
            theme: None,
            continuous: false,
            show_marks: false,
            place: None,
        }
    }
}

#[derive(Clone, Copy)]
struct ReviewColors {
    surface: Hsla,
    ink: Hsla,
    muted: Hsla,
    border: Hsla,
    selection: Hsla,
}

impl ReviewColors {
    fn resolve(theme_name: Option<&str>, cx: &App) -> Self {
        if let Some(name) = theme_name
            && let Some(theme) = crate::theme::find(name, cx)
        {
            let r = longhand_theme::derive::Resolved::new(&theme);
            let bg = crate::theme::hsla(r.page);
            let fg = crate::theme::hsla(r.foreground);
            let muted = crate::theme::hsla(r.muted);
            let border = crate::theme::hsla(r.border);
            let sel = crate::theme::hsla(r.selection);
            return Self { surface: bg, ink: fg, muted, border, selection: sel };
        }
        let kit = cx.theme();
        Self {
            surface: kit.background,
            ink: kit.foreground,
            muted: kit.muted_foreground,
            border: kit.border,
            selection: kit.selection,
        }
    }
}

struct ReviewSession {
    book: Option<Slug>,
    sample: Sample,
    content: Content,
    settings: Settings,
    pages: Pages,
    pending: Option<Place>,
    selection: Option<(Place, Place)>,
    returns: Vec<Place>,
    highlighter: bool,
    painting: bool,
    highlights: highlights::History,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}

fn state_key(book: Option<&Slug>) -> String {
    book.map_or_else(|| "review_mode".into(), |id| format!("review_mode:{id}"))
}

impl ReviewSession {
    fn range(&self) -> Option<Range<Place>> {
        let (start, end) = self.selection?;
        (start != end).then_some(start.min(end)..start.max(end))
    }

    fn jump(&mut self, point: Place) {
        self.selection = None;
        self.pending = Some(point);
    }

    fn active_scene(&self) -> Option<&Slug> {
        if let Some((start, _)) = self.selection
            && let Some(id) = self.content.scene_at_row(start.row)
        {
            return Some(id);
        }
        let top = self.pages.top().row;
        self.content.scene_at_row(top)
    }

    fn progress(&self) -> f32 {
        if self.pages.lines.is_empty() {
            return 0.;
        }
        use longhand_core::num::LossyFrom;
        let shown = (self.pages.first + self.pages.count).min(self.pages.lines.len());
        (f32::lossy_from(shown) / f32::lossy_from(self.pages.lines.len())).clamp(0., 1.)
    }

    fn font_label(&self) -> String {
        self.settings
            .font
            .clone()
            .unwrap_or_else(|| crate::assets::BOOK_FONT.to_owned())
    }

    fn margins_label(&self) -> &'static str {
        MARGINS
            .get(usize::from(self.settings.margins))
            .map_or("Medium", |(label, _)| *label)
    }

    fn theme_label(&self) -> String {
        self.settings
            .theme
            .clone()
            .unwrap_or_else(|| "App theme".to_owned())
    }

    fn current_settings(&self) -> Settings {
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
    pub(crate) fn in_review_mode(&self) -> bool {
        self.review_mode.open.is_some()
    }

    pub(super) fn review_target(&self,cx:&App)->Result<(Slug,Range<usize>),String>{
        let session=self.review_mode.open.as_ref().ok_or("Review mode is closed.")?;
        let (id,range)=session.selected_target()?;
        self.verify_review_target(&id,&range,cx)?;
        Ok((id,range))
    }

    pub(super) fn review_mode_active_scene(&self) -> Option<Slug> {
        self.review_mode.open.as_ref()?.active_scene().cloned()
    }

    pub(super) fn save_review_mode_place(&self, states: &mut BTreeMap<String, toml::Table>) {
        if let Some(session) = &self.review_mode.open
            && let Ok(table) = toml::Table::try_from(session.current_settings())
        {
            states.insert(state_key(session.book.as_ref()), table);
        }
    }

    /// Recompile in place when files change on disk while Review mode is open.
    pub(super) fn review_mode_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((book, settings)) = self
            .review_mode
            .open
            .as_ref()
            .map(|s| (s.book.clone(), s.current_settings()))
        else {
            return;
        };
        match self.compile_review_mode(book, settings, true, false, window, cx) {
            Ok(()) => {
                self.report_info("Review mode updated from changed files.".into(), None, cx);
            }
            Err(error) => {
                self.report(format!("Couldn’t update Review mode. {error}").into(), cx);
            }
        }
    }

    pub(super) fn refresh_review_mode_marks(&mut self, scene: Option<&Slug>, cx: &mut Context<Self>) {
        let Some(session) = &mut self.review_mode.open else { return };
        if let Some(id) = scene {
            session.content.refresh_marks(&self.project, id);
        } else {
            let ids: Vec<Slug> = session.content.sources.keys().cloned().collect();
            for id in ids {
                session.content.refresh_marks(&self.project, &id);
            }
        }
        cx.notify();
    }

    pub(super) fn on_review_mode(&mut self, _: &ReviewMode, window: &mut Window, cx: &mut Context<Self>) {
        self.with_destination(window, cx, |this, book, window, cx| {
            this.start_review_mode(book, false, window, cx)
        });
    }

    fn start_review_mode(&mut self, book: Option<Slug>, resume: bool, window: &mut Window, cx: &mut Context<Self>) {
        let settings = self
            .view_states
            .get(&state_key(book.as_ref()))
            .cloned()
            .and_then(|table| table.try_into::<Settings>().ok())
            .unwrap_or_default();
        if let Err(message) = self.compile_review_mode(book, settings, resume, true, window, cx) {
            self.report(format!("Couldn’t open Review mode. {message}").into(), cx);
        }
    }

    fn compile_review_mode(
        &mut self,
        book: Option<Slug>,
        mut settings: Settings,
        resume: bool,
        sync_disk: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if sync_disk {
            self.save_both(cx)?;
            self.refresh_from_disk(window, cx);
        }
        settings.size = settings.size.clamp(14, 40);
        settings.margins = settings.margins.min(2);
        let sample = Sample::new(&self.project, book.as_ref(), &Selection::default()).map_err(|e| e.to_string())?;
        let content = Content::compile(&self.project, &sample);
        let previous = match &self.review_mode.open {
            Some(session) => session.previous.clone(),
            None => window.focused(cx),
        };
        let mut session = ReviewSession {
            book,
            sample,
            content,
            settings,
            focus: cx.focus_handle(),
            previous,
            selection: None,
            pending: None,
            pages: Pages::default(),
            returns: Vec::new(),
            highlighter: false,
            painting: false,
            highlights: highlights::History::default(),
        };
        session.resume();
        let mut notice = None;
        if !resume
            && let Some(BinderRef::Section(id)) = self.pane.target()
            && Some(id) != session.book.as_ref()
        {
            let mut scenes = self.project.structure.scenes_in(id);
            if let Some(scene) = scenes.find(|s| session.content.sources.contains_key(*s))
                && let Some(row) = session.content.scene_start_row(scene)
            {
                session.jump(Place { row, byte: 0 });
            } else {
                notice = Some("This section has no written, included scenes.");
            }
        } else if let Some(id) = self.open_scene_id().filter(|_| !resume) {
            if !session.content.sources.contains_key(id) {
                notice = Some(if self.project.structure.section_of(id).is_none() {
                    "This scene is unplaced. Place it in the book to include it."
                } else if self.project.scene(id).is_some_and(|s| s.prose().trim().is_empty()) {
                    "This scene is empty. Review mode shows written scenes."
                } else {
                    "This scene is excluded from collation."
                });
            } else if session.settings.place.is_none() {
                let cursor = self.annotated_editor(cx).map_or(0, |e| e.read(cx).cursor(cx));
                if cursor > 0 {
                    session.pending = session.content.locate(id, cursor);
                }
            }
        }
        if session.content.rows.is_empty() {
            notice = Some("No written, included scenes here. Check collation exclusions or place a scene in the book.");
        }
        session.focus.focus(window, cx);
        self.review_mode.open = Some(session);
        self.review_mode.back = None;
        self.inspector_dirty = true;
        if let Some(text) = notice {
            self.report_info(text.into(), None, cx);
        }
        cx.refresh_windows();
        Ok(())
    }

    /// Jump inside Review mode if `item` is an included scene or section.
    /// Returns `true` if handled without leaving Review mode.
    pub(super) fn review_mode_navigate(
        &mut self,
        item: &BinderRef,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(session) = &mut self.review_mode.open else { return false };
        let target_row = match item {
            BinderRef::Scene(id) => session.content.scene_start_row(id),
            BinderRef::Section(id) => session
                .content
                .jump_targets
                .iter()
                .find(|t| t.id.as_ref() == Some(id))
                .map(|t| t.row)
                .or_else(|| {
                    self.project
                        .structure
                        .scenes_in(id)
                        .find_map(|s| session.content.scene_start_row(s))
                }),
            BinderRef::Group(_)
            | BinderRef::EntityType(_)
            | BinderRef::Entity(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Calendar(_)
            | BinderRef::Event(_)
            | BinderRef::Fact(_)
            | BinderRef::Thread(_)
            | BinderRef::Finding(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import
            | BinderRef::Note(_)
            | BinderRef::NoteFolder(_)
            | BinderRef::Research(_)
            | BinderRef::ResearchFolder(_) => None,
        };
        let Some(row) = target_row else { return false };
        session.jump(Place { row, byte: 0 });
        if focus {
            session.focus.focus(window, cx);
        }
        self.inspector_dirty = true;
        cx.notify();
        true
    }

    fn leave_review_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.review_mode.open.take() else { return };
        if let Ok(table) = toml::Table::try_from(session.current_settings()) {
            self.view_states.insert(state_key(session.book.as_ref()), table);
        }
        if let Some(previous) = session.previous {
            previous.focus(window, cx);
        } else {
            self.focus_open(window, cx);
        }
        self.inspector_dirty = true;
        self.persist_ui_state(cx);
        cx.refresh_windows();
    }

    pub(super) fn leave_review_mode_for(&mut self, item: BinderRef, window: &mut Window, cx: &mut Context<Self>) {
        let book = self.review_mode.open.as_ref().and_then(|s| s.book.clone());
        self.leave_review_mode(window, cx);
        self.review_mode.back = Some((item, book));
    }

    pub(super) fn can_resume_review_mode(&self) -> bool {
        self.review_mode
            .back
            .as_ref()
            .is_some_and(|(item, _)| Some(item) == self.pane.target())
    }

    pub(super) fn back_to_review_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.can_resume_review_mode() {
            return false;
        }
        let Some((_, book)) = self.review_mode.back.clone() else {
            return false;
        };
        self.start_review_mode(book, true, window, cx);
        true
    }

    fn review_message(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.report_info(text.into().into(), None, cx);
    }

    fn persist_review_settings(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = &self.review_mode.open
            && let Ok(table) = toml::Table::try_from(session.current_settings())
        {
            self.view_states.insert(state_key(session.book.as_ref()), table);
        }
        self.persist_ui_state(cx);
    }
}
