//! The Export dialog's state: the choices it starts from ([`DialogInit`]),
//! and what they amount to: the settings to keep, the [`Request`] to run,
//! the [`Summary`] of what goes in.

use std::path::PathBuf;

use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::component::select::{SelectItem, SelectState};
use gpui_kit::*;
use longhand_core::export::{Format, ManuscriptFont, ManuscriptOptions, PageSize};
use longhand_core::levels::Level;
use longhand_core::scene::DocumentStatus;
use longhand_core::Slug;

use super::{HELP, PdfLayout, Request, Summary, Trim, format_from_key, formats, help};
use crate::config::{ExportConfig, FontConfig, PageConfig};
use crate::ui_state::ExportState;

mod render;
mod presets;
mod preview;
#[cfg(feature = "pdf")]
mod edition;
#[cfg(feature = "pdf")]
mod pages;
use presets::Preset;
use preview::PreviewState;

/// The status filter's choices.
const FILTERS: [Option<DocumentStatus>; 5] =
    [None, Some(DocumentStatus::Outline), Some(DocumentStatus::Draft), Some(DocumentStatus::Revised), Some(DocumentStatus::Final)];

#[derive(Clone)]
struct Filter(Option<DocumentStatus>);

impl Filter {
    fn label(min: Option<DocumentStatus>) -> &'static str {
        match min {
            None | Some(DocumentStatus::Idea) => "All scenes",
            Some(DocumentStatus::Outline) => "Outline and up",
            Some(DocumentStatus::Draft) => "Draft and up",
            Some(DocumentStatus::Revised) => "Revised and up",
            Some(DocumentStatus::Final) => "Final only",
        }
    }
}

impl SelectItem for Filter {
    type Value = Option<DocumentStatus>;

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
    pub title: String,
    pub id: Option<Slug>,
    pub cover: Option<(String, PathBuf)>,
}

/// What the dialog starts from.
pub struct DialogInit {
    pub workspace: WeakEntity<crate::workspace::Workspace>,
    pub root: PathBuf,
    pub config: ExportConfig,
    pub state: ExportState,
    /// The project's `[export] include`.
    pub include: Option<DocumentStatus>,
    pub previews: Vec<Preview>,
    pub active: Option<Slug>,
    pub collation: Option<longhand_core::collation::CollationOverrides>,
    /// What its chapters are called.
    pub level: Level,
}

pub struct ExportDialog {
    #[cfg(feature = "pdf")]
    designer: Option<edition::Designer>,
    #[cfg(feature = "pdf")]
    page_view: pages::PageView,
    workspace: WeakEntity<crate::workspace::Workspace>,
    collation: Option<longhand_core::collation::CollationOverrides>,
    state: ExportState,
    include: Option<DocumentStatus>,
    preset: Preset,
    include_contact: bool,
    pub(crate) chapters: Entity<InputState>,
    pub(crate) limit: Entity<InputState>,
    pub(crate) record: bool,
    preview_state: PreviewState,
    options_scroll: ScrollHandle,
    preview_scroll: ScrollHandle,
    pub(crate) message: Option<String>,
    highlights: bool,
    draft: bool,
    embed_images: bool,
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
    #[cfg(feature = "pdf")]
    SaveEdition,
    Cover(Option<String>),
    ContactSettings,
    SavePreset,
}

impl EventEmitter<ExportEvent> for ExportDialog {}

