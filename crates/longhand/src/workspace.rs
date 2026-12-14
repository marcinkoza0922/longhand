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
use longhand_core::{Error, Project, Slug};

use crate::binder::{self, BinderRef};
use crate::editor::{SceneEditor, SceneEditorEvent, ViewMode};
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

struct OpenScene {
    id: Slug,
    editor: Entity<SceneEditor>,
    _subscription: Subscription,
}

pub struct Workspace {
    project: Project,
    binder: Entity<TreeState>,
    binder_filter: Entity<InputState>,
    open: Option<OpenScene>,
    view_mode: ViewMode,
    show_binder: bool,
    save_state: SaveState,
    pending_save: Option<Task<()>>,
    /// Version control, if the project's repository could be opened.
    vcs: Option<Arc<Mutex<Vcs>>>,
    commit_state: CommitState,
    held_back: Vec<HeldBack>,
    idle_commit: Option<Task<()>>,
    /// The last error from a binder action, shown in the status bar.
    notice: Option<SharedString>,
    ui_state: UiStateStore,
    /// Command names, most recently run first.
    recent_commands: Vec<String>,
    /// Binder ids of recently opened items, most recent first.
    recent_items: Vec<String>,
    focus: FocusHandle,
    _dialog_subscription: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    pub fn new(project: Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = UiStateStore::for_project(project.manifest.id);
        Self::with_ui_state(project, store, window, cx)
    }

    pub fn with_ui_state(project: Project, ui_state: UiStateStore, window: &mut Window, cx: &mut Context<Self>) -> Self {
        for problem in &project.problems {
            eprintln!("longhand: {}: {}", problem.path.display(), problem.message);
        }
        let binder = cx.new(|cx| TreeState::new(cx).items(binder::items(&project, "")));
        let binder_filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter"));
        let subscriptions = vec![
            cx.observe_in(&binder, window, Self::on_binder_changed),
            cx.subscribe_in(&binder_filter, window, Self::on_binder_filter_event),
            cx.on_app_quit(|this, cx| {
                this.shutdown(cx);
                async {}
            }),
        ];
        let (vcs, commit_state) = match Vcs::open_or_init(project.root()) {
            Ok(vcs) => (Some(Arc::new(Mutex::new(vcs))), CommitState::Idle),
            Err(e) => (None, CommitState::Failed(e.to_string().into())),
        };
        let restored = ui_state.load();
        let mut this = Self {
            project,
            binder,
            binder_filter,
            open: None,
            view_mode: restored.view.as_deref().and_then(ViewMode::from_key).unwrap_or(ViewMode::Source),
            show_binder: !restored.hide_binder,
            save_state: SaveState::Saved,
            pending_save: None,
            vcs,
            commit_state,
            held_back: Vec::new(),
            idle_commit: None,
            notice: None,
            ui_state,
            recent_commands: restored.recent_commands.clone(),
            recent_items: restored.recent.clone(),
            focus: cx.focus_handle(),
            _dialog_subscription: None,
            _subscriptions: subscriptions,
        };

        let last = restored.scene.and_then(|s| Slug::new(s).ok()).filter(|id| this.project.scene(id).is_some());
        let first = this.project.structure.scenes().next().cloned();
        match (last, first) {
            (Some(id), _) => {
                this.open_scene(id, true, window, cx);
                if let Some(open) = &this.open {
                    open.editor.update(cx, |editor, cx| editor.set_cursor(restored.cursor, window, cx));
                }
            }
            (None, Some(id)) => this.open_scene(id, true, window, cx),
            (None, None) => this.focus.focus(window, cx),
        }
        this
    }

    /// Save everything, remember the UI state and commit. Called when the
    /// app quits or another project replaces this one.
    pub fn shutdown(&mut self, cx: &mut Context<Self>) {
        self.save_now(cx);
        self.persist_ui_state(cx);
        self.commit_blocking(None, cx);
    }

    // ---- Scenes ---------------------------------------------------------

    fn open_scene(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.as_ref().is_some_and(|open| open.id == id) {
            return;
        }
        self.save_now(cx);
        let Some(scene) = self.project.scene(&id) else { return };
        let view_mode = self.view_mode;
        let editor = cx.new(|cx| SceneEditor::new(scene.prose(), view_mode, window, cx));
        let subscription = cx.subscribe_in(&editor, window, |this, _, event, window, cx| match event {
            SceneEditorEvent::Changed => this.schedule_save(window, cx),
            SceneEditorEvent::SelectionChanged => cx.notify(),
            SceneEditorEvent::OpenEntity(_) => {}
        });
        if focus {
            editor.update(cx, |editor, cx| editor.focus(window, cx));
        }
        self.open = Some(OpenScene { id: id.clone(), editor, _subscription: subscription });
        self.select_in_binder(&BinderRef::Scene(id.clone()), cx);
        self.remember_item(&BinderRef::Scene(id), cx);
        cx.notify();
    }

