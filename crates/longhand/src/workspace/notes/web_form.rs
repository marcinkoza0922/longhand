//! Destination selection and local web reference entry.

use std::cell::Cell;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use longhand_core::items::Section;
use longhand_core::note::web::{Bookmark, Source, valid_access_date};
use longhand_core::project::bookmark_stem;
use longhand_core::web::WebAddress;

use super::*;
use super::bookmark::{Change, Origin};

type Field = Entity<InputState>;
type Problem = (Field, String);

fn input(placeholder: &'static str, window: &mut Window, cx: &mut App) -> Field {
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
}

fn row(label: &'static str, field: &Field) -> Div {
    v_flex().gap_1().child(label).child(Input::new(field).aria_label(label))
}

fn optional(field: &Field, saved: Option<&String>, cx: &App) -> Result<Option<String>, Problem> {
    let value = field.read(cx).value();
    if saved.is_some_and(|saved| saved == value.as_ref()) {
        return Ok(saved.cloned());
    }
    let value = value.trim();
    if value.contains(['\r', '\n', '\0', '\u{85}', '\u{2028}', '\u{2029}']) {
        return Err((field.clone(), "Enter a single line of text.".into()));
    }
    Ok((!value.is_empty()).then(|| value.to_owned()))
}

#[derive(Clone)]
struct SourceFields {
    address: Field,
    author: Field,
    publication: Field,
    accessed: Field,
}

impl SourceFields {
    fn read(&self, cx: &App, title: Option<&Field>, saved: Option<&Source>) -> Result<Source, Problem> {
        let address = WebAddress::parse_single(&self.address.read(cx).value())
            .map_err(|error| (self.address.clone(), error.to_string()))?;
        if let Some(title) = title {
            bookmark_stem(&title.read(cx).value()).map_err(|error| (title.clone(), error.to_string()))?;
        }
        let author = optional(&self.author, saved.and_then(|source| source.author.as_ref()), cx)?;
        let publication = optional(&self.publication, saved.and_then(|source| source.publication.as_ref()), cx)?;
        let accessed = optional(&self.accessed, None, cx)?;
        if accessed.as_deref().is_some_and(|date| !valid_access_date(date)) {
            return Err((self.accessed.clone(), "Enter a valid date in YYYY-MM-DD format.".into()));
        }
        Ok(Source {
            url: address.supplied().to_owned(),
            author,
            publication,
            accessed,
        })
    }

    fn details(&self) -> Div {
        v_flex().gap_2()
            .child("Source details")
            .child(row("Author", &self.author))
            .child(row("Publication", &self.publication))
            .child(row("Access date", &self.accessed))
    }
}

#[derive(Clone, PartialEq)]
struct Destination {
    section: Section,
    folder: Option<NotePath>,
}

impl Destination {
    fn label(&self) -> String {
        let root = match self.section {
            Section::Notes => "Notes",
            Section::Research => "Research",
        };
        self.folder.as_ref().map_or_else(|| root.to_owned(), |folder| format!("{root} / {folder}"))
    }
}

#[derive(Clone)]
enum Mode {
    Create { generation: u64, destination: Destination, title: Field },
    Edit(Box<Origin>),
}

#[derive(Clone)]
struct Form {
    mode: Mode,
    source: SourceFields,
    error: Option<String>,
}

impl Form {
    fn create(fields: &SourceFields, destination: &Destination, title: &Field, ws: &mut Workspace, cx: &mut Context<Workspace>) -> Result<NotePath, Problem> {
        let source = fields.read(cx, Some(title), None)?;
        Bookmark::new(&source).map_err(|_| {
            let field = if source.publication.is_some() { &fields.publication } else { &fields.author };
            (field.clone(), "Shorten the source details. The web reference must fit in 1 MiB.".into())
        })?;
        if !ws.save_to_leave(cx) {
            return Err((title.clone(), "Save the current document before creating a web page.".into()));
        }
        ws.create_bookmark(destination.section, destination.folder.as_ref(), &title.read(cx).value(), &source, cx)
            .map_err(|error| (title.clone(), format!("{error} Choose another title or folder.")))
    }

