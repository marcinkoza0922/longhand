//! The project workspace: binder, editor and status bar.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::tree::{TreeState, tree};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use gpui_base::actions::{SelectFirst, SelectLast};
use longhand_core::vcs::{CommitOutcome, HeldBack, Vcs};
use longhand_core::story::{Event, Fact, RecordKind, Thread};
use longhand_core::{Error, Project, Slug};

use crate::bible::{self as bible_data, Cards};
use crate::binder::{self, BinderRef, StoryView};
use crate::bottom_panel::{self, BottomPanel};
use crate::editor::{Links, SceneEditor, SceneEditorEvent, ViewMode};
use crate::inspector::Inspector;
use crate::manual::view::ManualView;
use crate::progress::ProgressView;
use crate::sheet::EntitySheet;
use crate::story::calendar_editor::CalendarEditor;
use crate::story::knowledge_view::KnowledgeView;
use crate::story::record_sheet::RecordSheet;
use crate::story::thread_graph::ThreadGraph;
use crate::story::timeline_view::TimelineView;
use crate::type_editor::TypeEditor;
use crate::ui_state::{UiState, UiStateStore};

/// How long typing must pause before the scene is written to disk.
const AUTOSAVE_DELAY: Duration = Duration::from_millis(800);
/// How long the writer must be idle after editing before Longhand commits.
const IDLE_COMMIT_DELAY: Duration = Duration::from_secs(5 * 60);

