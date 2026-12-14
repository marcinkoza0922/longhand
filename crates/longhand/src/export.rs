//! Export in the app (`docs/design.md` §9, "In the app (milestone 8)"): the
//! Export dialog ([`ExportDialog`]), what it asks for ([`Request`]), and the
//! work done off the UI thread ([`export`]). The workspace opens the dialog
//! and runs the export (`workspace/export.rs`).

use std::path::{Path, PathBuf};

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::select::{Select, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::export::{self as core_export, EpubOptions, Format, ManuscriptFont, ManuscriptOptions, PageSize};
use longhand_core::manuscript::{Book, BookOptions};
use longhand_core::scene::SceneStatus;

use crate::config::{ExportConfig, FontConfig, PageConfig};
use crate::sheet::form_row;
use crate::ui_state::ExportState;

actions!(
    workspace,
    [
        /// Export the manuscript as Word, OpenDocument, EPUB, PDF or Markdown.
        Export,
        /// Zip the project folder into one `.longhand` file, to back it up or move it.
        ExportArchive,
    ]
);

/// The dialogs' key context.
pub const CONTEXT: &str = "ExportDialog";
/// The manual's section about the Export dialog, for F1.
pub const HELP: &str = "export.md#the-export-dialog";
/// The manual's section about the project archive, for F1.
pub const ARCHIVE_HELP: &str = "export.md#project-archives";

/// The formats offered: PDF only when built with the `pdf` feature.
pub fn formats() -> Vec<Format> {
    Format::ALL.into_iter().filter(|f| cfg!(feature = "pdf") || *f != Format::Pdf).collect()
}

/// A format by its extension, as remembered in UI state.
fn format_from_key(key: &str) -> Option<Format> {
    formats().into_iter().find(|f| f.extension() == key)
}

/// What a format is for, under its name in the dialog.
fn format_note(format: Format) -> &'static str {
    match format {
        Format::Docx => "For agents and editors, in Word",
        Format::Odt => "The same, for LibreOffice",
        Format::Epub => "An e-book, for reading devices",
        Format::Pdf => "A reading copy, or a manuscript",
        Format::Markdown => "One plain-text file, for Pandoc",
    }
}

/// A PDF's page layout.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PdfLayout {
    /// A reading copy.
    #[default]
    Book,
    /// Standard Manuscript Format.
    Manuscript,
}

impl PdfLayout {
    fn key(self) -> &'static str {
        match self {
            Self::Book => "book",
            Self::Manuscript => "manuscript",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        [Self::Book, Self::Manuscript].into_iter().find(|l| l.key() == key)
    }
}

/// A book PDF's page size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Trim {
    /// 5.5 × 8.5 in.
    #[default]
    Digest,
    A5,
}

impl Trim {
    fn key(self) -> &'static str {
        match self {
            Self::Digest => "digest",
            Self::A5 => "a5",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        [Self::Digest, Self::A5].into_iter().find(|t| t.key() == key)
    }
}

/// What to export: everything chosen in the dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub format: Format,
    /// The lowest status exported; `None` exports every scene.
    pub min_status: Option<SceneStatus>,
    /// For DOCX, ODT and a manuscript PDF.
    pub manuscript: ManuscriptOptions,
    pub pdf_layout: PdfLayout,
    pub trim: Trim,
    /// The EPUB's cover image (`[export] cover`), in the project.
    pub cover: Option<PathBuf>,
}

impl Request {
    pub fn book_options(&self) -> BookOptions {
        book_options(self.min_status)
    }

    #[cfg(feature = "pdf")]
    fn pdf_layout(&self) -> longhand_pdf::Layout {
        match self.pdf_layout {
            PdfLayout::Manuscript => longhand_pdf::Layout::Manuscript(self.manuscript.clone()),
            PdfLayout::Book => longhand_pdf::Layout::Book {
                trim: match self.trim {
                    Trim::Digest => longhand_pdf::Trim::Digest,
                    Trim::A5 => longhand_pdf::Trim::A5,
                },
            },
        }
    }
}