    fn submit(&mut self, ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Result<(), Problem> {
        match &mut self.mode {
            Mode::Create { generation, destination, title } => {
                if *generation == ws.web_generation.get() {
                    let path = Self::create(&self.source, destination, title, ws, cx)?;
                    ws.open_created_bookmark(path, window, cx);
                }
                Ok(())
            }
            Mode::Edit(origin) => {
                let source = self.source.read(cx, None, Some(origin.source()))?;
                ws.save_bookmark(origin, &Change::Source(source), cx)
                    .map(|_| ())
                    .map_err(|error| (self.source.address.clone(), error.to_string()))
            }
        }
    }
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = cx.theme().danger;
        let (hint, title) = match &self.mode {
            Mode::Create { destination, title, .. } => (destination.label(), Some(row("Title *", title))),
            Mode::Edit(_) => ("Saved excerpts keep their original addresses and source details.".into(), None),
        };
        let body = v_flex().gap_3()
            .child(hint)
            .children(self.error.as_ref().map(|message| div().text_color(error).child(message.clone())))
            .child(row("Web address *", &self.source.address))
            .children(title)
            .child(self.source.details());
        crate::sheet::tab_moves_focus(div().id("web-form")
            .max_h(window.viewport_size().height * 0.68)
            .pr_3().child(body).overflow_y_scrollbar())
    }
}

impl Workspace {
    pub(super) fn on_edit_source(&mut self, _: &EditBookmarkSource, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(origin) = self.bookmark_origin(cx) {
            edit_source(origin, window, cx);
        }
    }

    pub(super) fn on_add_web_page(&mut self, _: &AddWebPage, window: &mut Window, cx: &mut Context<Self>) {
        let section = if self.research_place(cx) { Section::Research } else { Section::Notes };
        let current = Destination { section, folder: self.new_note_place(cx) };
        let mut places = vec![current.clone()];
        for section in [Section::Notes, Section::Research] {
            let root = Destination { section, folder: None };
            if root != current {
                places.push(root);
            }
            places.extend(self.project.page_folders()
                .filter(|folder| folder.section() == section && Some(*folder) != current.folder.as_ref())
                .map(|folder| Destination { section, folder: Some(folder.clone()) }));
        }
        let items = places.iter().map(|place| PickerItem::new(place.label())).collect();
        let workspace = cx.entity().downgrade();
        let generation = self.web_generation.get();
        Picker::open("Add web page to…", items, move |index, window, cx| {
            if let Some(destination) = places.get(index) {
                workspace.update(cx, |ws, cx| {
                    if ws.web_generation.get() == generation {
                        show_form(destination.clone(), generation, Prefill::Manual, window, cx);
                    }
                }).ok(); // Window closed.
            }
        }, window, cx);
    }
}

enum Prefill {
    Manual,
    Invalid,
    Address(String),
}

impl Prefill {
    fn clipboard(item: Option<ClipboardItem>) -> Self {
        let Some([ClipboardEntry::String(text)]) = item.as_ref().map(ClipboardItem::entries) else {
            return Self::Invalid;
        };
        match WebAddress::parse_single(text.text()) {
            Ok(address) => Self::Address(address.supplied().to_owned()),
            Err(_) => Self::Invalid,
        }
    }
}

#[cfg(test)]
pub(in crate::workspace) struct FolderReads(pub usize);
#[cfg(test)]
impl Global for FolderReads {}

impl Workspace {
    pub(in crate::workspace) fn on_paste_web_address(&mut self, _: &PasteWebAddress, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.command_row(cx) else { return };
        let destination = match BinderRef::parse(&row) {
            Some(BinderRef::NoteFolder(_) | BinderRef::ResearchFolder(_)) => Destination {
                section: if self.research_place(cx) { Section::Research } else { Section::Notes },
                folder: self.new_note_place(cx),
            },
            _ if row == crate::binder::NOTES.id() => Destination { section: Section::Notes, folder: None },
            _ if row == crate::binder::RESEARCH.id() => Destination { section: Section::Research, folder: None },
            _ => return,
        };
        if self.context_row.is_some() {
            self.binder.update(cx, |tree, cx| tree.focus(window, cx));
        }
        let tree = self.binder.read(cx);
        let focus = tree.focus_handle(cx);
        if !focus.is_focused(window) || tree.index_of(&row).is_none() {
            return;
        }
        let selected = tree.selected_item().map(|item| item.id.clone());
        let generation = self.web_generation.get();
        let project = self.project.root().to_path_buf();
        #[cfg(test)]
        if cx.has_global::<FolderReads>() {
            cx.global_mut::<FolderReads>().0 += 1;
        }
        let read = cx.read_from_clipboard_async();
        cx.spawn_in(window, async move |ws, cx| {
            let item = read.await.ok().flatten();
            ws.update_in(cx, |ws, window, cx| {
                let tree = ws.binder.read(cx);
                if ws.web_generation.get() == generation && ws.project.root() == project
                    && focus.is_focused(window) && tree.index_of(&row).is_some()
                    && tree.selected_item().map(|item| &item.id) == selected.as_ref()
                {
                    show_form(destination, generation, Prefill::clipboard(item), window, cx);
                }
            }).ok(); // Window closed.
        }).detach();
    }
}

