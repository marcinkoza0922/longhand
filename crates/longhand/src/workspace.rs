//! The project workspace: binder, editor and status bar.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::input::InputState;
use gpui_kit::component::tree::TreeState;
use gpui_kit::*;
use longhand_core::vcs::{HeldBack, Vcs};
use longhand_core::manifest::StartupOpen;
use longhand_core::{Project, Slug};

use crate::codex::{self as codex_data, Cards};
use crate::binder::{self, BinderRef};
use crate::bottom_panel::{self, BottomPanel};
use crate::editor::{SceneEditor, ViewMode};
use crate::inspector::Inspector;
use crate::ui_state::UiStateStore;
use crate::zoom::Zoom;
use doc::{Doc, OpenDoc};
use save::SaveError;

/// How long typing must pause before the scene is written to disk.
const AUTOSAVE_DELAY: Duration = Duration::from_millis(800);
/// How long the writer must be idle after editing before Longhand commits.
const IDLE_COMMIT_DELAY: Duration = Duration::from_secs(5 * 60);

actions!(
    workspace,
    [
        NewScene,
        /// Make a section of the manuscript's lowest level (a chapter), with a first scene in it.
        NewSection,
        /// Make a section of a level you choose, such as a part.
        NewSectionOfLevel,
        Save,
        Checkpoint,
        ToggleBinder,
        CycleEditorView,
        FocusBinder,
        FocusEditor,
        RenameItem,
        ChangeItemId,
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

pub const CONTEXT: &str = "Workspace";
const BINDER_CONTEXT: &str = "Binder";

#[derive(Debug)]
enum SaveState {
    Saved,
    Pending,
    /// The open scene changed on disk; autosave is paused until the writer
    /// chooses which version to keep.
    Conflict,
    Failed(SharedString),
}

#[derive(Debug, Clone)]
enum CommitState {
    Idle,
    Running,
    Done(SharedString),
    Failed(SharedString),
}

pub struct Workspace {
    project: Project,
    binder: Entity<TreeState>,
    binder_filter: Entity<InputState>,
    /// Which rows of Notes are expanded, to stay so (`notes`).
    expanded_notes: notes::ExpandedNotes,
    quick_draft: Option<notes::Draft>,
    binder_undo: Vec<binder_undo::Change>,
    /// The Codex's empty types are listed too; kept in UI state.
    show_empty_types: bool,
    /// The pane with the keyboard, or that had it last: what it has open is
    /// "the open document" everywhere here (`pane`).
    pane: pane::Pane,
    /// The other pane, with two side by side.
    beside: Option<Box<pane::Pane>>,
    /// The pane that leads is the one on the right.
    lead_right: bool,
    /// The project changed since the document beside was brought up to date.
    beside_dirty: bool,
    /// Something is being done to the pane that doesn't lead, in the lead's
    /// place ([`Self::in_other_pane`]).
    aside: bool,
    view_mode: ViewMode,
    show_binder: bool,
    show_inspector: bool,
    inspector: Entity<Inspector>,
    /// The inspector shows stale data; refreshed on the next render.
    inspector_dirty: bool,
    /// Under the editor: Review and Diagnostics (`review`).
    bottom_panel: Entity<BottomPanel>,
    show_bottom_panel: bool,
    /// The sizes of the three panels around the editor.
    panels: panels::Panels,
    /// Review's items are stale; rebuilt on the next render.
    review_dirty: bool,
    /// Entity names for links, and short descriptions of entities.
    linker: Rc<longhand_core::mentions::Linker>,
    cards: Cards,
    /// Spelling and grammar, built on a background thread; rebuilt when the
    /// Codex or the dictionary changes. `None` until the first build is done.
    checker: Option<Arc<longhand_core::language::Checker>>,
    /// The checker being built; replacing it drops an out-of-date build.
    building_checker: Option<Task<()>>,
    /// Scene metadata edited in the inspector, by scene, written with the
    /// next save and kept until that succeeds.
    pending_meta: BTreeMap<Slug, longhand_core::scene::SceneMeta>,
    /// Version control, if the project's repository could be opened.
    vcs: Option<Arc<Mutex<Vcs>>>,
    commit_state: CommitState,
    held_back: Vec<HeldBack>,
    idle_commit: Option<Task<()>>,
    /// Checks HEAD while History is shown (`history`).
    head_watch: Option<Task<()>>,
    /// The last push, and whether another is asked for (`remote`).
    push_state: remote::PushState,
    push_again: bool,
    /// The last error from a binder action, shown in the status bar.
    notice: Option<SharedString>,
    /// The last report that isn't an error (an export done), with more in
    /// its tooltip (the file's path).
    info: Option<(SharedString, Option<SharedString>)>,
    /// The Export dialog's choices and the folder exported to; kept in UI state.
    export_state: crate::ui_state::ExportState,
    /// The Export and archive dialogs, while open.
    export_dialog: Option<WeakEntity<crate::export::ExportDialog>>,
    archive_dialog: Option<WeakEntity<crate::export::ArchiveDialog>>,
    #[cfg(test)]
    date_panel: Option<WeakEntity<crate::date_panel::DatePanel>>,
    /// The manuscript being imported, while the split view is open.
    import: Option<import::ImportSession>,
    ui_state: UiStateStore,
    /// Command names, most recently run first.
    recent_commands: Vec<String>,
    /// The type of the last entry made, listed first when one is asked for.
    last_type: Option<Slug>,
    /// Binder ids of recently opened items, most recent first.
    recent_items: Vec<String>,
    focus: FocusHandle,
    /// Follows changes to the project folder made outside the app.
    folder_watcher: Option<external::FolderWatcher>,
    /// What each story view remembers (order, lanes…), by view key; kept
    /// in UI state.
    view_states: BTreeMap<String, toml::Table>,
    /// The Story document: the dropdown between its views, and the views kept.
    story_doc: story_doc::StoryDoc,
    /// The Manuscript document's, likewise (`manuscript_doc`).
    manuscript_doc: views::Views<binder::ManuscriptView>,
    /// Other documents as the writer left them (`kept`).
    kept: kept::Kept,
    /// The row of the binder being dragged (`binder_panel::dragging`).
    dragging: binder_panel::Dragging,
    /// The stale records (`story_info`), and for the binder's marks, their
    /// binder ids (1) and their groups' (how many inside).
    stale: Vec<longhand_core::story::stale::StaleRecord>,
    stale_ids: Rc<HashMap<SharedString, usize>>,
    /// The running writing session (`writing`).
    writing: writing::Writing,
    /// The active revision pass's id (`revision`); kept in UI state.
    revision_pass: Option<String>,
    /// Which marks to draw in both panes.
    marks: crate::editor::MarkSettings,
    /// In focus mode: what was shown before it (`focus`).
    focus_mode: Option<focus::FocusMode>,
    /// A smooth scroll with `Ctrl`, short of a zoom level yet (`zoom`).
    zoom_scrolled: Rc<std::cell::Cell<f32>>,
    _dialog_subscription: Option<Subscription>,
    /// The open Novel settings dialog (`novel_settings`).
    novel_settings: Option<novel_settings::NovelSettings>,
    /// Find in Project's tab and the search waiting to run (`search`).
    search: search::SearchState,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    /// The workspace for `project`, its UI state kept in `store`, following
    /// changes to its folder (not in tests: [`crate::app::WatchFiles`]).
    pub fn new(project: Project, store: UiStateStore, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::with_ui_state(project, store, window, cx);
        if cx.has_global::<crate::app::WatchFiles>() {
            this.watch_folder(window, cx);
        }
        this.watch_head(cx);
        this
    }

    pub fn with_ui_state(project: Project, ui_state: UiStateStore, window: &mut Window, cx: &mut Context<Self>) -> Self {
        for problem in &project.problems {
            eprintln!("longhand: {}: {}", problem.path.display(), problem.message);
        }
        let restored = ui_state.load();
        let rows = binder::items(&project, "", &HashMap::new(), restored.show_empty_types);
        let binder = cx.new(|cx| TreeState::new(cx).items(rows));
        let binder_filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter"));
        let cards = codex_data::cards(&project);
        let inspector = cx.new(|cx| Inspector::new(cards.clone(), restored.show_more_fields, window, cx));
        let tab = restored.bottom_tab.as_deref().and_then(bottom_panel::Tab::from_key).unwrap_or(bottom_panel::Tab::Review);
        let scope = restored
            .history_scope
            .as_deref()
            .and_then(bottom_panel::HistoryScope::from_key)
            .unwrap_or(bottom_panel::HistoryScope::Document);
        let root = project.root().to_path_buf();
        let bottom_panel = cx.new(|cx| {
            let mut panel = BottomPanel::new(tab, scope, cx);
            panel.set_history_root(&root);
            panel
        });
        let subscriptions = vec![
            cx.observe_in(&binder, window, Self::on_binder_changed),
            cx.subscribe_in(&binder_filter, window, Self::on_binder_filter_event),
            cx.subscribe_in(&inspector, window, Self::on_inspector_event),
            cx.subscribe_in(&bottom_panel, window, Self::on_bottom_panel_event),
            cx.on_app_quit(|this, cx| {
                this.shutdown(cx);
                async {}
            }),
        ];
        let (vcs, commit_state) = match Vcs::open_or_init(project.root()) {
            Ok(vcs) => (Some(Arc::new(Mutex::new(vcs))), CommitState::Idle),
            Err(e) => (None, CommitState::Failed(e.to_string().into())),
        };
        let linker = Rc::new(project.linker().clone());
        cx.set_global(restored.zoom.map(Zoom::from_percent).unwrap_or_default());
        let default_view = cx.try_global::<crate::config::Config>().map_or(ViewMode::Rendered, |c| c.editor.view);
        let story_doc = story_doc::StoryDoc::new(restored.story_view.as_deref());
        cx.set_global(restored.marks);
        let mut this = Self {
            project,
            binder,
            binder_filter,
            expanded_notes: Default::default(),
            quick_draft: None,
            binder_undo: Vec::new(),
            show_empty_types: restored.show_empty_types,
            pane: pane::Pane::new(window, cx),
            beside: None,
            lead_right: false,
            beside_dirty: false,
            aside: false,
            view_mode: restored.view.as_deref().and_then(ViewMode::from_key).unwrap_or(default_view),
            show_binder: !restored.hide_binder,
            show_inspector: !restored.hide_inspector,
            inspector,
            inspector_dirty: true,
            bottom_panel,
            show_bottom_panel: restored.show_bottom_panel,
            panels: panels::Panels::new(&restored, cx),
            review_dirty: true,
            linker,
            cards,
            checker: None,
            building_checker: None,
            pending_meta: BTreeMap::new(),
            vcs,
            commit_state,
            held_back: Vec::new(),
            idle_commit: None,
            head_watch: None,
            push_state: remote::PushState::default(),
            push_again: false,
            notice: None,
            info: None,
            export_state: restored.export.clone(),
            export_dialog: None,
            archive_dialog: None,
            #[cfg(test)]
            date_panel: None,
            import: None,
            ui_state,
            recent_commands: restored.recent_commands.clone(),
            last_type: restored.last_type.as_deref().and_then(|id| Slug::new(id).ok()),
            recent_items: restored.recent.clone(),
            focus: cx.focus_handle(),
            folder_watcher: None,
            view_states: restored.views.clone(),
            story_doc,
            manuscript_doc: views::Views::new(restored.manuscript_view.as_deref()),
            kept: kept::Kept::new(restored.cursors.clone()),
            dragging: Default::default(),
            stale: Vec::new(),
            stale_ids: Rc::default(),
            writing: writing::Writing::new(),
            revision_pass: restored.revision_pass.clone(),
            marks: restored.marks,
            focus_mode: None,
            zoom_scrolled: Rc::default(),
            search: search::SearchState::new(&restored.search, window, cx),
            _dialog_subscription: None,
            novel_settings: None,
            _subscriptions: subscriptions,
        };
        this.connect_search(window, cx);

        // The last item open, or the last scene (as UI state from before
        // milestone 3 recorded it), or the first scene.
        let last = restored
            .item
            .as_deref()
            .and_then(BinderRef::parse)
            .or_else(|| restored.scene.as_deref().and_then(|s| Slug::new(s).ok()).map(BinderRef::Scene))
            .filter(|item| this.exists(item));
        let first = this.project.structure.scenes().next().cloned().map(BinderRef::Scene);
        // A session the last run didn't get to write down (a crash).
        if let Some(session) = restored.session.clone() {
            this.recover_session(session, cx);
        }
        this.read_session_totals();
        if this.revision_pass.as_deref().is_some_and(|p| this.project.revision_pass(p).is_none()) {
            this.revision_pass = None;
        }
        this.update_stale(cx);
        this.sync_findings(cx);
        match this.startup(cx) {
            StartupOpen::LastPosition => match (last, first) {
                (Some(item), _) => {
                    this.open_item(item, true, window, cx);
                    if let Some(editor) = this.pane.open.as_ref().and_then(|open| open.prose(cx)) {
                        editor.update(cx, |editor, cx| editor.set_cursor(restored.cursor, window, cx));
                    }
                }
                (None, Some(item)) => this.open_item(item, true, window, cx),
                (None, None) => this.focus.focus(window, cx),
            },
            StartupOpen::Progress => this.open_item(BinderRef::View(binder::StoryView::Progress), true, window, cx),
            StartupOpen::Timeline => this.open_item(BinderRef::View(binder::StoryView::Timeline), true, window, cx),
            StartupOpen::Findings => this.open_item(BinderRef::View(binder::StoryView::Findings), true, window, cx),
            StartupOpen::Corkboard => this.open_manuscript(binder::ManuscriptView::Corkboard, true, window, cx),
            StartupOpen::Outline => this.open_manuscript(binder::ManuscriptView::Outline, true, window, cx),
            StartupOpen::None => this.focus.focus(window, cx),
        }
        this.restore_panes(&restored, window, cx);
        this.show_annotation_from_env(window, cx);
        // After the first item opened, so it shows at once; it gets the
        // checker when the build is done.
        this.language_changed(cx);
        crate::env_keys::press(window, cx);
        this.report_theme_problems(cx);
        this
    }

    /// The id of the open scene, if a scene is open.
    pub(crate) fn open_scene_id(&self) -> Option<&Slug> {
        self.pane.open.as_ref().and_then(OpenDoc::scene_id)
    }

    /// The open scene's editor, if a scene is open.
    #[cfg(test)]
    pub(crate) fn scene_editor(&self) -> Option<&Entity<SceneEditor>> {
        match &self.pane.open.as_ref()?.doc {
            Doc::Scene(editor) => Some(editor),
            _ => None,
        }
    }

    /// The prose editor of whatever is open (a scene, an entity sheet).
    fn prose_editor(&self, cx: &App) -> Option<Entity<SceneEditor>> {
        self.pane.open.as_ref().and_then(|open| open.prose(cx))
    }

    /// The prose editors in both panes.
    fn prose_editors(&self, cx: &App) -> Vec<Entity<SceneEditor>> {
        self.panes().filter_map(|pane| pane.open.as_ref()?.prose(cx)).collect()
    }

    /// Save everything, remember the UI state and commit. Called when the
    /// app quits or another project replaces this one.
    pub fn shutdown(&mut self, cx: &mut Context<Self>) {
        self.save_now(cx);
        self.end_session(cx);
        self.persist_ui_state(cx);
        crate::recent_projects::note(&self.project, cx);
        self.commit_blocking(None, cx);
    }
}

mod annotations;
mod ask;
mod codex;
mod binder_panel;
mod binder_undo;
mod commit;
mod doc;
mod create;
mod date_panel;
mod diagnostics;
mod export;
mod external;
mod finding_info;
mod findings;
mod focus;
mod groups;
mod history;
mod import;
mod inspector;
mod kept;
mod leave;
mod manual;
mod marks;
mod manuscript_doc;
mod notes;
mod novel_settings;
mod open;
mod panels;
mod palette;
mod pane;
mod panes;
mod pickers;
mod places;
mod prompt;
mod records;
mod remote;
mod replace;
mod research;
mod review;
mod revision;
mod save;
mod search;
mod sections;
mod settings;
mod split_merge;
mod status_bar;
mod story;
mod story_doc;
mod story_info;
mod structure;
mod themes;
mod views;
mod writing;
mod zoom;
pub use findings::{AddToFinding, DeleteFinding, DismissFinding, NewFinding, ReopenFinding, ResolveFinding};
pub use history::{RestoreVersion, ShowHistory, UndoAgentTask};
pub use manual::{KeyboardReference, pick_manual_section};
pub use manuscript_doc::{OpenCorkboard, OpenOutline, OpenReading};
pub use notes::{MoveNote, MoveToCodex, MoveToNotes, SetNoteTemplate};
pub use notes::SendSelectionToNotes;
pub use novel_settings::OpenNovelSettings;
pub use pane::{ClosePane, OpenToSide};
pub use places::{Back, Forward};
pub use research::LargeFiles;
pub use review::{AcceptProposal, RejectProposal, ShowDiagnostics, ShowReview, ToggleBottomPanel};
pub use search::FindInProject;
pub use split_merge::{MergeWithNextScene, SplitScene};
pub(crate) use status_bar::format_count;
pub use story_doc::{OpenFindings, OpenStoryView};
#[cfg(test)]
mod tests;