/// A manuscript's layout: DOCX, ODT, or PDF in the manuscript layout.
fn is_manuscript(format: Format, layout: PdfLayout) -> bool {
    match format {
        Format::Docx | Format::Odt => true,
        Format::Pdf => layout == PdfLayout::Manuscript,
        Format::Epub | Format::Markdown => false,
    }
}

/// The scenes a book holds for a status filter. `Book::from_project` falls
/// back to the project's `[export] include` when given no status, so
/// "every scene" is asked for as the lowest status.
pub fn book_options(min_status: Option<SceneStatus>) -> BookOptions {
    BookOptions { min_status: Some(min_status.unwrap_or(SceneStatus::Idea)) }
}

/// The file's bytes. Runs off the UI thread: a PDF takes a while.
pub fn render(request: &Request, book: &Book) -> Result<Vec<u8>, String> {
    let core = |e: longhand_core::Error| e.to_string();
    match request.format {
        Format::Markdown => Ok(core_export::markdown(book).into_bytes()),
        Format::Docx => core_export::docx(book, &request.manuscript).map_err(core),
        Format::Odt => core_export::odt(book, &request.manuscript).map_err(core),
        Format::Epub => {
            let cover = request.cover.as_deref().map(read_cover).transpose()?;
            core_export::epub(book, &EpubOptions { cover, modified: None }).map_err(core)
        }
        #[cfg(feature = "pdf")]
        Format::Pdf => longhand_pdf::pdf(book, &request.pdf_layout()),
        #[cfg(not(feature = "pdf"))]
        Format::Pdf => Err("this Longhand was built without PDF export".into()),
    }
}

/// Export `book` to `dest`: the bytes, then an atomic write, so a failed
/// export never leaves half a file. Off the UI thread.
pub fn export(request: &Request, book: &Book, dest: &Path) -> Result<(), String> {
    let bytes = render(request, book)?;
    core_export::write_file(dest, &bytes).map_err(|e| e.to_string())
}

/// An EPUB cover's bytes and media type.
fn read_cover(path: &Path) -> Result<(Vec<u8>, String), String> {
    let media_type = media_type(path).ok_or_else(|| {
        format!("the cover {} isn't a JPEG, PNG, WebP or GIF picture", path.file_name().unwrap_or_default().display())
    })?;
    let bytes = std::fs::read(path).map_err(|e| format!("the cover {}: {e}", path.display()))?;
    Ok((bytes, media_type.to_owned()))
}

/// A picture's media type, from its extension.
pub fn media_type(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => return None,
    })
}

/// What a book holds, for the dialog's summary line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    pub chapters: usize,
    pub scenes: usize,
    pub words: usize,
}

impl Summary {
    /// What `Book::from_project` would hold with `min_status`, from a book
    /// of every scene: a chapter with no scene left is dropped.
    pub fn of(book: &Book, min_status: Option<SceneStatus>) -> Self {
        let mut summary = Self::default();
        for chapter in &book.chapters {
            let kept = chapter.scenes.iter().filter(|s| min_status.is_none_or(|min| s.status >= min));
            let (scenes, words) = kept.fold((0, 0), |(n, w), s| (n + 1, w + s.words));
            if scenes > 0 {
                summary.chapters += 1;
                summary.scenes += scenes;
                summary.words += words;
            }
        }
        summary
    }
}

impl std::fmt::Display for Summary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let plural = |n: usize, one: &str, many: &str| {
            format!("{} {}", crate::workspace::format_count(n), if n == 1 { one } else { many })
        };
        write!(
            f,
            "{}, {}, {}",
            plural(self.chapters, "chapter", "chapters"),
            plural(self.scenes, "scene", "scenes"),
            plural(self.words, "word", "words")
        )
    }
}

/// The name an export gets: the title, without characters a file name
/// can't have, and the extension.
pub fn file_name(title: &str, extension: &str) -> String {
    let safe: String =
        title.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '\0') || c.is_control() { '-' } else { c }).collect();
    let safe = safe.trim().trim_start_matches('.');
    let stem = if safe.is_empty() { "Manuscript" } else { safe };
    format!("{stem}.{extension}")
}

/// `path` with `.extension` added, unless it already ends in it.
pub fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    match path.extension().and_then(|e| e.to_str()) {
        Some(e) if e.eq_ignore_ascii_case(extension) => path,
        _ => {
            let mut name = path.file_name().unwrap_or_default().to_os_string();
            name.push(".");
            name.push(extension);
            path.with_file_name(name)
        }
    }
}