fn fields(window: &mut Window, cx: &mut App) -> SourceFields {
    SourceFields {
        address: input("https://", window, cx),
        author: input("None", window, cx),
        publication: input("None", window, cx),
        accessed: input("YYYY-MM-DD", window, cx),
    }
}

pub(super) fn edit_source(origin: Origin, window: &mut Window, cx: &mut Context<Workspace>) {
    let source = fields(window, cx);
    let saved = origin.source();
    for (field, value) in [
        (&source.address, Some(&saved.url)),
        (&source.author, saved.author.as_ref()),
        (&source.publication, saved.publication.as_ref()),
        (&source.accessed, saved.accessed.as_ref()),
    ] {
        if let Some(value) = value {
            field.update(cx, |field, cx| field.set_value(value.clone(), window, cx));
        }
    }
    let initial = source.address.clone();
    let form = Form { mode: Mode::Edit(Box::new(origin)), source, error: None };
    show_dialog(form, initial, window, cx);
}

fn show_form(destination: Destination, generation: u64, prefill: Prefill, window: &mut Window, cx: &mut Context<Workspace>) {
    let source = fields(window, cx);
    let title = input("Page name", window, cx);
    let initial = if let Prefill::Address(value) = &prefill {
        source.address.update(cx, |field, cx| field.set_value(value.clone(), window, cx));
        title.clone()
    } else {
        source.address.clone()
    };
    let form = Form {
        mode: Mode::Create { generation, destination, title },
        source,
        error: matches!(prefill, Prefill::Invalid).then(|| {
            "Copy one HTTP or HTTPS address as plain text, or enter it here.".into()
        }),
    };
    show_dialog(form, initial, window, cx);
}

fn show_dialog(form: Form, initial: Field, window: &mut Window, cx: &mut Context<Workspace>) {
    let (title, button, label) = match &form.mode {
        Mode::Create { .. } => ("Add web page", "create-web-page", "Create"),
        Mode::Edit(_) => ("Edit source", "save-web-source", "Save"),
    };
    let form = cx.new(|_| form);
    let workspace = cx.entity().downgrade();
    let first = Cell::new(true);
    window.open_dialog(cx, move |dialog, window, cx| {
        if first.replace(false) {
            initial.update(cx, |input, cx| input.focus(window, cx));
        }
        let (submit, workspace) = (form.clone(), workspace.clone());
        dialog.title(title)
            .child(form.clone())
            .footer(DialogFooter::new()
                .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                .child(DialogAction::new().child(Button::new(button)
                    .debug_selector(move || button.into()).primary().label(label))))
            .on_ok(move |_, window, cx| {
                workspace.update(cx, |ws, cx| {
                    match submit.read(cx).clone().submit(ws, window, cx) {
                        Ok(()) => true,
                        Err((field, error)) => {
                            submit.update(cx, |form, cx| {
                                form.error = Some(error);
                                cx.notify();
                            });
                            field.update(cx, |input, cx| input.focus(window, cx));
                            false
                        }
                    }
                }).unwrap_or(true)
            })
    });
}

impl Workspace {
    pub(in crate::workspace) fn open_created_bookmark(&mut self, path: NotePath, window: &mut Window, cx: &mut Context<Self>) {
        let item = BinderRef::Note(path.clone());
        if let Some(note) = self.project.note(&path)
            && self.project.check_bookmark(&path, &note.to_text()).is_ok()
        {
            self.install_note(path.clone(), super::super::open::Arrival::Remember(false), window, cx);
        }
        let opened = self.open_note_path() == Some(&path);
        if opened {
            self.focus_open_after_dialog(window, cx);
        } else if self.binder_filter.read(cx).value().trim().is_empty() {
            // Selecting the row would preview it and retry the failed open.
            self.binder.update(cx, |tree, cx| tree.reveal_item(&item.id(), ScrollStrategy::Nearest, cx));
        }
        let hidden = self.binder.read(cx).index_of(&item.id()).is_none();
        self.binder_reveal = hidden.then_some(item);
        let message = match (opened, hidden) {
            (true, false) => return,
            (true, true) => "Choose Reveal to show it in the binder.",
            (false, false) => "Open the saved page from the binder.",
            (false, true) => "Choose Reveal, then open the saved page from the binder.",
        };
        self.notice = Some(format!("Saved {}. {message}", path.to_project()).into());
        cx.notify();
    }
}
