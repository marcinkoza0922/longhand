//! The Export dialog's state: the choices it starts from ([`DialogInit`]),
//! and what they amount to: the settings to keep, the [`Request`] to run,
//! the [`Summary`] of what goes in.

use std::path::PathBuf;

use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::component::select::{SelectItem, SelectState};
use gpui_kit::*;
use longhand_core::export::{Format, ManuscriptFont, ManuscriptOptions, PageSize};
use longhand_core::levels::Level;
use longhand_core::manuscript::Book;
use longhand_core::scene::SceneStatus;
use longhand_core::Slug;

use super::{HELP, PdfLayout, Request, Summary, Trim, format_from_key, formats, help};
use crate::config::{ExportConfig, FontConfig, PageConfig};
use crate::ui_state::ExportState;

mod render;

/// The status filter's choices.
const FILTERS: [Option<SceneStatus>; 5] =
    [None, Some(SceneStatus::Outline), Some(SceneStatus::Draft), Some(SceneStatus::Revised), Some(SceneStatus::Final)];

#[derive(Clone)]
struct Filter(Option<SceneStatus>);

impl Filter {
    fn label(min: Option<SceneStatus>) -> &'static str {
        match min {
            None | Some(SceneStatus::Idea) => "All scenes",
            Some(SceneStatus::Outline) => "Outline and up",
            Some(SceneStatus::Draft) => "Draft and up",
            Some(SceneStatus::Revised) => "Revised and up",
            Some(SceneStatus::Final) => "Final only",
        }
    }
}

impl SelectItem for Filter {
    type Value = Option<SceneStatus>;

    fn title(&self) -> SharedString {
        Self::label(self.0).into()
    }

    fn value(&self) -> &Self::Value {
        &self.0
    }
}

/// Shared with the selector for project defaults and book overrides.
#[derive(Clone, PartialEq)]
pub struct BookChoice {
    pub id: Option<Slug>,
    pub title: String,
}

impl SelectItem for BookChoice {
    type Value = Option<Slug>;

    fn title(&self) -> SharedString {
        match &self.id {
            Some(id) => format!("{} ({id})", self.title).into(),
            None => self.title.clone().into(),
        }
    }

    fn value(&self) -> &Self::Value {
        &self.id
    }
}

pub struct Preview {
    examples: Vec<(Option<SceneStatus>, String)>,
    pub id: Option<Slug>,
    pub cover: Option<(String, PathBuf)>,
    pub book: Book,
}

/// What the dialog starts from.
pub struct DialogInit {
    pub root: PathBuf,
    pub config: ExportConfig,
    pub state: ExportState,
    /// The project's `[export] include`.
    pub include: Option<SceneStatus>,
    pub previews: Vec<Preview>,
    pub active: Option<Slug>,
    /// What its chapters are called.
    pub level: Level,
}

pub struct ExportDialog {
    highlights: bool,
    draft: bool,
    root: PathBuf,
    cover_error: Option<String>,
    formats: Vec<Format>,
    format: Format,
    page: PageSize,
    font: ManuscriptFont,
    pdf_layout: PdfLayout,
    trim: Trim,
    filter: Entity<SelectState<Vec<Filter>>>,
    pub(crate) snapshot: Entity<InputState>,
    legal_name: Entity<InputState>,
    contact: Entity<TextareaState>,
    config: ExportConfig,
    previews: Vec<Preview>,
    pub(crate) selector: Entity<SelectState<Vec<BookChoice>>>,
    level: Level,
    focus: FocusHandle,
}

pub(crate) enum ExportEvent {
    Cover(Option<String>),
    ContactSettings,
}

impl EventEmitter<ExportEvent> for ExportDialog {}