// ---- The dialog ------------------------------------------------------------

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

/// What the dialog starts from.
pub struct DialogInit {
    pub config: ExportConfig,
    pub state: ExportState,
    /// The project's `[export] include`.
    pub include: Option<SceneStatus>,
    /// The project's `[export] cover`, as written, and the file it names.
    pub cover: Option<(String, PathBuf)>,
    /// Every scene of the structure, for the summary.
    pub book: Book,
}

pub struct ExportDialog {
    formats: Vec<Format>,
    format: Format,
    page: PageSize,
    font: ManuscriptFont,
    pdf_layout: PdfLayout,
    trim: Trim,
    filter: Entity<SelectState<Vec<Filter>>>,
    legal_name: Entity<InputState>,
    contact: Entity<TextareaState>,
    config: ExportConfig,
    cover: Option<(String, PathBuf)>,
    book: Book,
    focus: FocusHandle,
}

impl ExportDialog {
    pub fn new(init: DialogInit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let DialogInit { config, state, include, cover, book } = init;
        let formats = formats();
        let format = state.format.as_deref().and_then(format_from_key).unwrap_or(formats[0]);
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
            formats,
            format,
            page: config.page(),
            font: config.font(),
            pdf_layout: state.pdf_layout.as_deref().and_then(PdfLayout::from_key).unwrap_or_default(),
            trim: state.trim.as_deref().and_then(Trim::from_key).unwrap_or_default(),
            filter,
            legal_name,
            contact,
            config,
            cover,
            book,
            focus: cx.focus_handle(),
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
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
        Request {
            format: self.format,
            min_status: self.min_status(cx),
            manuscript: ManuscriptOptions { contact: config.contact(), page: self.page, font: self.font },
            pdf_layout: self.pdf_layout,
            trim: self.trim,
            cover: self.cover.as_ref().map(|(_, path)| path.clone()),
        }
    }

    /// The choices kept in UI state, onto `state`.
    pub fn remember(&self, state: &mut ExportState) {
        state.format = Some(self.format.extension().to_owned());
        state.pdf_layout = Some(self.pdf_layout.key().to_owned());
        state.trim = Some(self.trim.key().to_owned());
    }

    pub fn summary(&self, cx: &App) -> Summary {
        Summary::of(&self.book, self.min_status(cx))
    }

    /// F1: close the dialog and open the manual at its section.
    fn on_help(&mut self, _: &crate::workspace::Help, window: &mut Window, cx: &mut Context<Self>) {
        help(HELP, window, cx);
    }

    fn render_formats(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let selected = self.formats.iter().position(|f| *f == self.format);
        let radios = self.formats.iter().map(|format| {
            Radio::new(SharedString::from(format!("format-{}", format.extension()))).label(format.label()).child(
                div().text_xs().text_color(muted).child(format!(".{} · {}", format.extension(), format_note(*format))),
            )
        });
        let formats = self.formats.clone();
        v_flex().w(px(320.)).flex_none().gap_2().child(heading("Format", cx)).child(
            RadioGroup::vertical("export-format").selected_index(selected).children(radios).on_click(cx.listener(
                move |this, ix: &usize, _, cx| {
                    if let Some(format) = formats.get(*ix) {
                        this.set_format(*format, cx);
                    }
                },
            )),
        )
    }