impl ExportDialog {
    pub fn new(init: DialogInit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let DialogInit { workspace, root, config, state, include, previews, active, collation, level } = init;
        let choices: Vec<_> = previews.iter().map(|p| BookChoice { id: p.id.clone(), title: p.title.clone() }).collect();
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
            let min = include.filter(|s| *s != DocumentStatus::Idea);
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
        let chapters = cx.new(|cx| InputState::new(window, cx).placeholder("All, or 1-3, 5"));
        let limit = cx.new(|cx| InputState::new(window, cx).placeholder("No limit"));
        for field in [&chapters, &limit, &legal_name] {
            cx.observe(field, |_, _, cx| cx.notify()).detach();
        }
        cx.observe(&contact, |_, _, cx| cx.notify()).detach();
        Self {
            workspace,
            collation,
            #[cfg(feature = "pdf")]
            designer: None,
            #[cfg(feature = "pdf")]
            page_view: Default::default(),
            include,
            preset: Preset::General,
            include_contact: true,
            chapters,
            limit,
            record: false,
            preview_state: PreviewState::default(),
            options_scroll: ScrollHandle::new(),
            preview_scroll: ScrollHandle::new(),
            message: None,
            root,
            draft: false,
            embed_images: false,
            highlights: false,
            cover_error: None,
            formats,
            format,
            page: config.page(),
            font: config.font(),
            pdf_layout: state.pdf_layout.as_deref().and_then(PdfLayout::from_key).unwrap_or_default(),
            trim: state.trim.as_deref().and_then(Trim::from_key).unwrap_or_default(),
            state,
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

    pub(crate) fn reload(&mut self, init: DialogInit, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.book_id(cx);
        self.previews = init.previews;
        self.level = init.level;
        if self.min_status(cx) == self.include {
            self.filter.update(cx, |s, cx| s.set_selected_value(&init.include, window, cx));
        }
        self.include = init.include;
        let choices = self.previews.iter().map(|p| BookChoice { id: p.id.clone(), title: p.title.clone() }).collect();
        let selected = self.previews.iter().find(|p| p.id == selected).or_else(|| self.previews.first())
            .and_then(|p| p.id.clone());
        self.selector.update(cx, |s, cx| {
            s.set_items(choices, window, cx);
            s.set_selected_value(&selected, window, cx);
        });
        self.config = init.config;
        self.legal_name.update(cx, |s, cx| s.set_value(self.config.legal_name.clone(), window, cx));
        self.contact.update(cx, |s, cx| s.set_value(self.config.contact.join("\n"), window, cx));
        self.preview_state = PreviewState::default();
        self.message = Some("The draft or settings changed. Check the refreshed preview and choose Export again.".into());
        cx.notify();
    }

    pub(crate) fn settings_changed(&self, config: &ExportConfig, include: Option<DocumentStatus>) -> bool {
        &self.config != config || self.include != include
    }

    pub(crate) fn saved_config(&mut self, config: ExportConfig) {
        self.config = config;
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

    fn min_status(&self, cx: &App) -> Option<DocumentStatus> {
        self.filter.read(cx).selected_value().copied().flatten()
    }

    /// The writer's `[export]` settings as the dialog has them now.
    pub fn config(&self, cx: &App) -> ExportConfig {
        let contact = self.contact.read(cx).value().to_string();
        ExportConfig {
            legal_name: self.legal_name.read(cx).value().trim().to_owned(),
            contact: contact.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect(),
            // Only written when chosen here, so the locale keeps deciding.
            page: if self.preset != Preset::General || self.page == self.config.page() {
                self.config.page
            } else {
                Some(match self.page {
                    PageSize::Letter => PageConfig::Letter,
                    PageSize::A4 => PageConfig::A4,
                })
            },
            font: if self.preset != Preset::General {
                self.config.font
            } else {
                match self.font {
                    ManuscriptFont::Times => FontConfig::Times,
                    ManuscriptFont::Courier => FontConfig::Courier,
                }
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
        #[cfg(feature = "pdf")]
        let edition = self.designer(cx).map(|d| d.read(cx).map(Box::new)).transpose();
        #[cfg(not(feature = "pdf"))]
        let edition = Ok(None);
        Request {
            edition,
            preset: self.preset.label(),
            chapters: self.chapters.read(cx).value().trim().to_owned(),
            limit: self.limit.read(cx).value().trim().to_owned(),
            record: self.record,
            book_id: self.book_id(cx),
            collation: self.collation.clone(),
            snapshot: (!name.trim().is_empty()).then(|| name.trim().to_owned()),
            format: self.format,
            min_status: self.min_status(cx),
            highlights: self.highlights && (self.draft
                || !super::is_manuscript(self.format, self.pdf_layout)),
            manuscript: ManuscriptOptions {
                draft: self.draft,
                include_images: self.draft || self.embed_images,
                contact: if self.include_contact && super::is_manuscript(self.format, self.pdf_layout) {
                    config.contact()
                } else { Default::default() },
                page: self.page, font: self.font,
            },
            pdf_layout: self.pdf_layout,
            trim: self.trim,
            cover: self.preview(cx).cover.as_ref().map(|(_, path)| path.clone()),
        }
    }

    pub fn summary(&self, cx: &App) -> String {
        self.sample(cx).map_or_else(|e| e, |sample| Summary::of(&sample.book, None).text(&self.level))
    }

    /// F1: close the dialog and open the manual at its section.
    fn on_help(&mut self, _: &crate::workspace::Help, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(feature = "pdf")]
        if self.designer(cx).is_some() {
            return help("export.md#print-editions", window, cx);
        }
        help(HELP, window, cx);
    }
}

impl Focusable for ExportDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
