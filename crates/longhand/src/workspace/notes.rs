//! Notes in the workspace (`docs/design/sections/notes.md`): opening one,
//! new notes and folders, renaming and moving them, and their templates.
//! Deleting is in `deleting`, moving to the Codex and back in
//! `codex_moves`, and what the binder needs in `rows`.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::EntityType;
use longhand_core::note::{NOTE_KEYS, NoteMeta, NotePath};

use super::doc::NoteDoc;
use super::{Doc, FocusEditor, OpenDoc, Workspace};
use crate::binder::BinderRef;
use crate::editor::{SceneEditor, SceneEditorEvent, ProseKind};
use crate::picker::{Picked, Picker, PickerItem};
use crate::sheet::{EntitySheet, EntitySheetEvent};

mod codex_moves;
mod deleting;
mod quick;
pub(super) use quick::Draft;
pub use quick::SendSelectionToNotes;
mod rows;
pub(super) use codex_moves::left_behind;
pub(super) use rows::{ExpandedNotes, divider};

actions!(
    workspace,
    [
        /// Make a note in the selected folder of Notes, or beside the selected note.
        NewNote,
        /// Make a folder in Notes, in the selected one or beside the selected note.
        NewNoteFolder,
        /// Make a note with the fields of an entity type, such as a character's.
        NewNoteFromTemplate,
        /// Give the selected note the fields of an entity type, or take its template away.
        SetNoteTemplate,
        /// Move the selected note or folder to another folder of Notes.
        MoveNote,
        /// Make the selected note an entry of the Codex.
        MoveToCodex,
        /// Make the selected Codex entry a note, which nothing links to.
        MoveToNotes,
    ]
);

/// Around an open note, so that help is about notes.
pub(super) const NOTE_CONTEXT: &str = "Note";

const NAME_DETAIL: &str = "Name (the file's name too)";

mod proofreading;