    fn render_options(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let note = |text: SharedString| div().text_xs().text_color(muted).child(text);
        let summary = self.summary(cx);
        let scenes = form_row("Scenes", cx).child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().w(px(200.)).child(Select::new(&self.filter).small().menu_width(px(200.))))
                .child(div().debug_selector(|| "export-summary".into()).text_sm().child(summary.to_string())),
        );
        let mut column = v_flex().flex_1().min_w_0().gap_3().child(heading("Options", cx)).child(scenes);
        if self.format == Format::Pdf {
            column = column.child(self.render_pdf_layout(cx));
        }
        if is_manuscript(self.format, self.pdf_layout) {
            column = column.child(self.render_manuscript(cx));
        }
        match self.format {
            Format::Epub => column.child(self.render_cover(cx)),
            Format::Markdown => column.child(note(
                "One Markdown file with the chapters as headings and the scenes' prose as written, which Pandoc can \
                 turn into other formats."
                    .into(),
            )),
            _ => column,
        }
    }

    fn render_pdf_layout(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let layouts = [PdfLayout::Book, PdfLayout::Manuscript];
        let layout = form_row("Layout", cx).child(
            RadioGroup::horizontal("pdf-layout")
                .pt(px(4.))
                .selected_index(layouts.iter().position(|l| *l == self.pdf_layout))
                .child(Radio::new("pdf-layout-book").label("Book"))
                .child(Radio::new("pdf-layout-manuscript").label("Manuscript"))
                .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                    this.pdf_layout = layouts[*ix];
                    cx.notify();
                })),
        );
        let mut rows = v_flex().gap_3().child(layout);
        if self.pdf_layout == PdfLayout::Book {
            let trims = [Trim::Digest, Trim::A5];
            rows = rows.child(
                form_row("Page", cx).child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            RadioGroup::horizontal("pdf-trim")
                                .pt(px(4.))
                                .selected_index(trims.iter().position(|t| *t == self.trim))
                                .child(Radio::new("trim-digest").label("5.5 × 8.5 in"))
                                .child(Radio::new("trim-a5").label("A5"))
                                .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                                    this.trim = trims[*ix];
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child("A reading copy: Libertinus Serif, running heads, each chapter on a new page."),
                        ),
                ),
            );
        }
        rows
    }

    fn render_manuscript(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let pages = [PageSize::Letter, PageSize::A4];
        let fonts = [ManuscriptFont::Times, ManuscriptFont::Courier];
        let page = form_row("Paper", cx).child(
            RadioGroup::horizontal("manuscript-page")
                .pt(px(4.))
                .selected_index(pages.iter().position(|p| *p == self.page))
                .child(Radio::new("page-letter").label("Letter"))
                .child(Radio::new("page-a4").label("A4"))
                .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                    this.page = pages[*ix];
                    cx.notify();
                })),
        );
        let font = form_row("Font", cx).child(
            RadioGroup::horizontal("manuscript-font")
                .pt(px(4.))
                .selected_index(fonts.iter().position(|f| *f == self.font))
                .child(Radio::new("font-times").label("Times New Roman"))
                .child(Radio::new("font-courier").label(if self.format == Format::Pdf {
                    "Courier Prime"
                } else {
                    "Courier New"
                }))
                .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                    this.font = fonts[*ix];
                    cx.notify();
                })),
        );
        let name = form_row("Name", cx).child(div().flex_1().child(Input::new(&self.legal_name).small()));
        let contact = form_row("Contact", cx).child(
            v_flex().flex_1().min_w_0().gap_1().child(Textarea::new(&self.contact).small()).child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Top left of the cover page. Kept in config.toml under [export], for every project."),
            ),
        );
        v_flex().gap_3().child(page).child(font).child(name).child(contact)
    }

    fn render_cover(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, warning) = (theme.muted_foreground, theme.warning);
        let value = match &self.cover {
            None => div().text_sm().text_color(muted).child("None"),
            Some((name, path)) if path.is_file() => div().text_sm().child(name.clone()),
            Some((name, _)) => div().text_sm().text_color(warning).child(format!("{name} (not found)")),
        };
        form_row("Cover", cx).child(
            v_flex().flex_1().min_w_0().gap_1().pt(px(5.)).child(value).child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Set cover under [export] in longhand.toml to a picture in the project (JPEG or PNG)."),
            ),
        )
    }
}

fn heading(text: &'static str, cx: &App) -> Div {
    div().text_xs().font_semibold().text_color(cx.theme().muted_foreground).child(text.to_uppercase())
}

/// Close the open dialog and open the manual at `section`, the way a picker
/// hands F1 to the workspace.
fn help(section: &'static str, window: &mut Window, cx: &mut App) {
    window.close_dialog(cx);
    cx.set_global(crate::manual::HelpRequest(section));
    // The dialog gives focus back to where it was, in the workspace, a
    // frame later; the request waits there for the workspace's handler.
    window.defer(cx, |window, cx| window.dispatch_action(Box::new(crate::workspace::Help), cx));
}

