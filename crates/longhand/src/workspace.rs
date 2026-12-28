//! The project workspace: binder, editor and status bar.
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::input::InputState;
use gpui_kit::component::tree::TreeState;
use gpui_kit::*;
use longhand_core::vcs::{HeldBack, Vcs};
use longhand_core::{Project, Slug};

use crate::codex::{self as codex_data, Cards};
use crate::{binder, inspector::Inspector};
use crate::bottom_panel::BottomPanel;
use crate::history_view::{self, HistoryView};
use crate::editor::SceneEditor;
use crate::ui_state::{BinderTab, UiStateStore};
use crate::zoom::Zoom;
use commit::CommitState;
use doc::{Doc, OpenDoc};
use save::SaveError;

/// How long typing must pause before the scene is written to disk.
pub(crate) const AUTOSAVE_DELAY: Duration = Duration::from_millis(800);
/// How long the writer must be idle after editing before Longhand commits.
const IDLE_COMMIT_DELAY: Duration = Duration::from_secs(5 * 60);

mod actions;
pub use actions::*;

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

/// Lazily built timeline, reading order, and continuity snapshot for the
/// current project state. Cleared whenever story records, structure, Codex,
/// or scene metadata change.
pub(super) struct StoryCache {
    pub(super) timeline: longhand_core::story::timeline::Timeline,
    pub(super) reading: Vec<Slug>,
    pub(super) continuity: std::cell::OnceCell<longhand_core::story::continuity::Continuity>,
}
pub struct Workspace {
    pub(crate) project: Project,
    web_generation: Rc<std::cell::Cell<u64>>,
    palette: Entity<crate::color_picker::Palette>,
    binder: Entity<TreeState>,
    binder_rows: std::cell::OnceCell<Rc<binder_panel::RowData>>,
    binder_filter: Entity<InputState>,
    /// Retain the command source when a menu temporarily takes focus.
    binder_active: bool,
    /// Set only during synchronous dispatch of a row menu action.
    context_row: Option<SharedString>,
    /// A binder undo restored a row outside the filtered results.
    binder_reveal: Option<binder::BinderRef>,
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
    binder_tab: BinderTab,
    show_binder: bool,
    show_inspector: bool,
    inspector: Entity<Inspector>,
    /// The inspector shows stale data; refreshed on the next render.
    inspector_dirty: bool,
    /// Under the editor: Review and Diagnostics (`review`).
    bottom_panel: Entity<BottomPanel>,
    history_view: Entity<HistoryView>,
    show_bottom_panel: bool,
    /// The sizes of the three panels around the editor.
    panels: panels::Panels,
    /// Review's items are stale; rebuilt on the next render.
    pending_location: Option<(Slug, Slug)>,
    review_dirty: bool,
    checks: review::Checks,
    /// Entity names for links, and short descriptions of entities.
    linker: Rc<longhand_core::mentions::Linker>,
    edit_baselines: BTreeMap<Slug, rename::EditBaseline>,
    cards: Cards,
    /// Cached timeline, reading order, and continuity for inspector & sheets.
    story_cache: std::cell::RefCell<Option<Rc<StoryCache>>>,
    /// Open scene word count last rendered into the status bar and binder.
    shown_scene_words: std::cell::Cell<Option<usize>>,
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
    update_preview: std::sync::Weak<()>,
    backups: snapshots::Backups,
    /// The last error from a binder action, shown in the status bar.
    notice: Option<SharedString>,
    agent_launching: bool,
    /// The last report that isn't an error (an export done), with more in
    /// its tooltip (the file's path).
    info: Option<(SharedString, Option<SharedString>)>,
    clear_info: Option<Task<()>>,
    clear_commit: Option<Task<()>>,
    /// The Export dialog's choices and the folder exported to; kept in UI state.
    export_state: crate::ui_state::ExportState,
    /// The Export and archive dialogs, while open.
    export_dialog: Option<WeakEntity<crate::export::ExportDialog>>,
    archive_dialog: Option<WeakEntity<crate::export::ArchiveDialog>>,
    #[cfg(test)]
    date_panel: Option<WeakEntity<crate::date_panel::DatePanel>>,
    file_import: Option<Arc<std::sync::atomic::AtomicBool>>,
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
    /// What Reading mode remembers (font, size, margins, theme, place);
    /// kept in UI state.
    reading_mode: Option<reading_mode::ReadingSession>,
    view_states: BTreeMap<String, toml::Table>,
    /// The Story document: the dropdown between its views, and the views kept.
    story_doc: story_doc::StoryDoc,
    /// The Manuscript document's, likewise (`manuscript_doc`).
    manuscript_doc: views::Views<binder::ManuscriptView>,
    planning: crate::manuscript::model::Planning,
    /// Other documents as the writer left them (`kept`).
    kept: kept::Kept,
    /// The row of the binder being dragged (`binder_panel::dragging`).
    dragging: binder_panel::Dragging,
    /// Inline rename session active in the binder (`binder_panel::renaming`).
    renaming: Option<binder_panel::Renaming>,
    /// The stale records (`story_info`), and for the binder's marks, their
    /// binder ids (1) and their groups' (how many inside).
    stale: Vec<longhand_core::story::stale::StaleRecord>,
    stale_ids: Rc<HashMap<SharedString, usize>>,
    /// The running writing session (`writing`).
    writing: writing::Writing,
    /// Which marks to draw in both panes.
    marks: crate::editor::MarkSettings,
    toolbars: crate::ui_state::Toolbars,
    /// In focus mode: what was shown before it (`focus`).
    focus_mode: Option<focus::FocusMode>,
    /// A smooth scroll with `Ctrl`, short of a zoom level yet (`zoom`).
    zoom_scrolled: Rc<std::cell::Cell<f32>>,
    _dialog_subscription: Option<Subscription>,
    /// The open Project settings dialog (`novel_settings`).
    settings: Option<(Entity<crate::settings::SettingsView>, Subscription)>,
    novel_settings: Option<novel_settings::NovelSettings>,
    /// The open Progress modal dialog (`writing`).
    progress_dialog: Option<writing::ProgressDialog>,
    /// Find in Project's tab and the search waiting to run (`search`).
    search: search::SearchState,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    /// The workspace for `project`, its UI state kept in `store`, following
    /// changes to its folder (not in tests: [`crate::app::WatchFiles`]).
    pub fn new(project: Project, store: UiStateStore, start: Start, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::initialize(project, store, start, window, cx);
        if cx.has_global::<crate::app::WatchFiles>() {
            this.watch_folder(window, cx);
        }
        this.watch_head(cx);
        this
    }