actions!(
    workspace,
    [
        NewScene,
        NewChapter,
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
        MoveSceneToChapter,
        /// Type to filter the binder.
        FilterBinder,
        ClearBinderFilter,
        /// Open the item selected in the binder.
        OpenItem,
        /// Create a story-bible entry: a character, a place, …
        NewEntity,
        NewEntityType,
        /// Edit the fields of the selected entity's type.
        EditEntityType,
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

/// What the editor area shows.
enum Doc {
    Scene(Entity<SceneEditor>),
    Entity(Entity<EntitySheet>),
    Type(Entity<TypeEditor>),
    Timeline(Entity<TimelineView>),
    Knowledge(Entity<KnowledgeView>),
    Threads(Entity<ThreadGraph>),
    /// An event, fact or thread.
    Record(Entity<RecordSheet>),
    Calendar(Entity<CalendarEditor>),
    /// The user manual, read-only.
    Manual(Entity<ManualView>),
    /// Goals, words a day and sessions (`progress`).
    Progress(Entity<ProgressView>),
    /// A manuscript being imported: the split view (`import`).
    Import(Entity<crate::import::view::ImportView>),
}

struct OpenDoc {
    /// A scene, an entity or an entity type.
    target: BinderRef,
    doc: Doc,
    _subscription: Subscription,
}

impl OpenDoc {
    fn scene_id(&self) -> Option<&Slug> {
        match (&self.target, &self.doc) {
            (BinderRef::Scene(id), Doc::Scene(_)) => Some(id),
            _ => None,
        }
    }

    /// The prose editor: a scene's, or an entity sheet's body.
    fn prose(&self, cx: &App) -> Option<Entity<SceneEditor>> {
        match &self.doc {
            Doc::Scene(editor) => Some(editor.clone()),
            Doc::Entity(sheet) => Some(sheet.read(cx).body().clone()),
            _ => None,
        }
    }
}

pub struct Workspace {
    project: Project,
    binder: Entity<TreeState>,
    binder_filter: Entity<InputState>,
    open: Option<OpenDoc>,
    view_mode: ViewMode,
    show_binder: bool,
    show_inspector: bool,
    inspector: Entity<Inspector>,
    /// The inspector shows stale data; refreshed on the next render.
    inspector_dirty: bool,
    /// Under the editor: Review and Diagnostics (`review`).
    bottom_panel: Entity<BottomPanel>,
    show_bottom_panel: bool,
    /// Review's items are stale; rebuilt on the next render.
    review_dirty: bool,
    /// Entity names for links, and short descriptions of entities.
    linker: Rc<longhand_core::mentions::Linker>,
    cards: Cards,
    /// Spelling and grammar, built on a background thread; rebuilt when the
    /// bible or the dictionary changes. `None` until the first build is done.
    checker: Option<Arc<longhand_core::language::Checker>>,
    /// The checker being built; replacing it drops an out-of-date build.
    building_checker: Option<Task<()>>,
    save_state: SaveState,
    pending_save: Option<Task<()>>,
    /// Scene metadata edited in the inspector, written with the next save.
    pending_meta: Option<longhand_core::scene::SceneMeta>,
    /// Version control, if the project's repository could be opened.
    vcs: Option<Arc<Mutex<Vcs>>>,
    commit_state: CommitState,
    held_back: Vec<HeldBack>,
    idle_commit: Option<Task<()>>,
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
    /// The manuscript being imported, while the split view is open.
    import: Option<import::ImportSession>,
    ui_state: UiStateStore,
    /// Command names, most recently run first.
    recent_commands: Vec<String>,
    /// Binder ids of recently opened items, most recent first.
    recent_items: Vec<String>,
    focus: FocusHandle,
    /// Follows changes to the project folder made outside the app.
    folder_watcher: Option<external::FolderWatcher>,
    /// What each story view remembers (order, lanes…), by view key; kept
    /// in UI state.
    view_states: std::collections::BTreeMap<String, toml::Table>,
    /// What is selected in the open story view; the inspector shows it.
    story_selection: Option<BinderRef>,
    /// The stale records (`story_info`), and for the binder's marks, their
    /// binder ids (1) and their groups' (how many inside).
    stale: Vec<longhand_core::story::stale::StaleRecord>,
    stale_ids: Rc<HashMap<SharedString, usize>>,
    /// The running writing session (`writing`).
    writing: writing::Writing,
    /// The active revision pass's id (`revision`); kept in UI state.
    revision_pass: Option<String>,
    /// Revision marks are drawn in the editor; kept in UI state.
    show_revision_marks: bool,
    /// In focus mode: what was shown before it (`focus`).
    focus_mode: Option<focus::FocusMode>,
    _dialog_subscription: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    /// The workspace for `project`, its UI state kept in `store`, following
    /// changes to its folder.
    pub fn new(project: Project, store: UiStateStore, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::with_ui_state(project, store, window, cx);
        this.watch_folder(window, cx);
        this
    }

    pub fn with_ui_state(project: Project, ui_state: UiStateStore, window: &mut Window, cx: &mut Context<Self>) -> Self {
        for problem in &project.problems {
            eprintln!("longhand: {}: {}", problem.path.display(), problem.message);
        }
        let binder = cx.new(|cx| TreeState::new(cx).items(binder::items(&project, "")));
        let binder_filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter"));
        let cards = bible_data::cards(&project);
        let inspector = cx.new(|cx| Inspector::new(cards.clone(), window, cx));
        let restored = ui_state.load();
        let tab = restored.bottom_tab.as_deref().and_then(bottom_panel::Tab::from_key).unwrap_or(bottom_panel::Tab::Review);
        let bottom_panel = cx.new(|cx| BottomPanel::new(tab, cx));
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
        let mut this = Self {
            project,
            binder,
            binder_filter,
            open: None,
            view_mode: restored.view.as_deref().and_then(ViewMode::from_key).unwrap_or(ViewMode::Source),
            show_binder: !restored.hide_binder,
            show_inspector: !restored.hide_inspector,
            inspector,
            inspector_dirty: true,
            bottom_panel,
            show_bottom_panel: restored.show_bottom_panel,
            review_dirty: true,
            linker,
            cards,
            checker: None,
            building_checker: None,
            save_state: SaveState::Saved,
            pending_save: None,
            pending_meta: None,
            vcs,
            commit_state,
            held_back: Vec::new(),
            idle_commit: None,
            notice: None,
            info: None,
            export_state: restored.export.clone(),
            export_dialog: None,
            archive_dialog: None,
            import: None,
            ui_state,
            recent_commands: restored.recent_commands.clone(),
            recent_items: restored.recent.clone(),
            focus: cx.focus_handle(),
            folder_watcher: None,
            view_states: restored.views.clone(),
            story_selection: None,
            stale: Vec::new(),
            stale_ids: Rc::default(),
            writing: writing::Writing::new(),
            revision_pass: restored.revision_pass.clone(),
            show_revision_marks: !restored.hide_revision_marks,
            focus_mode: None,
            _dialog_subscription: None,
            _subscriptions: subscriptions,
        };

        // The last item open, or the last scene (as UI state from before
        // milestone 3 recorded it), or the first scene.
        let last = restored
            .item
            .as_deref()
            .and_then(BinderRef::parse)
            .or_else(|| restored.scene.and_then(|s| Slug::new(s).ok()).map(BinderRef::Scene))
            .filter(|item| this.exists(item));
        let first = this.project.structure.scenes().next().cloned().map(BinderRef::Scene);
        // A session the last run didn't get to write down (a crash).
        if let Some(session) = restored.session.clone() {
            this.recover_session(session, cx);
        }
        if this.revision_pass.as_deref().is_some_and(|p| this.project.revision_pass(p).is_none()) {
            this.revision_pass = None;
        }
        this.update_stale(cx);
        match (last, first) {
            (Some(item), _) => {
                this.open_item(item, true, window, cx);
                if let Some(editor) = this.open.as_ref().and_then(|open| open.prose(cx)) {
                    editor.update(cx, |editor, cx| editor.set_cursor(restored.cursor, window, cx));
                }
            }
            (None, Some(item)) => this.open_item(item, true, window, cx),
            (None, None) => this.focus.focus(window, cx),
        }
        this.show_annotation_from_env(window, cx);
        // After the first item opened, so it shows at once; it gets the
        // checker when the build is done.
        this.language_changed(cx);
        this.press_keys_from_env(window, cx);
        this.report_theme_problems(cx);
        this
    }

    /// Whether an item still exists in the project.
    fn exists(&self, item: &BinderRef) -> bool {
        match item {
            BinderRef::Scene(id) => self.project.scene(id).is_some(),
            BinderRef::Entity(id) => self.project.entity(id).is_some(),
            BinderRef::EntityType(id) => self.project.entity_type(id).is_some(),
            BinderRef::Chapter(id) => self.project.structure.chapter(id).is_some(),
            BinderRef::Group(_) => false,
            BinderRef::View(_) => true,
            BinderRef::Calendar(id) => self.project.calendars().get(id).is_some(),
            BinderRef::Event(id) => self.project.record::<Event>(id).is_some(),
            BinderRef::Fact(id) => self.project.record::<Fact>(id).is_some(),
            BinderRef::Thread(id) => self.project.record::<Thread>(id).is_some(),
            BinderRef::Manual => true,
            // The split view's manuscript isn't kept.
            BinderRef::Import => false,
        }
    }

    /// The id of the open scene, if a scene is open.
    pub(crate) fn open_scene_id(&self) -> Option<&Slug> {
        self.open.as_ref().and_then(OpenDoc::scene_id)
    }

    /// The open scene's editor, if a scene is open.
    #[cfg(test)]
    pub(crate) fn scene_editor(&self) -> Option<&Entity<SceneEditor>> {
        match &self.open.as_ref()?.doc {
            Doc::Scene(editor) => Some(editor),
            _ => None,
        }
    }

    /// The prose editor of whatever is open (a scene, an entity sheet).
    fn prose_editor(&self, cx: &App) -> Option<Entity<SceneEditor>> {
        self.open.as_ref().and_then(|open| open.prose(cx))
    }

    /// Save everything, remember the UI state and commit. Called when the
    /// app quits or another project replaces this one.
    pub fn shutdown(&mut self, cx: &mut Context<Self>) {
        self.save_now(cx);
        self.end_session(cx);
        self.persist_ui_state(cx);
        self.commit_blocking(None, cx);
    }

    // ---- Scenes ---------------------------------------------------------

    /// Open a scene, an entity sheet or an entity type in the editor area.
    /// Anything else is shown in the binder.
    fn open_item(&mut self, item: BinderRef, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        match item {
            BinderRef::Scene(id) => self.open_scene(id, focus, window, cx),
            BinderRef::Entity(id) => self.open_entity(id, focus, window, cx),
            BinderRef::EntityType(id) => self.open_entity_type(id, focus, window, cx),
            BinderRef::View(view) => self.open_view(view, focus, window, cx),
            BinderRef::Event(id) => self.open_record(RecordKind::Event, id, focus, window, cx),
            BinderRef::Fact(id) => self.open_record(RecordKind::Fact, id, focus, window, cx),
            BinderRef::Thread(id) => self.open_record(RecordKind::Thread, id, focus, window, cx),
            BinderRef::Calendar(id) => self.open_calendar(id, focus, window, cx),
            BinderRef::Manual => self.open_manual(None, focus, window, cx),
            BinderRef::Import => {}
            other => {
                self.show_binder = true;
                self.select_in_binder(&other, cx);
                if focus {
                    self.binder.update(cx, |tree, cx| tree.focus(window, cx));
                }
                cx.notify();
            }
        }
    }

    fn is_open(&self, item: &BinderRef) -> bool {
        self.open.as_ref().is_some_and(|open| &open.target == item)
    }

    fn open_scene(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let target = BinderRef::Scene(id.clone());
        if self.is_open(&target) {
            return;
        }
        self.save_now(cx);
        let Some(scene) = self.project.scene(&id) else { return };
        let view_mode = self.view_mode;
        let links = self.links(None);
        let annotations = self.project.annotations(&id);
        let checker = self.checker.clone();
        let editor = cx.new(|cx| {
            let mut editor = SceneEditor::new(scene.prose(), view_mode, window, cx);
            editor.set_links(Some(links), cx);
            editor.set_annotations(annotations, cx);
            editor.set_checker(checker, cx);
            editor
        });
        let subscription = cx.subscribe_in(&editor, window, |this, _, event, window, cx| match event {
            SceneEditorEvent::Changed => {
                this.scene_prose_changed(cx);
                this.schedule_save(window, cx);
            }
            SceneEditorEvent::AnnotationsChanged => this.editor_annotations_changed(window, cx),
            SceneEditorEvent::SelectionChanged => cx.notify(),
            SceneEditorEvent::OpenEntity(id) => this.open_entity(id.clone(), true, window, cx),
            SceneEditorEvent::AddToDictionary(word) => this.add_to_dictionary(word, cx),
        });
        self.configure_revision(&editor, cx);
        if focus {
            editor.update(cx, |editor, cx| editor.focus(window, cx));
        }
        self.set_open(OpenDoc { target, doc: Doc::Scene(editor), _subscription: subscription }, cx);
    }

    /// Make `item` the open document; the previous one must be saved.
    fn set_open(&mut self, item: OpenDoc, cx: &mut Context<Self>) {
        let target = item.target.clone();
        self.pending_save = None;
        self.save_state = SaveState::Saved;
        // What the view being closed remembers (the manual's place, a story
        // view's modes), for when it opens again.
        self.view_states = self.current_view_states(cx);
        self.open = Some(item);
        self.sync_focus_mode(cx);
        self.story_selection = None;
        self.inspector_dirty = true;
        self.push_sheet_staleness(cx);
        self.select_in_binder(&target, cx);
        if target == BinderRef::Import {
            self.persist_ui_state(cx);
        } else {
            // Opening something else closes the split view: its import is dropped.
            self.import = None;
            self.remember_item(&target, cx);
        }
        cx.notify();
    }

    fn close_open(&mut self, cx: &mut Context<Self>) {
        self.pending_save = None;
        self.open = None;
        self.import = None;
        self.story_selection = None;
        self.save_state = SaveState::Saved;
        self.inspector_dirty = true;
        cx.notify();
    }

    /// Link settings for a prose editor; `exclude` is the entity whose
    /// sheet it shows.
    fn links(&self, exclude: Option<Slug>) -> Links {
        Links { linker: self.linker.clone(), cards: self.cards.clone(), exclude }
    }

    /// After entities were added, removed or renamed: refresh links, cards,
    /// the binder and the inspector.
    fn bible_changed(&mut self, cx: &mut Context<Self>) {
        self.linker = Rc::new(self.project.linker().clone());
        self.language_changed(cx);
        self.cards = bible_data::cards(&self.project);
        if let Some(open) = &self.open {
            match &open.doc {
                Doc::Scene(editor) => {
                    let links = self.links(None);
                    editor.update(cx, |editor, cx| editor.set_links(Some(links), cx));
                }
                Doc::Entity(sheet) => {
                    let links = self.links(Some(sheet.read(cx).id().clone()));
                    let cards = self.cards.clone();
                    sheet.update(cx, |sheet, cx| {
                        sheet.set_cards(cards, cx);
                        sheet.body().update(cx, |body, cx| body.set_links(Some(links), cx));
                    });
                }
                Doc::Type(editor) => {
                    let types = self.type_names();
                    let count = self.project.entities_of(editor.read(cx).id()).len();
                    editor.update(cx, |editor, cx| {
                        editor.set_types(types, cx);
                        editor.set_entities(count, cx);
                    });
                }
                // Entity names show in the story views and sheets.
                _ => self.story_changed(cx),
            }
        }
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.update_stale(cx);
        self.refresh_binder(cx);
    }

    /// After the dictionary or the bible's names changed (and when the
    /// project opens): build a new checker on a background thread, then give
    /// it to the open editor (a scene's, or an entity sheet's body). The old
    /// checker stays in use until then.
    fn language_changed(&mut self, cx: &mut Context<Self>) {
        let build = self.project.language_checker_builder();
        let task = cx.background_spawn(async move { Arc::new(build()) });
        self.building_checker = Some(cx.spawn(async move |this, cx| {
            let checker = task.await;
            let _ = this.update(cx, |this, cx| {
                this.building_checker = None;
                this.checker = Some(checker.clone());
                if let Some(editor) = this.prose_editor(cx) {
                    editor.update(cx, |editor, cx| editor.set_checker(Some(checker), cx));
                }
            });
        }));
    }

    fn add_to_dictionary(&mut self, word: &str, cx: &mut Context<Self>) {
        match self.project.add_to_dictionary(word) {
            Ok(()) => self.language_changed(cx),
            Err(e) => self.report_error(e, cx),
        }
    }

    fn schedule_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.save_state, SaveState::Conflict) {
            cx.notify();
            return;
        }
        self.save_state = SaveState::Pending;
        self.pending_save = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(AUTOSAVE_DELAY).await;
            this.update(cx, |this, cx| this.save_now(cx)).ok();
        }));
        self.schedule_commit(cx);
        cx.notify();
    }

    /// Write the open document to disk if it changed.
    pub fn save_now(&mut self, cx: &mut Context<Self>) {
        self.pending_save = None;
        if self.open.is_none() || matches!(self.save_state, SaveState::Conflict) {
            return;
        }
        let mut bible_changed = false;
        if let Some(result) = self.save_story_doc(cx) {
            let changed = matches!(result, Ok(true));
            self.finish_save(result.map(|_| ()), false, cx);
            if changed {
                self.story_changed(cx);
            }
            return;
        }
        if let Some(result) = self.save_progress_doc(cx) {
            return self.finish_save(result, false, cx);
        }
        let Some(open) = &self.open else { return };
        let result = match &open.doc {
            Doc::Scene(editor) => {
                let id = open.scene_id().expect("a scene").clone();
                let text = editor.read(cx).text(cx);
                let words_before = self.project.scene_word_count(&id);
                // The annotations' ranges refer to the editor's text, so they
                // are written after the prose.
                let annotations = editor.read(cx).annotations().clone();
                let result = self
                    .project
                    .save_scene_prose(&id, &text)
                    .and_then(|()| self.project.set_annotations(&id, annotations.clone()));
                if result.is_ok() {
                    let words_after = self.project.scene_word_count(&id);
                    // The running session counts the words (`writing`).
                    if let Some(session) = &mut self.writing.running {
                        session.record(id.as_str(), words_before, words_after);
                    }
                    self.inspector_dirty = true;
                    // Someone else's annotations merged in on the way to disk.
                    let saved = self.project.annotations(&id);
                    if saved.to_jsonl(&text) != annotations.to_jsonl(&text) {
                        editor.update(cx, |editor, cx| editor.merge_annotations(&annotations, &saved, &text, cx));
                        self.review_changed(cx);
                    }
                    self.review_dirty = true;
                    // The prose changed: records derived from it may be stale now.
                    self.update_stale(cx);
                }
                result.map_err(SaveError::from)
            }
            Doc::Entity(sheet) => {
                let sheet = sheet.read(cx);
                let (mut meta, prose) = (sheet.meta(cx), sheet.prose(cx));
                // The writer's edits don't touch `source_hashes` (Mark up to
                // date and agents do): keep the project's.
                if let Some(entity) = self.project.entity(&meta.id) {
                    meta.source_hashes = entity.meta().source_hashes.clone();
                }
                let before = self.project.entity(&meta.id).map(|e| (e.meta().clone(), e.prose().to_owned()));
                let changed = before.as_ref().is_none_or(|(m, p)| m != &meta || p != &prose);
                let result = self.project.save_entity(meta.clone(), &prose);
                if result.is_ok() && changed {
                    bible_changed = true;
                    let provenance = self.project.entity(&meta.id).map(|e| e.meta().provenance);
                    if let (Some(provenance), Doc::Entity(sheet)) = (provenance, &open.doc) {
                        sheet.update(cx, |sheet, cx| sheet.set_provenance(provenance, cx));
                    }
                }
                result.map_err(SaveError::from)
            }
            Doc::Type(editor) => {
                let editor = editor.read(cx);
                let id = editor.id().clone();
                match editor.entity_type(cx) {
                    Ok(ty) => {
                        let unchanged = self.project.entity_type(&id).is_some_and(|old| same_type(old, &ty));
                        if unchanged {
                            Ok(())
                        } else {
                            bible_changed = true;
                            self.project.save_entity_type(&id, ty).map_err(SaveError::from)
                        }
                    }
                    Err(message) => Err(SaveError::Invalid(message)),
                }
            }
            _ => Ok(()),
        };
        self.finish_save(result, bible_changed, cx);
    }

    /// Record how a save went, then what follows from it.
    fn finish_save(&mut self, result: Result<(), SaveError>, bible_changed: bool, cx: &mut Context<Self>) {
        self.save_state = match result {
            Ok(()) => SaveState::Saved,
            Err(SaveError::Core(Error::ChangedOnDisk(_))) => SaveState::Conflict,
            Err(SaveError::Core(e)) => SaveState::Failed(e.to_string().into()),
            Err(SaveError::Invalid(message)) => SaveState::Failed(format!("not saved: {message}").into()),
        };
        if matches!(self.save_state, SaveState::Saved) {
            self.save_pending_meta(cx);
        }
        if bible_changed {
            self.bible_changed(cx);
        }
        self.persist_ui_state(cx);
        cx.notify();
    }

    /// Resolve a conflict by reading the open document from disk, dropping
    /// the edits made in Longhand since the last save.
    fn reload_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.open else { return };
        let target = open.target.clone();
        let result = match &target {
            BinderRef::Scene(id) => self.project.reload_scene(id),
            BinderRef::Entity(id) => self.project.reload_entity(id),
            BinderRef::Event(id) => self.project.reload_record::<Event>(id),
            BinderRef::Fact(id) => self.project.reload_record::<Fact>(id),
            BinderRef::Thread(id) => self.project.reload_record::<Thread>(id),
            _ => Ok(()),
        };
        if let Err(e) = result {
            self.save_state = SaveState::Failed(e.to_string().into());
            return cx.notify();
        }
        self.reopen(true, window, cx);
        if matches!(target, BinderRef::Entity(_)) {
            self.bible_changed(cx);
        } else {
            self.refresh_binder(cx);
        }
    }

    /// Resolve a conflict by writing Longhand's version over the file.
    /// Writes even though the project, having followed the change on disk
    /// (`external.rs`), no longer sees one.
    fn keep_open(&mut self, cx: &mut Context<Self>) {
        let result = match self.keep_story_doc(cx) {
            Some(result) => result,
            None => self.keep_document(cx),
        };
        self.save_state = match result {
            Ok(()) => SaveState::Saved,
            Err(e) => SaveState::Failed(e.to_string().into()),
        };
        cx.notify();
    }

    /// "Keep mine" for a scene, an entity sheet or a type.
    fn keep_document(&mut self, cx: &mut Context<Self>) -> longhand_core::Result<()> {
        let Some(open) = &self.open else { return Ok(()) };
        match &open.doc {
            Doc::Scene(editor) => {
                let id = open.scene_id().expect("a scene").clone();
                let text = editor.read(cx).text(cx);
                let annotations = editor.read(cx).annotations().clone();
                self.project
                    .overwrite_scene_prose(&id, &text)
                    .and_then(|()| self.project.set_annotations(&id, annotations))
            }
            Doc::Entity(sheet) => {
                let sheet = sheet.read(cx);
                let (meta, prose) = (sheet.meta(cx), sheet.prose(cx));
                self.project.overwrite_entity(meta, &prose)
            }
            Doc::Type(editor) => {
                let editor = editor.read(cx);
                let id = editor.id().clone();
                match editor.entity_type(cx) {
                    Ok(ty) => self.project.save_entity_type(&id, ty),
                    Err(message) => Err(Error::Invalid(message)),
                }
            }
            _ => Ok(()),
        }
    }

    fn persist_ui_state(&self, cx: &App) {
        // With the split view open, what was open before it: the import
        // isn't reopened.
        let item = match (&self.open, &self.import) {
            (Some(open), Some(import)) if open.target == BinderRef::Import => {
                import.previous.as_ref().map(|p| p.id().to_string())
            }
            (open, _) => open.as_ref().map(|open| open.target.id().to_string()),
        };
        let cursor = self.prose_editor(cx).map_or(0, |editor| editor.read(cx).cursor(cx));
        // Not focus mode's hidden panels: it isn't remembered.
        let (show_binder, show_inspector, show_bottom_panel) = self.chosen_panels();
        self.ui_state.save(&UiState {
            scene: self.open_scene_id().map(|id| id.to_string()),
            item,
            cursor,
            view: Some(self.view_mode.key().to_owned()),
            hide_binder: !show_binder,
            hide_inspector: !show_inspector,
            show_bottom_panel,
            bottom_tab: Some(self.bottom_panel.read(cx).tab().key().to_owned()),
            recent_commands: self.recent_commands.clone(),
            recent: self.recent_items.clone(),
            views: self.current_view_states(cx),
            revision_pass: self.revision_pass.clone(),
            hide_revision_marks: !self.show_revision_marks,
            session: self.writing.running.clone(),
            export: self.export_state.clone(),
        });
    }

    /// The story views' remembered modes, the open view's as it is now.
    fn current_view_states(&self, cx: &App) -> std::collections::BTreeMap<String, toml::Table> {
        let mut states = self.view_states.clone();
        let open = match self.open.as_ref().map(|open| &open.doc) {
            Some(Doc::Timeline(v)) => Some((StoryView::Timeline, v.read(cx).view_state())),
            Some(Doc::Knowledge(v)) => Some((StoryView::Knowledge, v.read(cx).view_state())),
            Some(Doc::Threads(v)) => Some((StoryView::Threads, v.read(cx).view_state())),
            _ => None,
        };
        if let Some((view, state)) = open {
            states.insert(view.key().to_owned(), state);
        }
        if let Some(Doc::Manual(v)) = self.open.as_ref().map(|open| &open.doc) {
            states.insert(manual::VIEW_KEY.to_owned(), manual::view_state(&v.read(cx).location()));
        }
        states
    }

    // ---- Version control ------------------------------------------------

    /// Commit after [`IDLE_COMMIT_DELAY`] without further edits.
    fn schedule_commit(&mut self, cx: &mut Context<Self>) {
        if self.vcs.is_none() {
            return;
        }
        self.idle_commit = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(IDLE_COMMIT_DELAY).await;
            this.update(cx, |this, cx| this.commit(None, cx)).ok();
        }));
    }

    /// Save, then commit everything in the background.
    fn commit(&mut self, message: Option<String>, cx: &mut Context<Self>) {
        self.save_now(cx);
        self.idle_commit = None;
        let Some(vcs) = self.vcs.clone() else { return };
        let author_name = self.project.manifest.author.clone();
        let limits = self.project.manifest.versioning.clone();
        self.commit_state = CommitState::Running;
        cx.notify();
        let task = cx.background_spawn(async move {
            let mut vcs = vcs.lock().unwrap_or_else(|e| e.into_inner());
            let author = vcs.author(&author_name);
            vcs.commit_all(message.as_deref(), &author, &limits)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| this.commit_finished(result, cx)).ok();
        })
        .detach();
    }

    /// Save and commit now, on this thread: before deleting, and on exit.
    fn commit_blocking(&mut self, message: Option<String>, cx: &mut Context<Self>) {
        self.save_now(cx);
        self.idle_commit = None;
        let Some(vcs) = self.vcs.clone() else { return };
        let result = {
            let mut vcs = vcs.lock().unwrap_or_else(|e| e.into_inner());
            let author = vcs.author(&self.project.manifest.author);
            vcs.commit_all(message.as_deref(), &author, &self.project.manifest.versioning)
        };
        self.commit_finished(result, cx);
    }

    fn commit_finished(&mut self, result: longhand_core::Result<CommitOutcome>, cx: &mut Context<Self>) {
        match result {
            Ok(outcome) => {
                if let Some(summary) = outcome.summary {
                    self.commit_state = CommitState::Done(summary.into());
                } else if matches!(self.commit_state, CommitState::Running) {
                    self.commit_state = CommitState::Idle;
                }
                for held in &outcome.held_back {
                    eprintln!("longhand: not versioned (too large): {} ({} bytes)", held.path, held.size);
                }
                self.held_back = outcome.held_back;
            }
            Err(e) => self.commit_state = CommitState::Failed(e.to_string().into()),
        }
        cx.notify();
    }

    fn on_checkpoint(&mut self, _: &Checkpoint, window: &mut Window, cx: &mut Context<Self>) {
        if self.vcs.is_none() {
            return self.report("This project isn't under version control.".into(), cx);
        }
        self.prompt(
            "Checkpoint",
            "Describe this checkpoint (optional)",
            String::new(),
            "Checkpoint",
            |this, message, _, cx| {
                this.commit(Some(message), cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    // ---- Binder ---------------------------------------------------------

    fn on_binder_changed(&mut self, tree: Entity<TreeState>, window: &mut Window, cx: &mut Context<Self>) {
        let selected = tree.read(cx).selected_item().and_then(|item| BinderRef::parse(&item.id));
        // Scenes and entities open as the selection moves; entity types
        // open with Enter, since they are folders to move through.
        match selected {
            Some(BinderRef::Scene(id)) => self.open_scene(id, false, window, cx),
            Some(BinderRef::Entity(id)) => self.open_entity(id, false, window, cx),
            _ => {}
        }
    }

    fn refresh_binder(&mut self, cx: &mut Context<Self>) {
        let selected = self.target(cx);
        let filter = self.binder_filter.read(cx).value();
        let items = binder::items(&self.project, &filter);
        self.binder.update(cx, |tree, cx| tree.set_items(items, cx));
        if let Some(item) = selected {
            self.select_in_binder(&item, cx);
        }
        cx.notify();
    }

    fn on_binder_filter_event(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                self.refresh_binder(cx);
                self.select_first_binder_match(cx);
            }
            // Enter takes the writer to the results.
            InputEvent::PressEnter { .. } => self.binder.update(cx, |tree, cx| tree.focus(window, cx)),
            _ => {}
        }
    }

    /// Select the first scene or entity in the binder, if the filter left any.
    fn select_first_binder_match(&mut self, cx: &mut Context<Self>) {
        self.binder.update(cx, |tree, cx| {
            let first = (0..).map_while(|ix| tree.entry(ix).map(|e| (ix, e.is_folder()))).find(|(_, folder)| !folder);
            if let Some((ix, _)) = first {
                tree.set_selected_index(Some(ix), cx);
                tree.scroll_to_item(ix, ScrollStrategy::Nearest);
            }
        });
    }

    fn on_filter_binder(&mut self, _: &FilterBinder, window: &mut Window, cx: &mut Context<Self>) {
        self.show_binder = true;
        self.binder_filter.update(cx, |input, cx| {
            let len = input.text().len();
            input.set_selected_range(0..len, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn on_clear_binder_filter(&mut self, _: &ClearBinderFilter, window: &mut Window, cx: &mut Context<Self>) {
        self.binder_filter.update(cx, |input, cx| input.set_value("", window, cx));
        self.refresh_binder(cx);
        self.binder.update(cx, |tree, cx| tree.focus(window, cx));
    }

    fn on_open_item(&mut self, _: &OpenItem, window: &mut Window, cx: &mut Context<Self>) {
        // Groups and chapters have nothing to open; everything else opens in the editor area.
        if let Some(item) = self.target(cx).filter(|item| !matches!(item, BinderRef::Group(_) | BinderRef::Chapter(_))) {
            self.open_item(item, true, window, cx);
            self.on_focus_editor(&FocusEditor, window, cx);
        }
    }

    fn on_binder_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.binder.update(cx, |tree, cx| {
            tree.set_selected_index(Some(0), cx);
            tree.scroll_to_item(0, ScrollStrategy::Top);
        });
    }

    fn on_binder_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.binder.update(cx, |tree, cx| {
            let last = (0..).take_while(|ix| tree.entry(*ix).is_some()).last();
            if let Some(ix) = last {
                tree.set_selected_index(Some(ix), cx);
                tree.scroll_to_item(ix, ScrollStrategy::Bottom);
            }
        });
    }

    fn select_in_binder(&self, item: &BinderRef, cx: &mut Context<Self>) {
        let id = item.id();
        self.binder.update(cx, |tree, cx| {
            // Expands collapsed groups on the way, for items picked by name.
            tree.reveal_item(&id, ScrollStrategy::Nearest, cx);
            let ix = tree.index_of(&id);
            if ix != tree.selected_index() {
                tree.set_selected_index(ix, cx);
            }
            if let Some(ix) = ix {
                tree.scroll_to_item(ix, ScrollStrategy::Nearest);
            }
        });
    }

    /// What structure actions apply to: the binder's selection, which
    /// follows the open scene.
    fn target(&self, cx: &App) -> Option<BinderRef> {
        let selected = self.binder.read(cx).selected_item().and_then(|item| BinderRef::parse(&item.id));
        selected.or_else(|| self.open.as_ref().map(|open| open.target.clone()))
    }

    // ---- Structure actions ----------------------------------------------

    fn on_new_scene(&mut self, _: &NewScene, window: &mut Window, cx: &mut Context<Self>) {
        let structure = &self.project.structure;
        // After the selected scene, at the end of the selected chapter, or at
        // the end of the manuscript.
        let place = match self.target(cx) {
            Some(BinderRef::Scene(id)) => structure.position(&id).map(|(c, s)| (structure.chapters[c].id.clone(), s + 1)),
            Some(BinderRef::Chapter(id)) => structure.chapter(&id).map(|c| (id.clone(), c.scenes.len())),
            _ => None,
        };
        let place = place.or_else(|| structure.chapters.last().map(|c| (c.id.clone(), c.scenes.len())));
        let (chapter, index) = match place {
            Some(place) => place,
            None => match self.project.create_chapter("Chapter 1") {
                Ok(id) => (id, 0),
                Err(e) => return self.report_error(e, cx),
            },
        };
        match self.project.create_scene_at(&chapter, index, "Untitled scene") {
            Ok(id) => {
                self.structure_changed(cx);
                self.open_scene(id, true, window, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    fn on_new_chapter(&mut self, _: &NewChapter, window: &mut Window, cx: &mut Context<Self>) {
        let structure = &self.project.structure;
        let after = match self.target(cx) {
            Some(BinderRef::Scene(id)) => structure.position(&id).map(|(c, _)| c),
            Some(BinderRef::Chapter(id)) => structure.chapter_index(&id),
            _ => None,
        };
        let index = after.map_or(structure.chapters.len(), |c| c + 1);
        let title = format!("Chapter {}", structure.chapters.len() + 1);
        let created = self
            .project
            .create_chapter_at(index, &title)
            .and_then(|chapter| self.project.create_scene(&chapter, "Untitled scene"));
        match created {
            Ok(scene) => {
                self.structure_changed(cx);
                self.open_scene(scene, true, window, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    fn on_rename(&mut self, _: &RenameItem, window: &mut Window, cx: &mut Context<Self>) {
        match self.target(cx) {
            Some(BinderRef::Scene(id)) => {
                let Some(title) = self.project.scene(&id).map(|s| s.meta().title.clone()) else { return };
                self.prompt("Rename scene", "Title", title, "Rename", move |this, title, _, cx| {
                    this.save_now(cx);
                    this.project.rename_scene(&id, &title).map_err(|e| e.to_string())?;
                    this.structure_changed(cx);
                    Ok(())
                }, window, cx);
            }
            Some(BinderRef::Chapter(id)) => {
                let Some(title) = self.project.structure.chapter(&id).map(|c| c.title.clone()) else { return };
                self.prompt("Rename chapter", "Title", title, "Rename", move |this, title, _, cx| {
                    this.project.rename_chapter(&id, &title).map_err(|e| e.to_string())?;
                    this.structure_changed(cx);
                    Ok(())
                }, window, cx);
            }
            Some(BinderRef::Entity(id)) => self.rename_entity(id, window, cx),
            Some(BinderRef::EntityType(id)) => {
                // The type editor has the name field.
                self.open_entity_type(id, true, window, cx);
            }
            Some(BinderRef::Event(id)) => self.rename_record(RecordKind::Event, id, window, cx),
            Some(BinderRef::Fact(id)) => self.rename_record(RecordKind::Fact, id, window, cx),
            Some(BinderRef::Thread(id)) => self.rename_record(RecordKind::Thread, id, window, cx),
            Some(BinderRef::Calendar(id)) => self.rename_calendar(id, window, cx),
            _ => {}
        }
    }

    fn on_change_id(&mut self, _: &ChangeItemId, window: &mut Window, cx: &mut Context<Self>) {
        let parse = |s: &str| Slug::new(s.trim()).map_err(|e| e.to_string());
        match self.target(cx) {
            Some(BinderRef::Scene(id)) => {
                let detail = "Scene ID (lowercase letters, digits and hyphens; also the file name)";
                self.prompt("Change scene ID", detail, id.to_string(), "Change ID", move |this, new, _, cx| {
                    let new = parse(&new)?;
                    this.change_scene_id(&id, &new, cx).map_err(|e| e.to_string())
                }, window, cx);
            }
            Some(BinderRef::Chapter(id)) => {
                let detail = "Chapter ID (lowercase letters, digits and hyphens)";
                self.prompt("Change chapter ID", detail, id.to_string(), "Change ID", move |this, new, _, cx| {
                    let new = parse(&new)?;
                    this.project.change_chapter_id(&id, &new).map_err(|e| e.to_string())?;
                    this.structure_changed(cx);
                    this.select_in_binder(&BinderRef::Chapter(new), cx);
                    Ok(())
                }, window, cx);
            }
            Some(BinderRef::Entity(id)) => self.change_entity_id(id, window, cx),
            Some(BinderRef::EntityType(id)) => self.change_entity_type_id(id, window, cx),
            Some(BinderRef::Event(id)) => self.change_record_id(RecordKind::Event, id, window, cx),
            Some(BinderRef::Fact(id)) => self.change_record_id(RecordKind::Fact, id, window, cx),
            Some(BinderRef::Thread(id)) => self.change_record_id(RecordKind::Thread, id, window, cx),
            Some(BinderRef::Calendar(id)) => self.change_calendar_id(id, window, cx),
            _ => {}
        }
    }

    fn change_scene_id(&mut self, id: &Slug, new: &Slug, cx: &mut Context<Self>) -> longhand_core::Result<()> {
        self.save_now(cx);
        self.project.change_scene_id(id, new)?;
        if let Some(open) = &mut self.open
            && open.target == BinderRef::Scene(id.clone())
        {
            open.target = BinderRef::Scene(new.clone());
        }
        self.inspector_dirty = true;
        self.persist_ui_state(cx);
        self.structure_changed(cx);
        self.select_in_binder(&BinderRef::Scene(new.clone()), cx);
        Ok(())
    }

    fn on_move_up(&mut self, _: &MoveItemUp, _: &mut Window, cx: &mut Context<Self>) {
        self.step(true, cx);
    }

    fn on_move_down(&mut self, _: &MoveItemDown, _: &mut Window, cx: &mut Context<Self>) {
        self.step(false, cx);
    }

    fn step(&mut self, up: bool, cx: &mut Context<Self>) {
        let moved = match self.target(cx) {
            Some(BinderRef::Scene(id)) => self.project.step_scene(&id, up),
            Some(BinderRef::Chapter(id)) => self.project.step_chapter(&id, up),
            _ => return,
        };
        match moved {
            Ok(true) => self.structure_changed(cx),
            Ok(false) => {}
            Err(e) => self.report_error(e, cx),
        }
    }

    fn on_delete(&mut self, _: &DeleteItem, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        match self.target(cx) {
            Some(BinderRef::Scene(id)) => {
                let title = self.project.scene(&id).map(|s| s.meta().title.clone()).unwrap_or_else(|| id.to_string());
                window.open_alert_dialog(cx, move |alert, _, _| {
                    let (this, id) = (this.clone(), id.clone());
                    alert
                        .confirm()
                        .title(format!("Delete the scene “{title}”?"))
                        .description(
                            "Its file is removed from the project folder. A snapshot is committed first, \
                             so the scene stays in the project's history and can be restored.",
                        )
                        .ok_text("Delete")
                        .on_ok(move |_, _, cx| {
                            this.update(cx, |this, cx| this.delete_scene(&id, cx)).ok();
                            true
                        })
                });
            }
            Some(BinderRef::Chapter(id)) => {
                let Some(chapter) = self.project.structure.chapter(&id) else { return };
                let (title, scenes) = (chapter.title.clone(), chapter.scenes.len());
                window.open_alert_dialog(cx, move |alert, _, _| {
                    let (this, id) = (this.clone(), id.clone());
                    let description = match scenes {
                        0 => "The chapter is empty.".to_owned(),
                        1 => "Its scene is kept, under “Unplaced scenes”.".to_owned(),
                        n => format!("Its {n} scenes are kept, under “Unplaced scenes”."),
                    };
                    alert
                        .confirm()
                        .title(format!("Delete the chapter “{title}”?"))
                        .description(description)
                        .ok_text("Delete")
                        .on_ok(move |_, _, cx| {
                            this.update(cx, |this, cx| match this.project.delete_chapter(&id) {
                                Ok(_) => this.structure_changed(cx),
                                Err(e) => this.report_error(e, cx),
                            })
                            .ok();
                            true
                        })
                });
            }
            Some(BinderRef::Entity(id)) => self.delete_entity(id, window, cx),
            Some(BinderRef::EntityType(id)) => self.delete_entity_type(id, window, cx),
            Some(BinderRef::Event(id)) => self.delete_record(RecordKind::Event, id, window, cx),
            Some(BinderRef::Fact(id)) => self.delete_record(RecordKind::Fact, id, window, cx),
            Some(BinderRef::Thread(id)) => self.delete_record(RecordKind::Thread, id, window, cx),
            Some(BinderRef::Calendar(id)) => self.delete_calendar(id, window, cx),
            _ => {}
        }
    }

    fn delete_scene(&mut self, id: &Slug, cx: &mut Context<Self>) {
        // Commit first, so the scene can be restored from history.
        self.commit_blocking(None, cx);
        if self.open_scene_id() == Some(id) {
            self.close_open(cx);
        }
        match self.project.delete_scene(id) {
            Ok(()) => self.structure_changed(cx),
            Err(e) => self.report_error(e, cx),
        }
    }

    /// After any change to the manuscript's structure or titles.
    fn structure_changed(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.update_stale(cx);
        self.refresh_binder(cx);
        self.refresh_progress(cx);
        self.schedule_commit(cx);
    }

    // ---- Other actions --------------------------------------------------

    fn on_save(&mut self, _: &Save, _: &mut Window, cx: &mut Context<Self>) {
        self.save_now(cx);
    }

    fn on_toggle_binder(&mut self, _: &ToggleBinder, _: &mut Window, cx: &mut Context<Self>) {
        self.show_binder = !self.show_binder;
        self.persist_ui_state(cx);
        cx.notify();
    }

    fn on_cycle_view(&mut self, _: &CycleEditorView, _: &mut Window, cx: &mut Context<Self>) {
        self.view_mode = self.view_mode.next();
        if let Some(editor) = self.prose_editor(cx) {
            let mode = self.view_mode;
            editor.update(cx, |editor, cx| editor.set_view(mode, cx));
        }
        self.persist_ui_state(cx);
        cx.notify();
    }

    fn on_focus_binder(&mut self, _: &FocusBinder, window: &mut Window, cx: &mut Context<Self>) {
        self.show_binder = true;
        self.binder.update(cx, |tree, cx| tree.focus(window, cx));
        cx.notify();
    }

    fn on_focus_editor(&mut self, _: &FocusEditor, window: &mut Window, cx: &mut Context<Self>) {
        match self.open.as_ref().map(|open| &open.doc) {
            Some(Doc::Scene(editor)) => editor.update(cx, |editor, cx| editor.focus(window, cx)),
            Some(Doc::Entity(sheet)) => sheet.update(cx, |sheet, cx| sheet.focus(window, cx)),
            Some(Doc::Type(editor)) => editor.update(cx, |editor, cx| editor.focus(window, cx)),
            Some(Doc::Timeline(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Knowledge(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Threads(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Record(sheet)) => sheet.update(cx, |sheet, cx| sheet.focus(window, cx)),
            Some(Doc::Calendar(editor)) => editor.update(cx, |editor, cx| editor.focus(window, cx)),
            Some(Doc::Manual(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Progress(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Import(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            None => {}
        }
    }

    /// Focus whatever is open in the editor area.
    fn focus_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_focus_editor(&FocusEditor, window, cx);
    }

    fn on_toggle_inspector(&mut self, _: &ToggleInspector, _: &mut Window, cx: &mut Context<Self>) {
        self.show_inspector = !self.show_inspector;
        self.inspector_dirty = true;
        self.persist_ui_state(cx);
        cx.notify();
    }

    fn on_focus_inspector(&mut self, _: &FocusInspector, window: &mut Window, cx: &mut Context<Self>) {
        self.show_inspector = true;
        self.refresh_inspector(window, cx);
        self.inspector.update(cx, |inspector, cx| inspector.focus(window, cx));
        cx.notify();
    }

    fn report_error(&mut self, error: Error, cx: &mut Context<Self>) {
        self.report(error.to_string().into(), cx);
    }

    pub(crate) fn report(&mut self, message: SharedString, cx: &mut Context<Self>) {
        self.notice = Some(message);
        self.info = None;
        cx.notify();
    }

    /// Report something done (not an error) in the status bar, with
    /// `detail` in its tooltip.
    pub(crate) fn report_info(&mut self, message: SharedString, detail: Option<SharedString>, cx: &mut Context<Self>) {
        self.info = Some((message, detail));
        self.notice = None;
        cx.notify();
    }

    /// Ask for one line of text in a dialog. `submit` returns an error
    /// message to show in the status bar, or `Ok` to close.
    #[allow(clippy::too_many_arguments)]
    fn prompt(
        &mut self,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        initial: String,
        ok: &'static str,
        submit: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) -> Result<(), String> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        self.ask(prompt::PromptBox::Line(input), title.into(), detail.into(), ok, Rc::new(submit), window, cx);
    }

    /// Ask for text that may run to several lines (a comment, a reply): Enter
    /// starts a new line, Ctrl+Enter (or the OK button) submits, Escape
    /// cancels. Otherwise like [`Self::prompt`].
    #[allow(clippy::too_many_arguments)]
    fn prompt_text(
        &mut self,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        initial: String,
        ok: &'static str,
        submit: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) -> Result<(), String> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| gpui_kit::component::input::TextareaState::new(window, cx).auto_grow(4, 12).default_value(initial));
        self.ask(prompt::PromptBox::Text(input), title.into(), detail.into(), ok, Rc::new(submit), window, cx);
    }

    /// The dialog behind [`Self::prompt`] and [`Self::prompt_text`]. The
    /// initial text starts selected, so typing replaces it.
    #[allow(clippy::too_many_arguments)]
    fn ask(
        &mut self,
        input: prompt::PromptBox,
        title: SharedString,
        detail: SharedString,
        ok: &'static str,
        submit: prompt::Submit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        input.select_all(cx);
        // Enter in the input and the dialog's OK can both fire; act once.
        let done = Rc::new(Cell::new(false));
        let run = {
            let input = input.clone();
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                if done.replace(true) {
                    return;
                }
                match submit(this, input.value(cx), window, cx) {
                    Ok(()) => this.notice = None,
                    Err(message) => this.report(message.into(), cx),
                }
            }
        };
        let run = Rc::new(run);
        // Closing the dialog from Enter in its input doesn't go through the
        // dialog's own close path, which would restore focus; do it here.
        // Several lines: Enter is a new line, and only Ctrl+Enter submits.
        let previous_focus = window.focused(cx);
        let multi_line = matches!(input, prompt::PromptBox::Text(_));
        let on_event = {
            let run = run.clone();
            move |this: &mut Self, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>| {
                if let InputEvent::PressEnter { secondary, .. } = event
                    && (*secondary || !multi_line)
                {
                    run(this, window, cx);
                    window.close_dialog(cx);
                    if let Some(focus) = &previous_focus {
                        focus.focus(window, cx);
                    }
                }
            }
        };
        self._dialog_subscription = Some(match &input {
            prompt::PromptBox::Line(line) => cx.subscribe_in(line, window, move |this, _, e, w, cx| on_event(this, e, w, cx)),
            prompt::PromptBox::Text(text) => cx.subscribe_in(text, window, move |this, _, e, w, cx| on_event(this, e, w, cx)),
        });
        let this = cx.entity().downgrade();
        let initial_focus = Cell::new(true);
        let submit_hint = format!("{} to {}", if cfg!(target_os = "macos") { "⌘↩" } else { "Ctrl+Enter" }, ok.to_lowercase());
        window.open_dialog(cx, move |dialog, window, cx| {
            if initial_focus.replace(false) {
                input.focus_handle(cx).focus(window, cx);
            }
            let (this, run) = (this.clone(), run.clone());
            let muted = cx.theme().muted_foreground;
            dialog
                .title(title.clone())
                .w(px(if multi_line { 480. } else { 420. }))
                .child(
                    v_flex()
                        .gap_2()
                        .child(div().text_sm().text_color(muted).child(detail.clone()))
                        .child(input.element()),
                )
                .footer(
                    DialogFooter::new()
                        .when(multi_line, |footer| {
                            footer.child(
                                div()
                                    .debug_selector(|| "prompt-hint".into())
                                    .flex_1()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(submit_hint.clone()),
                            )
                        })
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("prompt-ok").primary().label(ok))),
                )
                .on_ok(move |_, window, cx| {
                    this.update(cx, |this, cx| run(this, window, cx)).ok();
                    true
                })
        });
    }

    // ---- Rendering ------------------------------------------------------

    /// Live word counts: the open scene's from its editor, the rest as saved.
    fn word_counts(&self, cx: &App) -> WordCounts {
        let live = self.open.as_ref().and_then(|open| {
            let (id, Doc::Scene(editor)) = (open.scene_id()?, &open.doc) else { return None };
            Some((id.clone(), editor.read(cx).words()))
        });
        let scene = |id: &Slug| match &live {
            Some((open, words)) if open == id => *words,
            _ => self.project.scene_word_count(id),
        };
        let mut by_item = HashMap::new();
        let mut manuscript = 0;
        for chapter in &self.project.structure.chapters {
            let mut total = 0;
            for id in &chapter.scenes {
                let words = scene(id);
                total += words;
                by_item.insert(BinderRef::Scene(id.clone()).id(), words);
            }
            manuscript += total;
            by_item.insert(BinderRef::Chapter(chapter.id.clone()).id(), total);
        }
        for id in self.project.unplaced_scenes() {
            by_item.insert(BinderRef::Scene(id.clone()).id(), scene(id));
        }
        let open_scene = self.open_scene_id();
        WordCounts {
            selection: self.prose_editor(cx).map_or(0, |editor| editor.read(cx).selection_words()),
            scene: live.as_ref().map(|(_, words)| *words),
            chapter: open_scene
                .and_then(|id| self.project.structure.chapter_of(id))
                .and_then(|c| by_item.get(&BinderRef::Chapter(c.id.clone()).id()).copied()),
            manuscript,
            by_item: Rc::new(by_item),
        }
    }

    fn render_binder(&self, counts: &WordCounts, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let counts = counts.by_item.clone();
        let stale = self.stale_ids.clone();
        let (muted, warning) = (theme.muted_foreground, theme.warning);
        let menu_target = self.focus.clone();
        let binder = self.binder.clone();
        v_flex()
            .size_full()
            .key_context(BINDER_CONTEXT)
            .bg(theme.sidebar)
            .text_color(theme.sidebar_foreground)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .child(
                h_flex()
                    .px_3()
                    .py_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(self.project.title().to_uppercase()),
            )
            .on_action(cx.listener(Self::on_binder_first))
            .on_action(cx.listener(Self::on_binder_last))
            .child(div().px_2().pb_2().child(Input::new(&self.binder_filter).small()))
            .child(
                tree(&self.binder, move |ix, entry, selected, _, _| {
                    let item = entry.item();
                    let chevron = if entry.is_folder() {
                        let icon = if entry.is_expanded() { IconName::ChevronDown } else { IconName::ChevronRight };
                        Icon::new(icon).xsmall().into_any_element()
                    } else {
                        div().w_3().into_any_element()
                    };
                    let words = counts.get(&item.id).map(|w| format_count(*w));
                    // A stale record: a dot, and the word, so color isn't the
                    // only sign; a collapsed group, how many it holds.
                    let stale = match stale.get(&item.id) {
                        Some(_) if !entry.is_folder() => Some("stale".to_owned()),
                        Some(n) if !entry.is_expanded() => Some(format!("{n} stale")),
                        _ => None,
                    }
                    .map(|label| {
                        h_flex().flex_none().pr_2().gap_1().text_xs().text_color(warning).child("●").child(label)
                    });
                    ListItem::new(ix).selected(selected).py_0p5().child(
                        h_flex()
                            .w_full()
                            .gap_1()
                            .pl(px(entry.depth() as f32 * 14.))
                            .child(chevron)
                            .child(div().flex_1().min_w_0().text_sm().truncate().child(item.label.clone()))
                            .children(stale)
                            .children(words.map(|w| div().flex_none().pr_2().text_xs().text_color(muted).child(w))),
                    )
                })
                .context_menu(move |ix, entry, menu, window, cx| {
                    // Right-clicking a row selects it, so the actions apply to it.
                    binder.update(cx, |tree, cx| tree.set_selected_index(Some(ix), cx));
                    let menu = menu.action_context(menu_target.clone());
                    let _ = window;
                    match BinderRef::parse(&entry.item().id) {
                        Some(BinderRef::Scene(_)) | Some(BinderRef::Chapter(_)) => menu
                            .menu("New scene", Box::new(NewScene))
                            .menu("New chapter", Box::new(NewChapter))
                            .separator()
                            .menu("Rename…", Box::new(RenameItem))
                            .menu("Change ID…", Box::new(ChangeItemId))
                            .separator()
                            .menu("Move up", Box::new(MoveItemUp))
                            .menu("Move down", Box::new(MoveItemDown))
                            .menu("Move to chapter…", Box::new(MoveSceneToChapter))
                            .separator()
                            .menu("Delete…", Box::new(DeleteItem)),
                        Some(BinderRef::Entity(_)) => menu
                            .menu("New entity…", Box::new(NewEntity))
                            .separator()
                            .menu("Rename…", Box::new(RenameItem))
                            .menu("Change ID…", Box::new(ChangeItemId))
                            .menu("Mark reviewed", Box::new(MarkConfirmed))
                            .menu("Mark up to date", Box::new(MarkUpToDate))
                            .menu("Edit type", Box::new(EditEntityType))
                            .separator()
                            .menu("Delete…", Box::new(DeleteItem)),
                        Some(BinderRef::EntityType(_)) => menu
                            .menu("New entity…", Box::new(NewEntity))
                            .menu("New entity type…", Box::new(NewEntityType))
                            .separator()
                            .menu("Edit type", Box::new(EditEntityType))
                            .menu("Change ID…", Box::new(ChangeItemId))
                            .separator()
                            .menu("Delete…", Box::new(DeleteItem)),
                        Some(BinderRef::Event(_)) => story_record_menu(menu, "New event…", Box::new(NewEvent)),
                        Some(BinderRef::Fact(_)) => story_record_menu(menu, "New fact…", Box::new(NewFact)),
                        Some(BinderRef::Thread(_)) => story_record_menu(menu, "New thread…", Box::new(NewThread)),
                        Some(BinderRef::Calendar(_)) => menu
                            .menu("New calendar…", Box::new(NewCalendar))
                            .separator()
                            .menu("Rename…", Box::new(RenameItem))
                            .menu("Change ID…", Box::new(ChangeItemId))
                            .separator()
                            .menu("Delete…", Box::new(DeleteItem)),
                        Some(BinderRef::View(StoryView::Timeline)) => menu
                            .menu("Open the timeline", Box::new(OpenTimeline))
                            .separator()
                            .menu("New event…", Box::new(NewEvent))
                            .menu("New calendar…", Box::new(NewCalendar)),
                        Some(BinderRef::View(StoryView::Knowledge)) => menu
                            .menu("Open the knowledge matrix", Box::new(OpenKnowledge))
                            .separator()
                            .menu("New fact…", Box::new(NewFact)),
                        Some(BinderRef::View(StoryView::Threads)) => menu
                            .menu("Open the thread graph", Box::new(OpenThreads))
                            .separator()
                            .menu("New thread…", Box::new(NewThread)),
                        Some(BinderRef::View(StoryView::Progress)) => menu
                            .menu("Open progress", Box::new(OpenProgress))
                            .menu("Set session goal…", Box::new(SetSessionGoal)),
                        _ if entry.item().id == binder::CALENDARS.id() => {
                            menu.menu("New calendar…", Box::new(NewCalendar))
                        }
                        _ if entry.item().id == binder::BIBLE.id() => menu
                            .menu("New entity…", Box::new(NewEntity))
                            .menu("New entity type…", Box::new(NewEntityType)),
                        _ => menu.menu("New scene", Box::new(NewScene)).menu("New chapter", Box::new(NewChapter)),
                    }
                })
                .flex_1(),
            )
    }

    fn render_editor(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.open.as_ref().map(|open| &open.doc) {
            Some(Doc::Scene(editor)) => editor.clone().into_any_element(),
            Some(Doc::Entity(sheet)) => sheet.clone().into_any_element(),
            Some(Doc::Type(editor)) => editor.clone().into_any_element(),
            Some(Doc::Timeline(v)) => v.clone().into_any_element(),
            Some(Doc::Knowledge(v)) => v.clone().into_any_element(),
            Some(Doc::Threads(v)) => v.clone().into_any_element(),
            Some(Doc::Record(sheet)) => sheet.clone().into_any_element(),
            Some(Doc::Calendar(editor)) => editor.clone().into_any_element(),
            Some(Doc::Manual(v)) => v.clone().into_any_element(),
            Some(Doc::Progress(v)) => v.clone().into_any_element(),
            Some(Doc::Import(v)) => v.clone().into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("Select a scene or a story-bible entry in the binder, or press Ctrl+N to create a scene.")
                .into_any_element(),
        }
    }

    fn render_status_bar(&self, counts: &WordCounts, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let title = self.open.as_ref().and_then(|open| self.title_of(&open.target));
        let (save_label, save_color) = match &self.save_state {
            SaveState::Saved => (SharedString::from("Saved"), theme.muted_foreground),
            SaveState::Pending => ("Unsaved changes".into(), theme.muted_foreground),
            SaveState::Conflict => ("Changed on disk".into(), theme.warning),
            SaveState::Failed(e) => (format!("Error: {e}").into(), theme.danger),
        };
        let commit = match &self.commit_state {
            CommitState::Idle => None,
            CommitState::Running => Some(("Committing…".into(), theme.muted_foreground)),
            CommitState::Done(summary) => Some((format!("Committed: {summary}"), theme.muted_foreground)),
            CommitState::Failed(e) => Some((format!("Not versioned: {e}"), theme.danger)),
        };
        let problems = self.project.problems.len();
        let held = self.held_back.len();
        let plural = |n: usize| if n == 1 { "" } else { "s" };

        let mode = self.prose_editor(cx).and_then(|editor| editor.read(cx).mode_label(cx));
        h_flex()
            .h(px(26.))
            .px_3()
            .gap_4()
            .flex_none()
            .bg(theme.status_bar)
            .border_t_1()
            .border_color(theme.status_bar_border)
            .text_xs()
            .text_color(theme.muted_foreground)
            .children(mode.map(|m| div().min_w(px(64.)).font_semibold().text_color(theme.foreground).child(m)))
            .children(title.map(|t| div().text_color(theme.foreground).child(t)))
            .when(counts.selection > 0, |this| this.child(format!("Selection: {}", format_count(counts.selection))))
            .children(counts.scene.map(|w| format!("Scene: {}", format_count(w))))
            .children(counts.chapter.map(|w| format!("Chapter: {}", format_count(w))))
            .child(format!("Manuscript: {} words", format_count(counts.manuscript)))
            .children(self.render_session_status(cx))
            .children(self.render_revision_status(cx))
            .child(div().flex_1())
            .children(self.notice.clone().map(|n| div().text_color(theme.danger).truncate().child(n)))
            .children(self.info.clone().map(|(message, detail)| {
                div()
                    .id("status-info")
                    .truncate()
                    .text_color(theme.foreground)
                    .child(message)
                    .when_some(detail, |this, detail| this.tooltip(crate::keys::tip(detail)))
            }))
            .when(problems > 0, |this| {
                this.child(
                    div()
                        .text_color(theme.warning)
                        .child(format!("{problems} file problem{} (see terminal)", plural(problems))),
                )
            })
            .when(held > 0, |this| {
                this.child(
                    div()
                        .text_color(theme.warning)
                        .child(format!("{held} large file{} not versioned (see terminal)", plural(held))),
                )
            })
            .children(self.render_diagnostic_count(cx))
            .children(self.render_proposal_count(cx))
            .children(commit.map(|(label, color)| div().max_w(px(320.)).truncate().text_color(color).child(label)))
            .child(
                Button::new("view-mode")
                    .ghost()
                    .xsmall()
                    .label(self.view_mode.label())
                    .tooltip(crate::keys::tooltip("Switch editor view: source, preview or rendered", &CycleEditorView, cx))
                    .on_click(|_, window, cx| window.dispatch_action(CycleEditorView.boxed_clone(), cx)),
            )
            .when(matches!(self.save_state, SaveState::Conflict), |this| {
                this.child(
                    Button::new("conflict-reload")
                        .ghost()
                        .xsmall()
                        .label("Reload from disk")
                        .tooltip("Discard edits made here since the last save and load the file's version")
                        .on_click(cx.listener(|this, _, window, cx| this.reload_open(window, cx))),
                )
                .child(
                    Button::new("conflict-keep")
                        .ghost()
                        .xsmall()
                        .label("Keep mine")
                        .tooltip("Write this version over the file")
                        .on_click(cx.listener(|this, _, _, cx| this.keep_open(cx))),
                )
            })
            .child(div().text_color(save_color).child(save_label))
    }
}

struct WordCounts {
    selection: usize,
    scene: Option<usize>,
    chapter: Option<usize>,
    manuscript: usize,
    /// By binder item id.
    by_item: Rc<HashMap<SharedString, usize>>,
}

/// `12345` → `12,345`.
pub(crate) fn format_count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.inspector_dirty && self.show_inspector {
            self.refresh_inspector(window, cx);
        }
        // The focused view can go away (the binder opened another item while
        // focus was in the old one); keys would then reach nothing.
        if window.focused(cx).is_none() {
            match &self.open {
                Some(_) => self.on_focus_editor(&FocusEditor, window, cx),
                None => self.focus.focus(window, cx),
            }
        }
        self.sync_bottom_panel(cx);
        let counts = self.word_counts(cx);
        let main = if self.show_binder || self.show_inspector {
            let mut panels = h_resizable("workspace");
            if self.show_binder {
                panels = panels.child(
                    resizable_panel()
                        .size(px(260.))
                        .size_range(px(160.)..px(520.))
                        .child(self.render_binder(&counts, cx)),
                );
            }
            panels = panels.child(resizable_panel().child(self.render_center(cx)));
            if self.show_inspector {
                panels = panels.child(
                    resizable_panel().size(px(300.)).size_range(px(220.)..px(560.)).child(self.inspector.clone()),
                );
            }
            panels.into_any_element()
        } else {
            self.render_center(cx)
        };
        Self::revision_actions(v_flex().id("workspace"), cx)
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_new_scene))
            .on_action(cx.listener(Self::on_new_chapter))
            .on_action(cx.listener(Self::on_save))
            .on_action(cx.listener(Self::on_checkpoint))
            .on_action(cx.listener(Self::on_toggle_binder))
            .on_action(cx.listener(Self::on_cycle_view))
            .on_action(cx.listener(Self::on_focus_binder))
            .on_action(cx.listener(Self::on_focus_editor))
            .on_action(cx.listener(Self::on_rename))
            .on_action(cx.listener(Self::on_change_id))
            .on_action(cx.listener(Self::on_move_up))
            .on_action(cx.listener(Self::on_move_down))
            .on_action(cx.listener(Self::on_delete))
            .on_action(cx.listener(Self::on_move_to_chapter))
            .on_action(cx.listener(Self::on_filter_binder))
            .on_action(cx.listener(Self::on_clear_binder_filter))
            .on_action(cx.listener(Self::on_open_item))
            .on_action(cx.listener(Self::on_commands))
            .on_action(cx.listener(Self::on_pick_scene))
            .on_action(cx.listener(Self::on_pick_entity))
            .on_action(cx.listener(Self::on_pick_anything))
            .on_action(cx.listener(Self::on_pick_recent))
            .on_action(cx.listener(Self::on_pick_annotation))
            .on_action(cx.listener(Self::on_import_theme))
            .on_action(cx.listener(Self::on_export))
            .on_action(cx.listener(Self::on_export_archive))
            .on_action(cx.listener(Self::on_import_manuscript))
            .on_action(cx.listener(Self::on_add_comment))
            .on_action(cx.listener(Self::on_add_suggestion))
            .on_action(cx.listener(Self::on_reply_to_comment))
            .on_action(cx.listener(Self::on_new_entity))
            .on_action(cx.listener(Self::on_new_entity_type))
            .on_action(cx.listener(Self::on_edit_entity_type))
            .on_action(cx.listener(Self::on_mark_confirmed))
            .on_action(cx.listener(Self::on_open_timeline))
            .on_action(cx.listener(Self::on_open_knowledge))
            .on_action(cx.listener(Self::on_open_threads))
            .on_action(cx.listener(Self::on_new_event))
            .on_action(cx.listener(Self::on_new_fact))
            .on_action(cx.listener(Self::on_new_thread))
            .on_action(cx.listener(Self::on_new_calendar))
            .on_action(cx.listener(Self::on_mark_up_to_date))
            .on_action(cx.listener(Self::on_open_progress))
            .on_action(cx.listener(Self::on_set_session_goal))
            .on_action(cx.listener(Self::on_toggle_inspector))
            .on_action(cx.listener(Self::on_focus_inspector))
            .on_action(cx.listener(Self::on_toggle_bottom_panel))
            .on_action(cx.listener(Self::on_focus_bottom_panel))
            .on_action(cx.listener(Self::on_show_review))
            .on_action(cx.listener(Self::on_show_diagnostics))
            .on_action(cx.listener(Self::on_accept_proposal))
            .on_action(cx.listener(Self::on_reject_proposal))
            .on_action(cx.listener(Self::on_next_review_item))
            .on_action(cx.listener(Self::on_previous_review_item))
            .on_action(cx.listener(Self::on_help))
            .on_action(cx.listener(Self::on_open_manual))
            .on_action(cx.listener(Self::on_pick_manual))
            .on_action(cx.listener(Self::on_toggle_focus_mode))
            .on_action(cx.listener(Self::on_toggle_typewriter))
            .size_full()
            .child(div().flex_1().min_h_0().child(main))
            .when(!self.in_focus_mode(), |this| this.child(self.render_status_bar(&counts, cx)))
    }
}

/// The binder's menu for an event, fact or thread.
fn story_record_menu(
    menu: gpui_kit::component::menu::PopupMenu,
    new: &'static str,
    action: Box<dyn Action>,
) -> gpui_kit::component::menu::PopupMenu {
    menu.menu(new, action)
        .separator()
        .menu("Rename…", Box::new(RenameItem))
        .menu("Change ID…", Box::new(ChangeItemId))
        .menu("Mark reviewed", Box::new(MarkConfirmed))
        .menu("Mark up to date", Box::new(MarkUpToDate))
        .separator()
        .menu("Delete…", Box::new(DeleteItem))
}

/// Why the open document couldn't be saved.
enum SaveError {
    Core(Error),
    /// The type editor's definition isn't valid yet.
    Invalid(String),
}

impl From<Error> for SaveError {
    fn from(e: Error) -> Self {
        Self::Core(e)
    }
}

/// Whether two type definitions would write the same file.
fn same_type(a: &longhand_core::entity::EntityType, b: &longhand_core::entity::EntityType) -> bool {
    toml::to_string(a).ok() == toml::to_string(b).ok()
}

mod annotations;
mod bible;
mod diagnostics;
mod export;
mod external;
mod focus;
mod import;
mod manual;
mod pickers;
mod prompt;
mod records;
mod review;
mod revision;
mod story;
mod story_info;
mod themes;
mod writing;
pub use review::{AcceptProposal, RejectProposal, ShowDiagnostics, ShowReview, ToggleBottomPanel};
#[cfg(test)]
mod tests;
