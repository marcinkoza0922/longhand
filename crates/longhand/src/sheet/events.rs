//! Events emitted by [`super::EntitySheet`] to the workspace.

use longhand_core::Slug;

use crate::create::Create;

pub enum EntitySheetEvent {
    Review(Option<String>),
    ReviewMark(crate::editor::ReviewMark),
    Feedback(super::FeedbackAction, String),
    Finding(crate::editor::findings::FindingRequest),
    FeedbackChanged,
    /// A field or the prose changed; the workspace saves after a pause.
    Changed,
    /// The Codex entry switched from View mode into Edit mode.
    EditStarted,
    /// The writer clicked Save (or pressed Ctrl+E/Ctrl+S) while in Edit mode.
    /// The workspace validates/reviews any manuscript impacts before saving
    /// and switching back to View mode.
    SaveRequested,
    /// The Codex entry switched from Edit mode back to View mode.
    EditFinished,
    /// The prose editor's selection moved.
    SelectionChanged,
    DiagnosticsChanged,
    /// The writer asked to open another entity (a reference field, a link),
    /// here or in the other pane.
    OpenEntity {
        id: Slug,
        to_side: bool,
    },
    OpenManuscript(crate::binder::BinderRef),
    /// The writer typed the name of something new in a field's picker, or
    /// asked to add a name in the prose to the Codex.
    Create(Create),
    /// The writer asked to make a name in the prose another name of an entry.
    AddAlias(Slug, String),
    /// The writer asked to accept a word as spelled right in this project.
    AddToDictionary(String),
    /// The writer asked to add a word to a Language entry's lexicon.
    AddToLanguageLexicon(String),
    /// The writer asked to ignore a specific grammar or style issue in this project.
    IgnoreDiagnostic { rule: String, text: String },
    IgnoreHere { issue: longhand_core::language::Diagnostic, quote: String, revision: String },
    /// The writer checked the stale entity against its changed scenes.
    MarkUpToDate(Slug),
    /// Choose the date in this field in a panel.
    ChooseDate(usize),
    /// Change this entry's Codex type (or subtype).
    ChangeType(Slug),
    /// Resolve and preview this sheet as of a story point (`None` resets to base).
    PreviewAt(Option<longhand_core::entity::StoryPoint>),
    /// Open a Fact sheet from a `Facts` or `Knowledge` field.
    OpenFact(Slug),
    /// Edit an existing Fact in the visual fact builder modal.
    EditFact(Slug),
    /// Remove a Fact from this entry (deleting it if solely about this entry).
    RemoveSubjectFact {
        entity: Slug,
        fact: Slug,
    },
    /// Add or update what this entry knows about a Fact (or pick/create one).
    SetKnowledge {
        entity: Slug,
        fact: Option<Slug>,
    },
    /// Lazily promote a canonical Codex field value (or timed change) into a
    /// tracked fact in the Knowledge Matrix.
    TrackFieldFact {
        entity: Slug,
        key: String,
        change_from: Option<longhand_core::story::SpanAnchor>,
    },
    /// Open the visual structured-fact builder modal dialog.
    OpenFactBuilder {
        entity: Option<Slug>,
        category: Option<String>,
        as_knowledge: bool,
    },
    /// End or transition a time-bounded fact at a story point.
    EndOrChangeFact {
        entity: Slug,
        fact: Slug,
    },
    /// Delete a structured fact record.
    DeleteFact(Slug),
    /// Add a raw distance or travel route directly from a Location sheet.
    QuickAddRoute {
        from: Slug,
        to: Slug,
        kind: longhand_core::world::RouteKind,
        name: String,
        length: longhand_core::world::Quantity,
    },
    /// Delete a route from a Location sheet.
    DeleteRoute(Slug),
    /// Open Project settings › Units & Travel.
    OpenWorldSettings,
    /// Open the Character Appearance menu for this field.
    EditAppearance {
        field_index: usize,
    },
    /// Open the Species Appearance Table editor for this field.
    EditAppearanceTable {
        field_index: usize,
    },
    /// Open the Lexicon editor for this field.
    EditLexicon {
        field_index: usize,
    },
}

impl EntitySheetEvent {
    /// The writer asked for something, so they are in this sheet.
    pub fn is_request(&self) -> bool {
        match self {
            Self::FeedbackChanged | Self::Changed | Self::EditStarted | Self::SaveRequested | Self::EditFinished | Self::DiagnosticsChanged | Self::SelectionChanged => false,
            Self::ReviewMark(_) | Self::Review(_) | Self::Feedback(..) | Self::Finding(_) | Self::OpenEntity { .. }
            | Self::Create(_)
            | Self::OpenManuscript(_)
            | Self::AddAlias(..)
            | Self::AddToDictionary(_)
            | Self::AddToLanguageLexicon(_)
            | Self::IgnoreHere { .. }
            | Self::IgnoreDiagnostic { .. }
            | Self::MarkUpToDate(_)
            | Self::ChooseDate(_)
            | Self::ChangeType(_)
            | Self::PreviewAt(_)
            | Self::OpenFact(_)
            | Self::EditFact(_)
            | Self::RemoveSubjectFact { .. }
            | Self::SetKnowledge { .. }
            | Self::TrackFieldFact { .. }
            | Self::OpenFactBuilder { .. }
            | Self::EndOrChangeFact { .. }
            | Self::DeleteFact(_)
            | Self::QuickAddRoute { .. }
            | Self::DeleteRoute(_)
            | Self::OpenWorldSettings
            | Self::EditAppearance { .. }
            | Self::EditAppearanceTable { .. }
            | Self::EditLexicon { .. } => true,
        }
    }
}