impl Workspace {
    /// The notes' commands, on the workspace's root element.
    pub(super) fn note_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(Self::on_new_note))
            .on_action(cx.listener(Self::on_quick_note))
            .on_action(cx.listener(Self::on_send_selection))
            .on_action(cx.listener(Self::on_new_note_folder))
            .on_action(cx.listener(Self::on_new_note_from_template))
            .on_action(cx.listener(Self::on_set_note_template))
            .on_action(cx.listener(Self::on_move_note))
            .on_action(cx.listener(Self::on_move_to_codex))
            .on_action(cx.listener(Self::on_move_to_notes))
    }

    // ---- Opening ----------------------------------------------------------

    pub(super) fn open_note(&mut self, path: NotePath, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.visit_note(path, super::open::Arrival::Remember(focus), window, cx);
    }

    pub(super) fn visit_note(&mut self, path: NotePath, arrival: super::open::Arrival, window: &mut Window, cx: &mut Context<Self>) {
        let target = BinderRef::Note(path.clone());
        let again = path.clone();
        if !self.prepare_visit(&target, &arrival, move |this, arrival, window, cx| {
            this.visit_note(again, arrival, window, cx);
        }, window, cx) {
            return;
        }
        let Some(note) = self.project.note(&path) else { return };
        let prose = note.prose().to_owned();
        let (links, checker) = (self.links(None), self.checker.clone());
        let (doc, subscription) = match note.meta().cloned() {
            None => {
                let kind = if path.is_plain_text() { ProseKind::PlainText } else { ProseKind::Formatted };
                let editor = cx.new(|cx| SceneEditor::new(&prose, kind, window, cx));
                let subscription = cx.subscribe_in(&editor, window, Self::on_note_event);
                (NoteDoc::Text(editor), subscription)
            }
            Some(meta) => {
                let ty = self.note_type(&meta);
                let (fields, cards) = (meta.as_entity(path.name()), self.cards.clone());
                let template = meta.template.clone();
                let sheet = cx.new(|cx| {
                    let mut sheet = EntitySheet::new(
                        fields,
                        &prose,
                        ty,
                        cards,
                        |body, cx| {
                            body.set_links(Some(links.clone()), cx);
                            body.set_has_languages(self.language_field().is_some());
                            body.set_checker(checker.clone(), cx);
                        },
                        window,
                        cx,
                    );
                    sheet.update_targets(&self.project, cx);
                    sheet.show_as_note(template);
                    sheet
                });
                let subscription = cx.subscribe_in(&sheet, window, Self::on_note_sheet_event);
                (NoteDoc::Fields { sheet, meta }, subscription)
            }
        };
        if let NoteDoc::Text(editor) = &doc {
            editor.update(cx, |body, cx| {
                body.set_links(Some(links), cx);
                body.set_has_languages(self.language_field().is_some());
                body.set_checker(checker, cx);
            });
        }
        self.load_note_decisions(&path, &doc, cx);
        self.install_visit(OpenDoc { target, doc: Doc::Note(doc), _subscription: subscription }, arrival, window, cx);
    }

    /// The type whose fields a note with a template shows.
    pub(super) fn note_type(&self, meta: &NoteMeta) -> Option<EntityType> {
        let mut ty = self.project.resolved_entity_type(&meta.kind()?)?;
        // A note needs these keys for itself: such a field shows with the
        // others, read-only.
        ty.fields.retain(|field| !NOTE_KEYS.contains(&field.key.as_str()));
        Some(ty)
    }


    fn on_note_event(
        &mut self,
        editor: &Entity<SceneEditor>,
        event: &SceneEditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.is_request() {
            self.lead_from(editor.entity_id(), window, cx);
        }
        match event {
            SceneEditorEvent::Changed => self.schedule_save(window, cx),
            SceneEditorEvent::SelectionChanged => cx.notify(),
            SceneEditorEvent::OpenEntity { id, to_side } => self.open_linked(id, *to_side, window, cx),
            SceneEditorEvent::Create(create) => self.create_for(create, window, cx),
            SceneEditorEvent::AddAlias(id, name) => self.add_alias(id, name, window, cx),
            SceneEditorEvent::AddToDictionary(word) => self.add_to_dictionary(word, cx),
            SceneEditorEvent::AddToLanguageLexicon(word) => {
                self.add_word_to_language_lexicon(word, window, cx)
            }
            SceneEditorEvent::IgnoreHere { issue, quote, revision } => self.ignore_note(editor, issue, quote, revision, cx),
            SceneEditorEvent::IgnoreDiagnostic { rule, text } => self.ignore_diagnostic(rule, text, cx),
            // Comments and findings are about scenes.
            SceneEditorEvent::TitleChanged(_)
            | SceneEditorEvent::AnnotationsChanged
            | SceneEditorEvent::Review(_)
            | SceneEditorEvent::Finding(_)
            | SceneEditorEvent::Focused
            | SceneEditorEvent::DiagnosticsChanged
            | SceneEditorEvent::HeightChanged
            | SceneEditorEvent::BoundaryUp
            | SceneEditorEvent::BoundaryDown => {}
        }
    }

    fn on_note_sheet_event(
        &mut self,
        sheet: &Entity<EntitySheet>,
        event: &EntitySheetEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.is_request() {
            self.lead_from(sheet.entity_id(), window, cx);
        }
        match event {
            EntitySheetEvent::Changed => self.schedule_save(window, cx),
            EntitySheetEvent::DiagnosticsChanged | EntitySheetEvent::SelectionChanged => cx.notify(),
            EntitySheetEvent::OpenEntity { id, to_side } => self.open_linked(id, *to_side, window, cx),
            EntitySheetEvent::OpenManuscript(item) => self.go_to(item.clone(), false, window, cx),
            EntitySheetEvent::Create(create) => self.create_for(create, window, cx),
            EntitySheetEvent::AddAlias(id, name) => self.add_alias(id, name, window, cx),
            EntitySheetEvent::AddToDictionary(word) => self.add_to_dictionary(word, cx),
            EntitySheetEvent::AddToLanguageLexicon(word) => {
                self.add_word_to_language_lexicon(word, window, cx)
            }
            EntitySheetEvent::IgnoreHere { issue, quote, revision } => self.ignore_note(&sheet.read(cx).body().clone(), issue, quote, revision, cx),
            EntitySheetEvent::IgnoreDiagnostic { rule, text } => self.ignore_diagnostic(rule, text, cx),
            EntitySheetEvent::ChooseDate(ix) => self.choose_field_date(sheet, *ix, window, cx),
            EntitySheetEvent::PreviewAt(point) => self.preview_sheet_at(sheet, point.clone(), cx),
            EntitySheetEvent::OpenFact(id) => {
                self.open_record(longhand_core::story::RecordKind::Fact, id.clone(), true, window, cx);
            }
            // A note is not an entity, so it has no staleness, type switching, or entity knowledge links.
            EntitySheetEvent::ReviewMark(_) | EntitySheetEvent::Review(_) | EntitySheetEvent::Feedback(..) | EntitySheetEvent::Finding(_) | EntitySheetEvent::FeedbackChanged | EntitySheetEvent::MarkUpToDate(_)
            | EntitySheetEvent::EditStarted
            | EntitySheetEvent::SaveRequested
            | EntitySheetEvent::EditFinished
            | EntitySheetEvent::ChangeType(_)
            | EntitySheetEvent::EditFact(_)
            | EntitySheetEvent::RemoveSubjectFact { .. }
            | EntitySheetEvent::SetKnowledge { .. }
            | EntitySheetEvent::TrackFieldFact { .. }
            | EntitySheetEvent::OpenFactBuilder { .. }
            | EntitySheetEvent::EndOrChangeFact { .. }
            | EntitySheetEvent::DeleteFact(_)
            | EntitySheetEvent::QuickAddRoute { .. }
            | EntitySheetEvent::DeleteRoute(_)
            | EntitySheetEvent::OpenWorldSettings
            | EntitySheetEvent::EditAppearance { .. }
            | EntitySheetEvent::EditAppearanceTable { .. }
            | EntitySheetEvent::EditLexicon { .. } => {}
        }
    }

    /// Names and links in the open note, after the Codex changed.
    pub(super) fn update_note_links(&self, note: &NoteDoc, cx: &mut Context<Self>) {
        let (links, cards) = (self.links(None), self.cards.clone());
        note.body(cx).update(cx, |body, cx| body.set_links(Some(links), cx));
        if let NoteDoc::Fields { sheet, .. } = note {
            sheet.update(cx, |sheet, cx| {
                sheet.set_cards(cards, cx);
                sheet.update_targets(&self.project, cx);
            });
        }
    }

    // ---- What the commands apply to ----------------------------------------

    /// The note or folder the binder has selected, or, with nothing
    /// selected, the open note.
    pub(super) fn selected_in_notes(&self, cx: &App) -> Option<BinderRef> {
        let item = self.target(cx);
        item.filter(|item| matches!(item, BinderRef::Note(_) | BinderRef::NoteFolder(_)))
    }

    /// The note the commands for one apply to.
    pub(super) fn target_note(&self, cx: &App) -> Option<NotePath> {
        match self.selected_in_notes(cx) {
            Some(BinderRef::Note(path)) => Some(path),
            _ => None,
        }
    }

    /// Where a new note or folder goes: the selected folder, or the folder
    /// of the selected note; the top of Notes when something else is.
    fn new_note_place(&self, cx: &App) -> Option<NotePath> {
        let item = self.selected_in_notes(cx)?;
        if let BinderRef::Note(path) = item {
            path.parent()
        } else if let BinderRef::NoteFolder(path) = item {
            Some(path)
        } else {
            None
        }
    }

    // ---- Creating -----------------------------------------------------------

    fn on_new_note(&mut self, _: &NewNote, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_note_name("New note", None, window, cx);
    }

    fn on_new_note_from_template(&mut self, _: &NewNoteFromTemplate, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_type("New note with the fields of…", super::create::Choices::Entities, window, cx, |this, kind, window, cx| {
            let name = this.project.entity_type(&kind).map_or_else(String::new, |ty| ty.name.to_lowercase());
            this.ask_note_name(&format!("New note with {name} fields"), Some(kind), window, cx);
        });
    }

    fn ask_note_name(&mut self, title: &str, template: Option<Slug>, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.new_note_place(cx);
        self.prompt(in_folder(title, folder.as_ref()), NAME_DETAIL, String::new(), "Create", move |this, name, window, cx| {
            let made = this.project.create_note(folder.as_ref(), &name, template.as_ref());
            let path = made.map_err(|e| e.to_string())?;
            this.notes_changed(cx);
            this.open_note(path, false, window, cx);
            this.focus_open_after_dialog(window, cx);
            Ok(())
        }, window, cx);
    }

    fn on_new_note_folder(&mut self, _: &NewNoteFolder, window: &mut Window, cx: &mut Context<Self>) {
        let parent = self.new_note_place(cx);
        self.prompt(in_folder("New folder", parent.as_ref()), NAME_DETAIL, String::new(), "Create", move |this, name, _, cx| {
            let path = this.project.create_note_folder(parent.as_ref(), &name).map_err(|e| e.to_string())?;
            this.notes_changed(cx);
            this.select_in_binder(&BinderRef::NoteFolder(path), cx);
            Ok(())
        }, window, cx);
    }

    /// Give the keyboard to what is open once the dialog that led to it has
    /// closed and put it back where it was.
    fn focus_open_after_dialog(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            // Gone with its window.
            this.update_in(cx, |this, window, cx| this.on_focus_editor(&FocusEditor, window, cx)).ok();
        })
        .detach();
    }

    // ---- Changing ----------------------------------------------------------

    fn on_set_note_template(&mut self, _: &SetNoteTemplate, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.target_note(cx) else {
            return self.report("Select a note to choose a template for.".into(), cx);
        };
        let current = self.project.note(&path).and_then(|note| note.meta()).map(|meta| meta.template.clone());
        let types = self.project.entity_types().filter(|(id, _)| Some(id.as_str()) != current.as_deref());
        let (mut choices, mut items): (Vec<Option<Slug>>, Vec<PickerItem>) =
            types.map(|(id, ty)| (Some(id.clone()), PickerItem::new(format!("{} fields", ty.name)))).unzip();
        if current.is_some() {
            choices.push(None);
            items.push(PickerItem::new("No template").detail("Its fields stay in the file"));
        }
        let this = cx.entity().downgrade();
        Picker::open(
            format!("Template of “{}”…", path.name()),
            items,
            move |ix, window, cx| {
                let Some(kind) = choices.get(ix) else { return };
                // Gone with its window.
                this.update(cx, |this, cx| this.set_note_template(&path, kind.as_ref(), window, cx)).ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn set_note_template(
        &mut self,
        path: &NotePath,
        kind: Option<&Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self.is_open(&BinderRef::Note(path.clone()));
        if open && !self.save_to_leave(cx) {
            return self.report(format!("“{}” has edits that can't be saved.", path.name()).into(), cx);
        }
        match self.project.set_note_template(path, kind) {
            Ok(()) => {
                if open {
                    self.reopen(true, window, cx);
                }
                self.notes_changed(cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn rename_note(&mut self, path: NotePath, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.project.has_note_folder(&path);
        let (title, name) = if folder { ("Rename folder", path.file_name()) } else { ("Rename note", path.name()) };
        self.prompt(title, NAME_DETAIL, name.to_owned(), "Rename", move |this, name, _, cx| {
            this.before_rename(cx).map_err(|e| e.to_string())?;
            let new = this.project.rename_note(&path, &name).map_err(|e| e.to_string())?;
            this.note_moved(&path, &new, cx);
            this.commit_move(&path.to_project(), &new.to_project(), cx);
            Ok(())
        }, window, cx);
    }

    /// "Move to folder…": pick one of the folders, or the top of Notes.
    pub(super) fn on_move_note(&mut self, _: &MoveNote, window: &mut Window, cx: &mut Context<Self>) {
        let moving = match self.selected_in_notes(cx) {
            Some(BinderRef::Note(path) | BinderRef::NoteFolder(path)) => path,
            _ => match self.target_note(cx) {
                Some(path) => path,
                None => return self.report("Select a note or a folder in Notes to move.".into(), cx),
            },
        };
        let here = moving.parent();
        let into = |folder: &&NotePath| **folder != moving && !folder.is_in(&moving);
        let folders = self.project.note_folders().into_iter().filter(into).cloned().map(Some);
        let places: Vec<Option<NotePath>> = std::iter::once(None).chain(folders).filter(|p| *p != here).collect();
        let title = format!("Move “{}” to…", moving.name());
        self.pick_folder(title, places, window, cx, move |this, folder, _, cx| {
            this.move_note_into(&moving, folder.as_ref(), cx);
        });
    }

    /// Move a note or a folder into `folder`, or to the top of Notes.
    pub(super) fn move_note_into(&mut self, moving: &NotePath, folder: Option<&NotePath>, cx: &mut Context<Self>) {
        if let Err(e) = self.before_rename(cx) {
            return self.report_error(e, cx);
        }
        match self.project.move_note(moving, folder) {
            Ok(new) => {
                self.note_moved(moving, &new, cx);
                self.record_note_move(moving, &new, cx);
                self.commit_move(&moving.to_project(), &new.to_project(), cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// Pick one of `places`: folders of Notes, or (`None`) its top; or make
    /// a folder.
    fn pick_folder(
        &mut self,
        title: String,
        places: Vec<Option<NotePath>>,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl Fn(&mut Self, Option<NotePath>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let items = places.iter().map(|place| match place {
            None => PickerItem::new("Notes").detail("In no folder"),
            Some(folder) => {
                let item = PickerItem::new(folder.file_name().to_owned());
                folder.parent().map_or(item.clone(), |parent| item.detail(format!("in {parent}")))
            }
        });
        let items = items.collect();
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            title,
            items,
            "New folder",
            move |picked, window, cx| {
                let picked = this.update(cx, |this, cx| {
                    let place = match picked {
                        Picked::Item(ix) => places.get(ix).cloned(),
                        Picked::New(name) => match this.project.create_note_folder(None, &name) {
                            Ok(folder) => Some(Some(folder)),
                            Err(e) => return this.report_error(e, cx),
                        },
                    };
                    if let Some(place) = place {
                        this.notes_changed(cx);
                        then(this, place, window, cx);
                    }
                });
                picked.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// A note or a folder is now at `to`: what is open, what was open
    /// lately and the binder follow.
    pub(super) fn note_moved(&mut self, from: &NotePath, to: &NotePath, cx: &mut Context<Self>) {
        let moved = |item: &BinderRef| {
            if let BinderRef::Note(path) = item {
                path.moved(from, to).map(BinderRef::Note)
            } else if let BinderRef::NoteFolder(path) = item {
                path.moved(from, to).map(BinderRef::NoteFolder)
            } else {
                None
            }
        };
        if let Some(open) = &mut self.pane.open
            && let Some(target) = moved(&open.target)
        {
            open.target = target;
            if let (Some(path), Doc::Note(NoteDoc::Fields { sheet, .. })) = (open.note_path(), &open.doc) {
                let name = path.name().to_owned();
                sheet.update(cx, |sheet, cx| sheet.set_note_name(name, cx));
            }
        }
        self.documents_moved(moved);
        let follow = |id: &str| BinderRef::parse(id).as_ref().and_then(moved).map(|item| item.id());
        for id in &mut self.recent_items {
            if let Some(new) = follow(id) {
                *id = new.to_string();
            }
        }
        let rows = std::mem::take(&mut self.expanded_notes.rows).into_iter();
        self.expanded_notes.rows = rows.map(|(id, expanded)| (follow(&id).unwrap_or(id), expanded)).collect();
        self.notes_changed(cx);
        let folder = self.project.has_note_folder(to);
        let item = if folder { BinderRef::NoteFolder(to.clone()) } else { BinderRef::Note(to.clone()) };
        self.select_in_binder(&item, cx);
        self.history_changed(cx);
        self.persist_ui_state(cx);
    }

    /// After notes or folders were added, moved, renamed or removed.
    pub(super) fn notes_changed(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.refresh_binder(cx);
        self.schedule_commit(cx);
    }
}

/// `title`, and the folder it is about.
fn in_folder(title: &str, folder: Option<&NotePath>) -> String {
    folder.map_or_else(|| title.to_owned(), |folder| format!("{title} in “{}”", folder.file_name()))
}