    fn close_scene(&mut self, cx: &mut Context<Self>) {
        self.pending_save = None;
        self.open = None;
        self.save_state = SaveState::Saved;
        cx.notify();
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

    /// Write the open scene to disk if it changed.
    pub fn save_now(&mut self, cx: &mut Context<Self>) {
        self.pending_save = None;
        let Some(open) = &self.open else { return };
        if matches!(self.save_state, SaveState::Conflict) {
            return;
        }
        let text = open.editor.read(cx).text(cx);
        self.save_state = match self.project.save_scene_prose(&open.id, &text) {
            Ok(()) => SaveState::Saved,
            Err(Error::ChangedOnDisk(_)) => SaveState::Conflict,
            Err(e) => SaveState::Failed(e.to_string().into()),
        };
        self.persist_ui_state(cx);
        cx.notify();
    }

    /// Resolve a conflict by reading the scene from disk, dropping the
    /// edits made in Longhand since the last save.
    fn reload_open_scene(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.open else { return };
        let id = open.id.clone();
        let cursor = open.editor.read(cx).cursor(cx);
        if let Err(e) = self.project.reload_scene(&id) {
            self.save_state = SaveState::Failed(e.to_string().into());
            return cx.notify();
        }
        self.close_scene(cx);
        self.open_scene(id, true, window, cx);
        if let Some(open) = &self.open {
            open.editor.update(cx, |editor, cx| editor.set_cursor(cursor, window, cx));
        }
        self.refresh_binder(cx);
    }

    /// Resolve a conflict by writing Longhand's version over the file.
    fn keep_open_scene(&mut self, cx: &mut Context<Self>) {
        let Some(open) = &self.open else { return };
        let text = open.editor.read(cx).text(cx);
        self.save_state = match self.project.overwrite_scene_prose(&open.id, &text) {
            Ok(()) => SaveState::Saved,
            Err(e) => SaveState::Failed(e.to_string().into()),
        };
        cx.notify();
    }

    fn persist_ui_state(&self, cx: &App) {
        let (scene, cursor) = match &self.open {
            Some(open) => (Some(open.id.to_string()), open.editor.read(cx).cursor(cx)),
            None => (None, 0),
        };
        self.ui_state.save(&UiState {
            scene,
            cursor,
            view: Some(self.view_mode.key().to_owned()),
            hide_binder: !self.show_binder,
            recent_commands: self.recent_commands.clone(),
            recent: self.recent_items.clone(),
        });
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
        if let Some(BinderRef::Scene(id)) = selected {
            self.open_scene(id, false, window, cx);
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
        if let Some(BinderRef::Scene(id)) = self.target(cx) {
            self.open_scene(id, true, window, cx);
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
        selected.or_else(|| self.open.as_ref().map(|open| BinderRef::Scene(open.id.clone())))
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
            _ => {}
        }
    }

    fn change_scene_id(&mut self, id: &Slug, new: &Slug, cx: &mut Context<Self>) -> longhand_core::Result<()> {
        self.save_now(cx);
        self.project.change_scene_id(id, new)?;
        if let Some(open) = &mut self.open
            && &open.id == id
        {
            open.id = new.clone();
        }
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
            _ => {}
        }
    }

    fn delete_scene(&mut self, id: &Slug, cx: &mut Context<Self>) {
        // Commit first, so the scene can be restored from history.
        self.commit_blocking(None, cx);
        if self.open.as_ref().is_some_and(|open| &open.id == id) {
            self.close_scene(cx);
        }
        match self.project.delete_scene(id) {
            Ok(()) => self.structure_changed(cx),
            Err(e) => self.report_error(e, cx),
        }
    }

    /// After any change to the manuscript's structure or titles.
    fn structure_changed(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.refresh_binder(cx);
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
        if let Some(open) = &self.open {
            let mode = self.view_mode;
            open.editor.update(cx, |editor, cx| editor.set_view(mode, cx));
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
        if let Some(open) = &self.open {
            open.editor.update(cx, |editor, cx| editor.focus(window, cx));
        }
    }

    fn report_error(&mut self, error: Error, cx: &mut Context<Self>) {
        self.report(error.to_string().into(), cx);
    }

    fn report(&mut self, message: SharedString, cx: &mut Context<Self>) {
        self.notice = Some(message);
        cx.notify();
    }

    /// Ask for one line of text in a dialog. `submit` returns an error
    /// message to show in the status bar, or `Ok` to close.
    #[allow(clippy::too_many_arguments)]
    fn prompt(
        &mut self,
        title: &'static str,
        detail: &'static str,
        initial: String,
        ok: &'static str,
        submit: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) -> Result<(), String> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        input.update(cx, |input, cx| {
            let len = input.text().len();
            input.set_selected_range(0..len, cx);
        });
        let submit = Rc::new(submit);
        let run = {
            let input = input.clone();
            let submit = submit.clone();
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                let value = input.read(cx).value().to_string();
                match submit(this, value, window, cx) {
                    Ok(()) => this.notice = None,
                    Err(message) => this.report(message.into(), cx),
                }
            }
        };
        let run = Rc::new(run);
        // Closing the dialog from Enter in its input doesn't go through the
        // dialog's own close path, which would restore focus; do it here.
        let previous_focus = window.focused(cx);
        self._dialog_subscription = Some(cx.subscribe_in(&input, window, {
            let run = run.clone();
            move |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    run(this, window, cx);
                    window.close_dialog(cx);
                    if let Some(focus) = &previous_focus {
                        focus.focus(window, cx);
                    }
                }
            }
        }));
        let this = cx.entity().downgrade();
        let initial_focus = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if initial_focus.replace(false) {
                input.read(cx).focus_handle(cx).focus(window, cx);
            }
            let (this, run) = (this.clone(), run.clone());
            dialog
                .title(title)
                .w(px(420.))
                .child(
                    v_flex()
                        .gap_2()
                        .child(div().text_sm().text_color(cx.theme().muted_foreground).child(detail))
                        .child(Input::new(&input)),
                )
                .footer(
                    DialogFooter::new()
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
        let live = self.open.as_ref().map(|open| (open.id.clone(), open.editor.read(cx).words()));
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
        let open = self.open.as_ref();
        WordCounts {
            selection: open.map_or(0, |open| open.editor.read(cx).selection_words()),
            scene: live.as_ref().map(|(_, words)| *words),
            chapter: open
                .and_then(|open| self.project.structure.chapter_of(&open.id))
                .and_then(|c| by_item.get(&BinderRef::Chapter(c.id.clone()).id()).copied()),
            manuscript,
            by_item: Rc::new(by_item),
        }
    }

    fn render_binder(&self, counts: &WordCounts, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let counts = counts.by_item.clone();
        let muted = theme.muted_foreground;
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
                    ListItem::new(ix).selected(selected).py_0p5().child(
                        h_flex()
                            .w_full()
                            .gap_1()
                            .pl(px(entry.depth() as f32 * 14.))
                            .child(chevron)
                            .child(div().flex_1().min_w_0().text_sm().truncate().child(item.label.clone()))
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
                        _ => menu.menu("New scene", Box::new(NewScene)).menu("New chapter", Box::new(NewChapter)),
                    }
                })
                .flex_1(),
            )
    }

    fn render_editor(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.open {
            Some(open) => open.editor.clone().into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("Select a scene in the binder, or press Ctrl+N to create one.")
                .into_any_element(),
        }
    }

    fn render_status_bar(&self, counts: &WordCounts, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let title = self.open.as_ref().and_then(|open| self.project.scene(&open.id)).map(|s| s.meta().title.clone());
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

        let mode = self.open.as_ref().and_then(|open| open.editor.read(cx).mode_label(cx));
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
            .child(div().flex_1())
            .children(self.notice.clone().map(|n| div().text_color(theme.danger).truncate().child(n)))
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
            .children(commit.map(|(label, color)| div().max_w(px(320.)).truncate().text_color(color).child(label)))
            .child(
                Button::new("view-mode")
                    .ghost()
                    .xsmall()
                    .label(self.view_mode.label())
                    .tooltip_with_action("Switch editor view", &CycleEditorView, Some(CONTEXT))
                    .on_click(|_, window, cx| window.dispatch_action(CycleEditorView.boxed_clone(), cx)),
            )
            .when(matches!(self.save_state, SaveState::Conflict), |this| {
                this.child(
                    Button::new("conflict-reload")
                        .ghost()
                        .xsmall()
                        .label("Reload from disk")
                        .tooltip("Discard edits made here since the last save and load the file's version")
                        .on_click(cx.listener(|this, _, window, cx| this.reload_open_scene(window, cx))),
                )
                .child(
                    Button::new("conflict-keep")
                        .ghost()
                        .xsmall()
                        .label("Keep mine")
                        .tooltip("Write this version over the file")
                        .on_click(cx.listener(|this, _, _, cx| this.keep_open_scene(cx))),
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
fn format_count(n: usize) -> String {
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let counts = self.word_counts(cx);
        let main = if self.show_binder {
            h_resizable("workspace")
                .child(
                    resizable_panel()
                        .size(px(260.))
                        .size_range(px(160.)..px(520.))
                        .child(self.render_binder(&counts, cx)),
                )
                .child(resizable_panel().child(self.render_editor(cx)))
                .into_any_element()
        } else {
            self.render_editor(cx)
        };
        v_flex()
            .id("workspace")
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
            .size_full()
            .child(div().flex_1().min_h_0().child(main))
            .child(self.render_status_bar(&counts, cx))
    }
}

mod pickers;
#[cfg(test)]
mod tests;
