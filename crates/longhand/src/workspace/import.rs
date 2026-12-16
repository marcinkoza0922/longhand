//! Import manuscript… in the workspace
//! (`docs/design/import-export/import.md`, "DOCX, ODT or Markdown"): ask for the
//! file, read it off the UI thread, open the split view (`crate::import::view`)
//! in the editor area, and on Import write its plan into the project as
//! one commit.

use std::collections::HashSet;
use std::path::PathBuf;

use gpui_kit::*;
use longhand_core::{Slug, import};
use longhand_core::import::split::SourceDoc;

use super::{Doc, OpenDoc, Workspace};
use crate::binder::BinderRef;
use crate::import::view::{ImportView, ImportViewEvent};
use crate::import::{ImportManuscript, ManuscriptKind, file_name, read_manuscript};

/// The manuscript in the split view.
pub(super) struct ImportSession {
    /// Its file name, "Draft.docx": the commit message and the view's title.
    pub name: String,
    /// What was open before the view, to go back to on Cancel.
    pub previous: Option<BinderRef>,
}

impl Workspace {
    pub(super) fn on_import_manuscript(&mut self, _: &ImportManuscript, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import manuscript".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let path = match paths.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Err(e)) => {
                    let message = format!("Couldn't ask for the manuscript: {e}");
                    this.update(cx, |this, cx| this.report(message.into(), cx)).ok();
                    return;
                }
                _ => None,
            };
            let Some(path) = path else { return };
            this.update_in(cx, |this, window, cx| this.import_manuscript_from(path, window, cx)).ok();
        })
        .detach();
    }

    /// Read the manuscript at `path` on a background thread, then open the
    /// split view on it.
    pub(crate) fn import_manuscript_from(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = file_name(&path);
        if ManuscriptKind::of(&path).is_none() {
            let message =
                format!("Longhand can't import {name}: choose a Word (.docx), OpenDocument (.odt), Markdown (.md) or text (.txt) file.");
            return self.report(message.into(), cx);
        }
        self.report_info(format!("Reading {name}…").into(), None, cx);
        let task = cx.background_spawn(async move { read_manuscript(&path) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| match result {
                Ok(doc) => {
                    this.info = None;
                    this.open_import_view(name, doc, window, cx);
                }
                Err(e) => this.report(format!("Couldn't read {name}: {e}").into(), cx),
            })
            .ok();
        })
        .detach();
    }

    fn open_import_view(&mut self, name: String, doc: SourceDoc, window: &mut Window, cx: &mut Context<Self>) {
        // One manuscript at a time.
        self.show_open(&BinderRef::Import, window, cx);
        if !self.save_to_leave(cx) {
            let this = cx.entity().downgrade();
            let then = move |window: &mut Window, cx: &mut App| {
                this.update(cx, |this, cx| this.open_import_view(name, doc, window, cx)).ok();
            };
            return self.ask_to_leave(then, window, cx);
        }
        let previous = match (&self.pane.open, self.import.take()) {
            // Another manuscript replaces the one in the view.
            (Some(open), Some(import)) if open.target == BinderRef::Import => import.previous,
            (open, _) => open.as_ref().map(|open| open.target.clone()),
        };
        let levels = self.project.levels().clone();
        let view = cx.new(|cx| ImportView::new(name.clone(), doc, levels, window, cx));
        let subscription = cx.subscribe_in(&view, window, |this, _, event, window, cx| match event {
            ImportViewEvent::Import => this.import_from_view(window, cx),
            ImportViewEvent::Cancel => this.cancel_import(window, cx),
        });
        self.import = Some(ImportSession { name, previous });
        self.set_open(OpenDoc { target: BinderRef::Import, doc: Doc::Import(view), _subscription: subscription }, cx);
        self.focus_open(window, cx);
    }

    /// The project, for tests outside the workspace (the Scrivener import's).
    #[cfg(test)]
    pub(crate) fn project(&self) -> &longhand_core::Project {
        &self.project
    }

    /// The status bar's report that isn't an error, if there is one.
    #[cfg(test)]
    pub(crate) fn info_message(&self) -> Option<String> {
        self.info.as_ref().map(|(m, _)| m.to_string())
    }

    /// The split view, if it's open.
    pub(crate) fn import_view(&self) -> Option<Entity<ImportView>> {
        match &self.pane.open.as_ref()?.doc {
            Doc::Import(view) => Some(view.clone()),
            Doc::Scene(_)
            | Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Type(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Threads(_)
            | Doc::Findings(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Manual(_)
            | Doc::Settings(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_) => None,
        }
    }

    /// Close the split view, going back to what was open before it.
    fn cancel_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let previous = self.import.take().and_then(|i| i.previous).filter(|p| self.exists(p));
        self.close_open(cx);
        match previous {
            Some(item) => self.open_item(item, true, window, cx),
            None => self.focus.focus(window, cx),
        }
        self.persist_ui_state(cx);
    }

    /// Write the split view's plan after the last chapter, commit it as one
    /// commit, and open the first new scene.
    fn import_from_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(view), Some(name)) = (self.import_view(), self.import.as_ref().map(|i| i.name.clone())) else {
            return;
        };
        let plan = view.read(cx).plan().clone();
        if plan.scene_count() == 0 {
            return self.report(format!("Nothing to import from {name}: the rules find no scenes.").into(), cx);
        }
        // The writer's own changes first, so the import is a commit of its own.
        self.commit_blocking(None, cx);
        let before: HashSet<Slug> = self.project.structure.scenes().cloned().collect();
        let result = import::apply(&mut self.project, &plan, &name);
        let first_scene = self.project.structure.scenes().find(|id| !before.contains(id)).cloned();
        self.import = None;
        self.close_open(cx);
        self.structure_changed(cx);
        match result {
            Ok(summary) => {
                self.commit_blocking(Some(summary.message.clone()), cx);
                if let Some(id) = first_scene {
                    self.open_scene(id, true, window, cx);
                }
                self.report_info(summary.message.into(), None, cx);
            }
            Err(e) => {
                // What was written before the error stays, in the binder.
                if let Some(id) = first_scene {
                    self.open_scene(id, true, window, cx);
                }
                self.report(format!("Couldn't import {name}: {e}").into(), cx);
            }
        }
    }
}
