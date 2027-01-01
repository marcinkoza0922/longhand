//! What is open in the editor area.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::note::{NoteMeta, NotePath};

use crate::binder::BinderRef;
use crate::editor::ProseEditor;
use crate::manual::view::ManualView;
use crate::manuscript::ManuscriptDoc;
use crate::progress::ProgressView;
use crate::sheet::EntitySheet;
use crate::story::calendar_editor::CalendarEditor;
use crate::story::issues_view::IssuesView;
use crate::story::knowledge_view::KnowledgeView;
use crate::story::record_sheet::RecordSheet;
use crate::story::timeline_view::TimelineView;

/// What the editor area shows.
pub(super) enum Doc {
    Document(Entity<ProseEditor>),
    Entity(Entity<EntitySheet>),
    Note(NoteDoc),
    Research(Entity<super::research::ResearchView>),
    Timeline(Entity<TimelineView>),
    Knowledge(Entity<KnowledgeView>),
    Issues(Entity<IssuesView>),
    /// An event, fact or thread.
    Record(Entity<RecordSheet>),
    Calendar(Entity<CalendarEditor>),
    /// The user manual, read-only.
    Manual(Entity<ManualView>),
    /// Full-page version history (`history_view`).
    History(Entity<crate::history_view::HistoryView>),
    /// Goals, words a day and sessions (`progress`).
    Progress(Entity<ProgressView>),
    /// Draft, Corkboard, Outline or Threads (`manuscript`).
    Manuscript(ManuscriptDoc),
    /// A manuscript being imported: the split view (`import`).
    Import(Entity<crate::import::view::ImportView>),
}

impl Doc {
    /// Share the pane's destination with views that wrap controls, change
    /// presentation, or lay out a fitted graph (docs/spec/workspace.md#ui-021).
    pub(super) fn reflow(&self, frame: crate::page::reflow::Reflow, cx: &mut App) {
        match self {
            Self::Manuscript(ManuscriptDoc::Corkboard(view)) => view.update(cx, |v, _| v.reflow = frame),
            Self::Manuscript(ManuscriptDoc::Outline(view)) => view.update(cx, |v, _| v.reflow = frame),
            Self::Manuscript(ManuscriptDoc::Threads(view)) => view.update(cx, |v, _| v.reflow = frame),
            Self::Issues(view) => view.update(cx, |v, _| v.reflow = frame),
            Self::Knowledge(view) => view.update(cx, |v, _| v.reflow = frame),
            Self::Timeline(view) => view.update(cx, |v, _| v.reflow = frame),
            Self::Import(view) => view.update(cx, |v, _| v.reflow = frame),
            Self::Calendar(view) => view.update(cx, |v, _| v.reflow = frame),
            Self::Manual(view) => view.update(cx, |v, _| v.reflow = frame),
            Self::History(view) => view.update(cx, |v, cx| {
                v.set_width(frame.width, cx);
                v.reflow = frame;
            }),
            Self::Document(_) | Self::Manuscript(ManuscriptDoc::Reading(_)) | Self::Entity(_)
            | Self::Note(_) | Self::Record(_) | Self::Research(_) | Self::Progress(_) => {}
        }
    }

    /// The entity that draws it.
    pub(super) fn entity_id(&self) -> EntityId {
        match self {
            Self::Document(v) | Self::Note(NoteDoc::Text(v)) => v.entity_id(),
            Self::Entity(v) | Self::Note(NoteDoc::Fields { sheet: v, .. }) => v.entity_id(),
            Self::Research(v) => v.entity_id(),
            Self::Timeline(v) => v.entity_id(),
            Self::Knowledge(v) => v.entity_id(),
            Self::Issues(v) => v.entity_id(),
            Self::Record(v) => v.entity_id(),
            Self::Calendar(v) => v.entity_id(),
            Self::Manual(v) => v.entity_id(),
            Self::History(v) => v.entity_id(),
            Self::Progress(v) => v.entity_id(),
            Self::Manuscript(doc) => doc.entity_id(),
            Self::Import(v) => v.entity_id(),
        }
    }
}

pub(super) struct OpenDoc {
    pub(super) target: BinderRef,
    pub(super) doc: Doc,
    pub(super) _subscription: Subscription,
}

impl OpenDoc {
    pub(super) fn document_id(&self) -> Option<&Slug> {
        match (&self.target, &self.doc) {
            (BinderRef::Document(id), Doc::Document(_)) => Some(id),
            _ => None,
        }
    }

    /// A document can be open on its own or mounted in a combined Draft.
    pub(super) fn editor_for_document(&self, id: &Slug, cx: &App) -> Option<Entity<ProseEditor>> {
        if let Doc::Manuscript(ManuscriptDoc::Reading(view)) = &self.doc {
            return view.read(cx).mounted_editor(id);
        }
        self.document_id().filter(|document_id| *document_id == id)?;
        self.prose(cx)
    }

    pub(super) fn note_path(&self) -> Option<&NotePath> {
        if let BinderRef::Note(path) = &self.target { Some(path) } else { None }
    }

    pub(super) fn sheet(&self) -> Option<&Entity<EntitySheet>> {
        match &self.doc {
            Doc::Entity(sheet) | Doc::Note(NoteDoc::Fields { sheet, .. }) => Some(sheet),
            Doc::Document(_) | Doc::Note(NoteDoc::Text(_)) | Doc::Manuscript(_) | Doc::Timeline(_)
            | Doc::Knowledge(_) | Doc::Issues(_) | Doc::Record(_) | Doc::Calendar(_) | Doc::Research(_)
            | Doc::Manual(_) | Doc::History(_) | Doc::Progress(_) | Doc::Import(_) => None,
        }
    }

    /// The active manuscript editor, entry Notes editor or note body.
    pub(super) fn prose(&self, cx: &App) -> Option<Entity<ProseEditor>> {
        match &self.doc {
            Doc::Document(editor) => Some(editor.clone()),
            Doc::Entity(sheet) => Some(sheet.read(cx).body().clone()),
            Doc::Note(note) => Some(note.body(cx)),
            Doc::Manuscript(ManuscriptDoc::Reading(view)) => view.read(cx).active_editor(),
            Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Issues(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_) | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_)
            | Doc::Import(_) => None,
        }
    }
}

/// An open note (`notes`).
pub(super) enum NoteDoc {
    /// The whole file.
    Text(Entity<ProseEditor>),
    /// A note with a template: its fields above the prose, on a sheet.
    Fields {
        sheet: Entity<EntitySheet>,
        /// As opened: what the sheet doesn't edit (the template) is kept.
        meta: NoteMeta,
    },
}

impl NoteDoc {
    /// The prose editor.
    pub(super) fn body(&self, cx: &App) -> Entity<ProseEditor> {
        match self {
            Self::Text(editor) => editor.clone(),
            Self::Fields { sheet, .. } => sheet.read(cx).body().clone(),
        }
    }

    /// The fields, if it has any, and the prose, as edited.
    pub(super) fn content(&self, cx: &App) -> (Option<NoteMeta>, String) {
        let fields = match self {
            Self::Text(_) => None,
            Self::Fields { sheet, meta } => Some(meta.with_fields(&sheet.read(cx).meta(cx))),
        };
        (fields, self.body(cx).read(cx).text(cx))
    }

    pub(super) fn focus(&self, window: &mut Window, cx: &mut App) {
        self.body(cx).update(cx, |body, cx| body.focus(window, cx));
    }
}
