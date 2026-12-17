//! What is open in the editor area.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::note::{NoteMeta, NotePath};

use crate::binder::BinderRef;
use crate::editor::SceneEditor;
use crate::manual::view::ManualView;
use crate::manuscript::ManuscriptDoc;
use crate::progress::ProgressView;
use crate::sheet::EntitySheet;
use crate::story::calendar_editor::CalendarEditor;
use crate::story::findings_view::FindingsView;
use crate::story::knowledge_view::KnowledgeView;
use crate::story::record_sheet::RecordSheet;
use crate::story::thread_graph::ThreadGraph;
use crate::story::timeline_view::TimelineView;
use crate::type_editor::TypeEditor;

/// What the editor area shows.
pub(super) enum Doc {
    Scene(Entity<SceneEditor>),
    Entity(Entity<EntitySheet>),
    Note(NoteDoc),
    Research(Entity<super::research::ResearchView>),
    Editorial(super::editorial::EditorialDoc),
    Type(Entity<TypeEditor>),
    Timeline(Entity<TimelineView>),
    Knowledge(Entity<KnowledgeView>),
    Threads(Entity<ThreadGraph>),
    Findings(Entity<FindingsView>),
    /// An event, fact or thread.
    Record(Entity<RecordSheet>),
    Calendar(Entity<CalendarEditor>),
    /// The user manual, read-only.
    Manual(Entity<ManualView>),
    /// The writer's settings (`settings`).
    Settings(Entity<crate::settings::SettingsView>),
    /// Goals, words a day and sessions (`progress`).
    Progress(Entity<ProgressView>),
    /// The corkboard, the outline or the pages to read (`manuscript`).
    Manuscript(ManuscriptDoc),
    /// A manuscript being imported: the split view (`import`).
    Import(Entity<crate::import::view::ImportView>),
}

impl Doc {
    /// The entity that draws it.
    pub(super) fn entity_id(&self) -> EntityId {
        match self {
            Self::Scene(v) | Self::Note(NoteDoc::Text(v)) => v.entity_id(),
            Self::Entity(v) | Self::Note(NoteDoc::Fields { sheet: v, .. }) => v.entity_id(),
            Self::Research(v) => v.entity_id(),
            Self::Editorial(doc) => doc.entity_id(),
            Self::Type(v) => v.entity_id(),
            Self::Timeline(v) => v.entity_id(),
            Self::Knowledge(v) => v.entity_id(),
            Self::Threads(v) => v.entity_id(),
            Self::Findings(v) => v.entity_id(),
            Self::Record(v) => v.entity_id(),
            Self::Calendar(v) => v.entity_id(),
            Self::Manual(v) => v.entity_id(),
            Self::Settings(v) => v.entity_id(),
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
    pub(super) fn scene_id(&self) -> Option<&Slug> {
        match (&self.target, &self.doc) {
            (BinderRef::Scene(id), Doc::Scene(_)) => Some(id),
            _ => None,
        }
    }

    pub(super) fn note_path(&self) -> Option<&NotePath> {
        if let BinderRef::Note(path) = &self.target { Some(path) } else { None }
    }

    /// The prose editor: a scene's, or the body of an entity sheet or a note.
    pub(super) fn prose(&self, cx: &App) -> Option<Entity<SceneEditor>> {
        match &self.doc {
            Doc::Scene(editor) => Some(editor.clone()),
            Doc::Entity(sheet) => Some(sheet.read(cx).body().clone()),
            Doc::Note(note) => Some(note.body(cx)),
            Doc::Type(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Threads(_)
            | Doc::Findings(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_) | Doc::Editorial(_) | Doc::Manual(_)
            | Doc::Settings(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_)
            | Doc::Import(_) => None,
        }
    }
}

/// An open note (`notes`).
pub(super) enum NoteDoc {
    /// The whole file.
    Text(Entity<SceneEditor>),
    /// A note with a template: its fields above the prose, on a sheet.
    Fields {
        sheet: Entity<EntitySheet>,
        /// As opened: what the sheet doesn't edit (the template) is kept.
        meta: NoteMeta,
    },
}

impl NoteDoc {
    /// The prose editor.
    pub(super) fn body(&self, cx: &App) -> Entity<SceneEditor> {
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