    #[cfg(test)]
    pub fn with_ui_state(project: Project, store: UiStateStore, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::initialize(project, store, Start::Open, window, cx)
    }

    fn initialize(project: Project, ui_state: UiStateStore, start: Start, window: &mut Window, cx: &mut Context<Self>) -> Self {
        for problem in &project.problems {
            eprintln!("longhand: {}: {}", problem.path.display(), problem.message);
        }
        let restored = ui_state.load();
        let rows = binder::items_for_tab(&project, restored.binder_tab, "", &HashMap::new(), restored.show_empty_types);
        let binder = cx.new(|cx| TreeState::new(cx).items(rows));
        let binder_filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter"));
        let cards = codex_data::cards(&project);
        let (tab_in, collapsed) = (restored.inspector_tab_or_default(), &restored.inspector_collapsed);
        let inspector = cx.new(|cx| Inspector::new(cards.clone(), tab_in, collapsed, window, cx));
        let tab = restored.bottom_tab_or_default();
        let scope = restored
            .history_scope
            .as_deref()
            .and_then(history_view::HistoryScope::from_key)
            .unwrap_or(history_view::HistoryScope::Document);
        let root = project.root().to_path_buf();
        let palette = Self::project_palette(&project, cx);
        let bottom_panel = cx.new(|cx| BottomPanel::new(tab, palette.clone(), cx));
        let history_view = cx.new(|cx| HistoryView::new(&root, scope, cx));
        let subscriptions = vec![
            cx.observe_in(&binder, window, Self::on_binder_changed),
            cx.on_focus_in(&binder.focus_handle(cx), window, |this, _, _| this.binder_active = true),
            cx.subscribe_in(&binder_filter, window, Self::on_binder_filter_event),
            cx.subscribe_in(&inspector, window, Self::on_inspector_event),
            cx.subscribe_in(&bottom_panel, window, Self::on_bottom_panel_event),
            cx.subscribe_in(&history_view, window, Self::on_history_event),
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
        cx.set_global(restored.draft.clone());
        cx.set_global(restored.zoom.map(Zoom::from_percent).unwrap_or_default());
        let story_doc = story_doc::StoryDoc::new(restored.story_view.as_deref());
        cx.set_global(restored.marks);
        let mut this = Self {
            project,
            web_generation: Default::default(),
            binder,
            binder_rows: Default::default(),
            binder_filter,
            binder_active: false,
            context_row: None,
            binder_reveal: None,
            expanded_notes: Default::default(),
            quick_draft: None,
            binder_undo: Vec::new(),
            show_empty_types: restored.show_empty_types,
            pane: pane::Pane::new(window, cx),
            beside: None,
            lead_right: false,
            beside_dirty: false,
            aside: false,
            binder_tab: restored.binder_tab,
            show_binder: !restored.hide_binder,
            show_inspector: !restored.hide_inspector,
            inspector,
            inspector_dirty: true,
            bottom_panel,
            palette,
            history_view,
            show_bottom_panel: restored.show_bottom_panel,
            panels: panels::Panels::new(&restored, cx),
            pending_location: None,
            review_dirty: true,
            checks: Default::default(),
            linker,
            edit_baselines: BTreeMap::new(),
            cards,
            story_cache: std::cell::RefCell::new(None),
            shown_scene_words: std::cell::Cell::new(None),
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
            update_preview: Default::default(),
            backups: snapshots::Backups::load(ui_state.backup_path()),
            notice: None,
            agent_launching: false,
            info: None,
            clear_info: None,
            clear_commit: None,
            export_state: restored.export.clone(),
            export_dialog: None,
            archive_dialog: None,
            #[cfg(test)]
            date_panel: None,
            import: None,
            file_import: None,
            ui_state,
            recent_commands: restored.recent_commands.clone(),
            last_type: restored.last_type.as_deref().and_then(|id| Slug::new(id).ok()),
            recent_items: restored.recent.clone(),
            focus: cx.focus_handle(),
            folder_watcher: None,
            reading_mode: Default::default(),
            view_states: restored.views.clone(),
            story_doc,
            manuscript_doc: views::Views::new(restored.manuscript_view.as_deref()),
            planning: Default::default(),
            kept: kept::Kept::new(restored.cursors.clone(), restored.scrolls.clone()),
            dragging: Default::default(),
            renaming: None,
            stale: Vec::new(),
            stale_ids: Rc::default(),
            writing: writing::Writing::new(restored.progress.clone()),
            marks: restored.marks,
            toolbars: restored.toolbars,
            focus_mode: None,
            zoom_scrolled: Rc::default(),
            search: search::SearchState::new(&restored.search, window, cx),
            _dialog_subscription: None,
            settings: None,
            novel_settings: None,
            progress_dialog: None,
            _subscriptions: subscriptions,
        };
        this.connect_search(window, cx);

        // A session the last run didn't get to write down (a crash).
        if let Some(session) = restored.session.clone() {
            this.recover_session(session, cx);
        }
        this.read_session_totals();
        this.update_stale(cx);
        this.sync_findings(cx);
        this.start(start, &restored, window, cx);
        this.show_annotation_from_env(window, cx);
        // After the first item opened, so it shows at once; it gets the
        // checker when the build is done.
        this.language_changed(cx);
        crate::env_keys::press(window, cx);
        this.report_theme_problems(cx);
        this.check_snapshots(cx);
        this
    }

    /// The id of the open scene, if a scene is open.
    pub(crate) fn open_scene_id(&self) -> Option<&Slug> {
        self.pane.open.as_ref().and_then(OpenDoc::scene_id)
    }
    /// The prose editor of whatever is open (a scene, an entity sheet).
    fn prose_editor(&self, cx: &App) -> Option<Entity<SceneEditor>> {
        self.pane.open.as_ref().and_then(|open| open.prose(cx))
    }
    /// The prose editors in both panes.
    fn prose_editors(&self, cx: &App) -> Vec<Entity<SceneEditor>> {
        self.panes().filter_map(|pane| pane.open.as_ref()?.prose(cx)).collect()
    }

    /// Cached timeline, reading order, and lazily-built continuity for the
    /// project as currently saved.
    pub(super) fn story_cache(&self) -> Rc<StoryCache> {
        if let Some(cached) = self.story_cache.borrow().as_ref() {
            return cached.clone();
        }
        let cached = Rc::new(StoryCache {
            timeline: self.project.timeline(),
            reading: self.project.reading_order(),
            continuity: std::cell::OnceCell::new(),
        });
        *self.story_cache.borrow_mut() = Some(cached.clone());
        cached
    }

    /// Drop the cached timeline/continuity after any project mutation that
    /// may affect story order, facts, events, or scene times.
    pub(super) fn clear_story_cache(&self) {
        *self.story_cache.borrow_mut() = None;
    }

    /// Save everything, remember the UI state and commit. Called when the
    /// app quits or another project replaces this one.
    pub fn shutdown(&mut self, cx: &mut Context<Self>) {
        self.web_generation.set(self.web_generation.get() + 1);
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
mod continuity;
mod doc;
mod create;
mod date_panel;
mod datasets;
mod diagnostics;
mod draft;
mod export;
mod external;
mod fact_review;
mod finding_info;
mod findings;
mod focus;
mod groups;
mod cuts;
mod reading;
pub(crate) mod reading_mode;
mod reminders;
mod history;
mod import;
mod inspector;
mod kept;
mod leave;
mod lexicon;
mod manual;
mod marks;
mod manuscript_doc;
mod move_preview;
mod notes;
mod novel_settings;
mod open;
mod fact_groups;
mod panels;
mod palette;
mod pane;
mod panes;
mod pickers;
mod places;
mod prompt;
mod appearance;
mod records;
mod remote;
mod rename;
mod replace;
mod research;
mod returned;
mod review;
pub(crate) mod revision;
mod save;
pub(crate) mod suggesting;
mod collate;
mod search;
mod sections;
mod items;
mod series;
mod settings;
mod split_merge;
mod snapshots;
mod startup;
mod status_bar;
mod agents;
mod story;
mod story_doc;
mod story_info;
mod structure;
mod templates;
mod themes;
mod views;
mod writing;
mod zoom;
pub use findings::{AddToFinding, DeleteFinding, DismissFinding, NewFinding, ReopenFinding, ResolveFinding};
pub use history::{RestoreVersion, ShowHistory, UndoAgentTask};
pub use manual::{KeyboardReference, pick_manual_section};
pub use manuscript_doc::{OpenCorkboard, OpenOutline, OpenReading};
pub use notes::{MoveNote, MoveToCodex, MoveToNotes, SendSelectionToNotes, SetNoteTemplate};
pub use self::{cuts::MoveToCuts, reminders::NextTime};
pub use novel_settings::OpenNovelSettings;
pub use pane::{ClosePane, OpenToSide};
pub use places::{Back, Forward};
pub use research::LargeFiles;
pub use review::{AcceptSuggestion, RejectSuggestion, ShowDiagnostics, ToggleBottomPanel};
pub use search::FindInProject;
pub use snapshots::{SaveSnapshot, ShowSnapshots};
pub use split_merge::{MergeWithNextScene, MergeWithPreviousFile, SplitScene};
pub(crate) use startup::Start;
pub(crate) use status_bar::format_count;
pub use story_doc::OpenIssues;
#[cfg(test)]
mod tests;