impl ExportDialog {
    pub fn new(init: DialogInit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let DialogInit { root, config, state, include, previews, active, level } = init;
        let choices: Vec<_> = previews.iter().map(|p| BookChoice { id: p.id.clone(), title: p.book.title.clone() }).collect();
        let selector = cx.new(|cx| {
            let selected = choices.iter().find(|c| c.id == active).or_else(|| choices.first()).and_then(|c| c.id.clone());
            let mut select = SelectState::new(choices, None, window, cx);
            select.set_selected_value(&selected, window, cx);
            select
        });
        cx.observe(&selector, |_, _, cx| cx.notify()).detach();
        let formats = formats();
        let format = state.format.as_deref().and_then(format_from_key).or(formats.first().copied()).unwrap_or(Format::Markdown);
        let filter = cx.new(|cx| {
            let mut select = SelectState::new(FILTERS.map(Filter).to_vec(), None, window, cx);
            let min = include.filter(|s| *s != SceneStatus::Idea);
            select.set_selected_value(&min, window, cx);
            select
        });
        // Changing the filter changes the summary.
        cx.observe(&filter, |_, _, cx| cx.notify()).detach();
        let legal_name = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Your legal name").default_value(config.legal_name.clone())
        });
        let contact = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 6)
                .placeholder("Address, email, phone: one per line")
                .default_value(config.contact.join("\n"))
        });
        Self {
            root,
            draft: false,
            highlights: false,
            cover_error: None,
            formats,
            format,
            page: config.page(),
            font: config.font(),
            pdf_layout: state.pdf_layout.as_deref().and_then(PdfLayout::from_key).unwrap_or_default(),
            trim: state.trim.as_deref().and_then(Trim::from_key).unwrap_or_default(),
            filter,
            snapshot: cx.new(|cx| InputState::new(window, cx).placeholder("Optional draft name")),
            legal_name,
            contact,
            config,
            previews,
            selector,
            level,
            focus: cx.focus_handle(),
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    fn preview(&self, cx: &App) -> &Preview {
        let id = self.selector.read(cx).selected_value();
        self.previews.iter().find(|p| Some(&p.id) == id)
            .or_else(|| self.previews.first()).expect("Export requires at least one manuscript")
    }

    pub fn book_id(&self, cx: &App) -> Option<Slug> {
        self.preview(cx).id.clone()
    }

    pub(crate) fn cover_changed(&mut self, result: Result<Option<String>, String>, cx: &mut Context<Self>) {
        match result {
            Ok(value) => {
                let id = self.book_id(cx);
                if let Some(preview) = self.previews.iter_mut().find(|p| p.id == id) {
                    preview.cover = value.map(|name| (name.clone(), self.root.join(name)));
                }
                self.cover_error = None;
            }
            Err(e) => self.cover_error = Some(e),
        }
        cx.notify();
    }

    pub fn set_format(&mut self, format: Format, cx: &mut Context<Self>) {
        self.format = format;
        cx.notify();
    }

    /// Type a name and contact lines, as the writer would.
    #[cfg(test)]
    pub fn set_contact(&mut self, name: &str, lines: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.legal_name.update(cx, |input, cx| input.set_value(name, window, cx));
        self.contact.update(cx, |input, cx| input.set_value(lines, window, cx));
    }

    fn min_status(&self, cx: &App) -> Option<SceneStatus> {
        self.filter.read(cx).selected_value().copied().flatten()
    }

    /// The writer's `[export]` settings as the dialog has them now.
    pub fn config(&self, cx: &App) -> ExportConfig {
        let contact = self.contact.read(cx).value().to_string();
        ExportConfig {
            legal_name: self.legal_name.read(cx).value().trim().to_owned(),
            contact: contact.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect(),
            // Only written when chosen here, so the locale keeps deciding.
            page: if self.page == self.config.page() {
                self.config.page
            } else {
                Some(match self.page {
                    PageSize::Letter => PageConfig::Letter,
                    PageSize::A4 => PageConfig::A4,
                })
            },
            font: match self.font {
                ManuscriptFont::Times => FontConfig::Times,
                ManuscriptFont::Courier => FontConfig::Courier,
            },
        }
    }

    /// The `[export]` settings that changed since the dialog opened, to save.
    pub fn config_changes(&self, cx: &App) -> Vec<(&'static str, toml_edit::Item)> {
        let (old, new) = (&self.config, self.config(cx));
        let mut changes = Vec::new();
        if new.legal_name != old.legal_name {
            changes.push(("legal_name", toml_edit::value(new.legal_name.clone())));
        }
        if new.contact != old.contact {
            changes.push(("contact", toml_edit::value(toml_edit::Array::from_iter(new.contact.iter()))));
        }
        if new.page != old.page
            && let Some(page) = new.page
        {
            changes.push(("page", toml_edit::value(if page == PageConfig::A4 { "a4" } else { "letter" })));
        }
        if new.font != old.font {
            changes.push(("font", toml_edit::value(if new.font == FontConfig::Courier { "courier" } else { "times" })));
        }
        changes
    }

    /// What to export.
    pub fn request(&self, cx: &App) -> Request {
        let config = self.config(cx);
        let name = self.snapshot.read(cx).value();
        Request {
            book_id: self.book_id(cx),
            snapshot: (!name.trim().is_empty()).then(|| name.trim().to_owned()),
            format: self.format,
            min_status: self.min_status(cx),
            highlights: self.highlights && (self.draft
                || !super::is_manuscript(self.format, self.pdf_layout)),
            manuscript: ManuscriptOptions { draft: self.draft, contact: config.contact(), page: self.page, font: self.font },
            pdf_layout: self.pdf_layout,
            trim: self.trim,
            cover: self.preview(cx).cover.as_ref().map(|(_, path)| path.clone()),
        }
    }

    /// The choices kept in UI state, onto `state`.
    pub fn remember(&self, state: &mut ExportState) {
        state.format = Some(self.format.extension().to_owned());
        state.pdf_layout = Some(self.pdf_layout.key().to_owned());
        state.trim = Some(self.trim.key().to_owned());
    }

    pub fn summary(&self, cx: &App) -> String {
        Summary::of(&self.preview(cx).book, self.min_status(cx)).text(&self.level)
    }

    /// F1: close the dialog and open the manual at its section.
    fn on_help(&mut self, _: &crate::workspace::Help, window: &mut Window, cx: &mut Context<Self>) {
        help(HELP, window, cx);
    }
}

