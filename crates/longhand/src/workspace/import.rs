//! Import document… in the workspace
//! (`docs/design/import-export/import.md`, "DOCX, ODT or Markdown"): ask for the
//! file, read it off the UI thread, open the split view (`crate::import::view`)
//! in the editor area, and on Import write its plan into the project as
//! one commit.

use std::collections::HashSet;
use std::path::PathBuf;

use gpui_kit::*;
use longhand_core::{Slug, import};
mod destination;
use crate::import::view::Source;
pub(super) use destination::{Destination, Position, Scope};

use super::{Doc, OpenDoc, Workspace};
use crate::binder::BinderRef;
use crate::import::view::{ImportView, ImportViewEvent};
use crate::import::{ImportManuscript, ManuscriptKind, file_name, read_manuscript};

/// Show the binder's section names, keeping user-chosen folder names intact.
pub(super) fn folder_label(path: &str) -> String {
    path.split('/')
        .enumerate()
        .map(|part| match part {
            (0, "notes") => "Notes",
            (0, "research") => "Research",
            (_, name) => name,
        })
        .collect::<Vec<_>>()
        .join(" › ")
}

/// The manuscript in the split view.
pub(super) struct ImportSession {
    /// Its file name, "Draft.docx": the commit message and the view's title.
    pub name: String,
    destination: Position,
    /// What was open before the view, to go back to on Cancel.
    pub previous: Option<BinderRef>,
}

impl Workspace {
    pub(super) fn on_import_manuscript(&mut self, _: &ImportManuscript, window: &mut Window, cx: &mut Context<Self>) {
        self.focused_location(Scope::All, window, cx, |_, target, window, cx| {
            let files = cx.prompt_for_paths(PathPromptOptions {
                directory: None,
                files: true,
                directories: false,
                multiple: true,
                prompt: Some("Import document".into()),
            });
            cx.spawn_in(window, async move |this, cx| {
                let result = files.await;
                this.update_in(cx, |ws, window, cx| match result {
                    Ok(Ok(Some(paths))) => match target {
                        Destination::Manuscript(pos) => ws.read_import(paths, pos, window, cx),
                        Destination::Files(folder) => {
                            if let Some(p) = paths.iter().find(|p| ManuscriptKind::of(p).is_none()) {
                                return ws.report(format!("Use Import › Files… to add {}.", file_name(p)).into(), cx);
                            }
                            ws.offer_import(folder, paths, None, window, cx);
                        }
                    },
                    Ok(Err(e)) => ws.report(format!("Couldn't open the file chooser. {e}").into(), cx),
                    _ => {}
                })
                .ok();
            })
            .detach();
        });
    }

    /// Read the manuscript at `path` on a background thread, then open the
    /// split view on it.
    pub(crate) fn import_manuscript_from(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.with_destination(window, cx, move |ws, destination, window, cx| {
            ws.read_import(vec![path], Position::end(destination), window, cx);
        });
    }

    pub(super) fn read_import(
        &mut self,
        paths: Vec<PathBuf>,
        destination: Position,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = match paths.as_slice() {
            [] => return,
            [one] => file_name(one),
            many => format!("{} files", many.len()),
        };
        self.report_info(format!("Reading {name}…").into(), None, cx);
        let task = cx.background_spawn(async move {
            paths
                .into_iter()
                .map(|path| Source {
                    name: file_name(&path),
                    result: read_manuscript(&path),
                })
                .collect::<Vec<_>>()
        });
        cx.spawn_in(window, async move |this, cx| {
            let files = task.await;
            this.update_in(cx, |ws, window, cx| {
                ws.info = None;
                if let [Source { result: Err(e), .. }] = files.as_slice() {
                    return ws.report(format!("Couldn't read {name}: {e}").into(), cx);
                }
                ws.open_import_view(name, files, destination, window, cx);
            })
            .ok();
        })
        .detach();
    }