impl Focusable for ExportDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ExportDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        h_flex()
            .id("export-dialog")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_help))
            .items_start()
            // As tall as the tallest options, so the dialog doesn't jump.
            .min_h(px(320.))
            .gap_4()
            .child(self.render_formats(cx))
            .child(div().w(px(1.)).flex_none().self_stretch().bg(border))
            .child(self.render_options(cx))
    }
}

/// The project archive's one question: whether to include the history.
pub struct ArchiveDialog {
    pub include_history: bool,
    focus: FocusHandle,
}

impl ArchiveDialog {
    pub fn new(include_history: bool, cx: &mut Context<Self>) -> Self {
        Self { include_history, focus: cx.focus_handle() }
    }

    fn on_help(&mut self, _: &crate::workspace::Help, window: &mut Window, cx: &mut Context<Self>) {
        help(ARCHIVE_HELP, window, cx);
    }
}

impl Focusable for ArchiveDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ArchiveDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .id("archive-dialog")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_help))
            .gap_3()
            .child(div().text_sm().text_color(muted).child(
                "The whole project folder in one .longhand file, to keep as a backup or open on another computer. \
                 Exports are left out.",
            ))
            .child(Checkbox::new("archive-history").label("Include history").checked(self.include_history).on_click(
                cx.listener(|this, checked: &bool, _, cx| {
                    this.include_history = *checked;
                    cx.notify();
                }),
            ))
            .child(div().text_xs().text_color(muted).child(
                "Every version Longhand has committed. Without it, the archive is smaller and the copy starts a new \
                 history.",
            ))
    }
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that would import GPUI's `test` attribute.
    use std::path::{Path, PathBuf};

    use longhand_core::export::Format;
    use longhand_core::scene::SceneStatus;

    use super::{Summary, book_options, file_name, formats, media_type, with_extension};

    #[test]
    fn file_names_come_from_the_title() {
        assert_eq!(file_name("Harbour", "docx"), "Harbour.docx");
        assert_eq!(file_name("Either/Or: A Novel", "epub"), "Either-Or- A Novel.epub");
        assert_eq!(file_name("  ", "md"), "Manuscript.md");
        assert_eq!(file_name(".hidden", "md"), "hidden.md");
    }

    #[test]
    fn the_extension_is_added_when_missing() {
        assert_eq!(with_extension("/x/Harbour".into(), "docx"), PathBuf::from("/x/Harbour.docx"));
        assert_eq!(with_extension("/x/Harbour.DOCX".into(), "docx"), PathBuf::from("/x/Harbour.DOCX"));
        assert_eq!(with_extension("/x/Harbour v2.1".into(), "pdf"), PathBuf::from("/x/Harbour v2.1.pdf"));
    }

    #[test]
    fn cover_media_types_come_from_the_extension() {
        assert_eq!(media_type(Path::new("research/cover.JPG")), Some("image/jpeg"));
        assert_eq!(media_type(Path::new("cover.png")), Some("image/png"));
        assert_eq!(media_type(Path::new("cover.webp")), Some("image/webp"));
        assert_eq!(media_type(Path::new("cover.tiff")), None);
        assert_eq!(media_type(Path::new("cover")), None);
    }

    #[test]
    fn every_scene_is_asked_for_as_the_lowest_status() {
        assert_eq!(book_options(None).min_status, Some(SceneStatus::Idea));
        assert_eq!(book_options(Some(SceneStatus::Revised)).min_status, Some(SceneStatus::Revised));
    }

    #[test]
    fn pdf_is_offered_with_the_feature() {
        assert_eq!(formats().contains(&Format::Pdf), cfg!(feature = "pdf"));
        assert_eq!(formats()[0], Format::Docx);
    }

    #[test]
    fn summaries_count_and_pluralize() {
        let summary = Summary { chapters: 12, scenes: 48, words: 84_210 };
        assert_eq!(summary.to_string(), "12 chapters, 48 scenes, 84,210 words");
        assert_eq!(Summary { chapters: 1, scenes: 1, words: 1 }.to_string(), "1 chapter, 1 scene, 1 word");
    }
}