impl Focusable for ExportDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Preview {
    pub fn new(project: &longhand_core::Project, id: Option<Slug>, book: Book, cover: Option<(String, PathBuf)>) -> Self {
        // Only the opening POV and the set of visible breaks can change
        // with the filter. No need for five copies of the manuscript.
        let examples = FILTERS.into_iter().map(|min| {
            let mut heading = None;
            let mut breaks = Vec::new();
            for chapter in &book.chapters {
                let mut included = chapter.written_scenes().filter(|s| Some(s.status) >= min);
                let Some(first) = included.next() else { continue };
                if heading.is_none() && let Some(section) = project.structure.section(&chapter.id) {
                    let text = project.chapter_opening(section, Some(&first.id), false)
                        .map_or_else(|| chapter.title.clone(), |o| o.text);
                    heading = Some(if text.trim().is_empty() { "No visible heading".into() }
                        else { format!("“{}”", text.replace('\n', " / ")) });
                }
                for scene in included {
                    let mark = scene.marker.as_deref().unwrap_or(&book.scene_break);
                    let label = if mark.is_empty() { "blank space" } else { mark };
                    if !breaks.contains(&label) { breaks.push(label); }
                }
            }
            let title = heading.unwrap_or_else(|| "No written scenes".into());
            let marks = if breaks.is_empty() { "no breaks".into() } else { breaks.join(", ") };
            (min, format!("Templates · {title} · Between scenes · {marks}"))
        }).collect();
        Self { examples, id, book, cover }
    }

    pub(super) fn example(&self, min: Option<SceneStatus>) -> String {
        self.examples.iter().find(|(status, _)| *status == min).map(|(_, s)| s.clone()).unwrap_or_default()
    }
}