    fn open_import_view(
        &mut self,
        name: String,
        files: Vec<Source>,
        destination: Position,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(title) = destination.description(self) else {
            return self.pick_location(
                Scope::Manuscript,
                "Choose a new position",
                window,
                cx,
                move |ws, dest, w, cx| {
                    if let Destination::Manuscript(pos) = dest {
                        ws.open_import_view(name, files, pos, w, cx);
                    }
                },
            );
        };
        // One manuscript at a time.
        self.show_open(&BinderRef::Import, window, cx);
        if !self.save_to_leave(cx) {
            let this = cx.entity().downgrade();
            let then = move |window: &mut Window, cx: &mut App| {
                this.update(cx, |this, cx| {
                    this.open_import_view(name, files, destination, window, cx)
                })
                .ok();
            };
            return self.ask_to_leave(then, window, cx);
        }
        let previous = match (&self.pane.open, self.import.take()) {
            // Another manuscript replaces the one in the view.
            (Some(open), Some(import)) if open.target == BinderRef::Import => import.previous,
            (open, _) => open.as_ref().map(|open| open.target.clone()),
        };
        let levels = self.project.levels().clone();
        let chapters = destination.chapters(self);
        let view = cx.new(|cx| {
            let mut view = ImportView::from_sources(name.clone(), files, Some(levels), chapters, window, cx);
            view.destination = Some(title);
            view
        });
        let subscription = cx.subscribe_in(&view, window, |this, _, event, window, cx| match event {
            ImportViewEvent::Import => this.import_from_view(window, cx),
            ImportViewEvent::Cancel => this.cancel_import(window, cx),
        });
        self.import = Some(ImportSession {
            name,
            previous,
            destination,
        });
        self.set_open(
            OpenDoc {
                target: BinderRef::Import,
                doc: Doc::Import(view),
                _subscription: subscription,
            },
            cx,
        );
        self.focus_open(window, cx);
    }

    /// The saved project, for previews outside the workspace.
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
            Doc::Document(_)
            | Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Issues(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_)
            | Doc::Manual(_)
            | Doc::History(_)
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

    /// Write the preview at the confirmed position, commit it as one
    /// commit, and open the first new document.
    fn import_from_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(view), Some(session)) = (self.import_view(), self.import.as_ref()) else {
            return;
        };
        let destination = &session.destination;
        if !view.read(cx).ready() {
            return;
        }
        if destination
            .description(self)
            .is_none_or(|desc| Some(desc) != view.read(cx).destination)
        {
            return self.pick_location(
                Scope::Manuscript,
                "Destination changed. Choose a new position",
                window,
                cx,
                move |ws, target, _, cx| {
                    if let Destination::Manuscript(pos) = target
                        && let Some(label) = pos.description(ws)
                        && let Some(session) = &mut ws.import
                    {
                        session.destination = pos;
                        view.update(cx, |v, cx| {
                            v.destination = Some(label);
                            cx.notify();
                        });
                    }
                },
            );
        }
        let parent = destination.parent.clone();
        let index = destination.index(self);
        let name = view.read(cx).source_name();
        let plan = view.read(cx).plan().clone();
        // The writer's own changes first, so the import is a commit of its own.
        self.commit_blocking(None, cx);
        let before: HashSet<Slug> = self.project.structure.documents().cloned().collect();
        let result = import::apply_at(&mut self.project, &plan, &name, parent.as_ref(), index);
        let first_scene = self.project.structure.documents().find(|id| !before.contains(id)).cloned();
        self.import = None;
        self.close_open(cx);
        self.structure_changed(cx);
        match result {
            Ok(summary) => {
                self.commit_blocking(Some(summary.message.clone()), cx);
                if let Some(id) = first_scene {
                    self.open_document(id, true, window, cx);
                }
                self.report_info(summary.message.into(), None, cx);
            }
            Err(e) => {
                // What was written before the error stays, in the binder.
                if let Some(id) = first_scene {
                    self.open_document(id, true, window, cx);
                }
                self.report(format!("Couldn't import {name}: {e}").into(), cx);
            }
        }
    }
}
