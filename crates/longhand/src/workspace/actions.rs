//! Workspace commands shared by documents, panels and menus.

use gpui_kit::actions;

actions!(
    workspace,
    [
        NewScene,
        NewDocument,
        EditSceneSynopsis,
        EditSceneStatus,
        ShowDraftMarks,
        OpenTable,
        OpenProjectCards,
        NewManuscriptFolder,
        NewManuscript,
        NewTopLevelFolder,
        ChangeRole,
        /// Exclude or include the selected folder or document (and its subtree) in the draft.
        ToggleExcluded,
        /// Set or clear an optional collation hint on the selected folder or document.
        SetHint,
        EditItemSettings,
        SetOpening,
        ToggleContents,
        ToggleVisibleBreak,
        /// Open the Collate workspace to assemble and preview the draft before exporting.
        OpenCollate,
        MakeFolder,
        /// Make a section of the manuscript's lowest level (a chapter), with a first scene in it.
        NewSection,
        /// Make a section of a level you choose, such as a part.
        NewSectionOfLevel,
        Save,
        Checkpoint,
        ToggleBinder,
        /// Hide the panels and dim the text away from the cursor; again to leave.
        ToggleFocusMode,
        ToggleFormattingToolbar,
        ToggleNavigationControls,
        ScrollToTop,
        ScrollPageUp,
        ScrollPageDown,
        ScrollToBottom,
        ToggleEditorialToolbar,
        FocusBinder,
        FocusEditor,
        RenameItem,
        ChangeItemId,
        ChangeTemplate,
        EditStructure,
        ManageSchemas,
        MoveItemUp,
        MoveItemDown,
        DeleteItem,
        /// Move the selected scene or section to another section.
        MoveTo,
        /// Type to filter the binder.
        FilterBinder,
        ClearBinderFilter,
        /// Open the item selected in the binder.
        OpenItem,
        /// Open the next scene in manuscript order.
        NextScene,
        /// Open the previous scene in manuscript order.
        PreviousScene,
        /// Create a Codex entry: a character, a place, …
        NewEntity,
        NewEntityType,
        /// Edit the fields of the selected entity's type.
        EditEntityType,
        /// List the Codex's types with no entries in the binder, or leave them out.
        ToggleEmptyTypes,
        /// Move the selected entity to another of its type's groups, such as Main or Minor characters.
        MoveToGroup,
        /// Mark a generated entity as reviewed, so agents only propose changes to it.
        MarkConfirmed,
        ToggleInspector,
        FocusInspector,
        /// Open the timeline: events and scenes in story or reading order.
        OpenTimeline,
        /// Open the knowledge matrix: who knows what, when.
        OpenKnowledge,
        /// Open the thread graph.
        OpenThreads,
        NewEvent,
        NewFact,
        /// Select a fact or create one from a Codex field or event in the Knowledge Matrix.
        TrackCodexFact,
        NewThread,
        NewCalendar,
        /// Restamp a stale record's sources: it has been checked against the scenes that changed.
        MarkUpToDate,
        /// Open the manual at the section about the focused panel.
        Help,
        /// Open the user manual.
        OpenManual,
        /// Open Progress: the manuscript against its goals, words a day, the streak, sessions.
        OpenProgress,
        /// Set the running (or next) writing session's goal, in words.
        SetSessionGoal,
    ]
);
