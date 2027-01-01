//! Preview a saved manuscript query and open the records behind any result.

use std::path::PathBuf;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::dataset::{self, Column, Link, Page, Query, Scope, Source, Table};
use longhand_core::{Project, Slug};

use super::Workspace;
use crate::binder::{BinderRef, StoryView};

mod controls;
mod columns;
mod render;
mod design;
mod charts;
mod graphic;
use design::Design;

actions!(workspace, [OpenDatasets, NewView, CustomViews]);

impl Workspace {
    pub(super) fn on_datasets(&mut self, _: &OpenDatasets, window: &mut Window, cx: &mut Context<Self>) {
        self.browse(None, window, cx);
    }

    fn browse(&mut self, custom: Option<Design>, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(message) = self.save_both(cx) {
            return self.report(message.into(), cx);
        }
        let workspace = cx.entity().downgrade();
        let book = self.active_book(cx);
        let scope = if book.is_none() && self.project.manuscripts().next().is_some() {
            Scope::Project
        } else {
            Scope::CurrentBook
        };
        let browser = cx.new(|cx| {
            let mut browser = Browser {
                focus: cx.focus_handle(), columns_menu: None,
                workspace, root: self.project.root().into(), choices: Choices::default(),
                query: Query { book, scope, ..initial(Source::Scenes) }, page: first_page(),
                result: None, task: None, detail: None, custom,
            };
            if let Some(custom) = &browser.custom { browser.query = custom.active_query(); }
            browser.refresh(&self.project, cx);
            browser
        });
        self.show_browser(browser,window,cx);
    }

    fn show_browser(&mut self, browser: Entity<Browser>, window: &mut Window, cx: &mut Context<Self>) {
        self.story_doc.datasets = Some(browser.downgrade());
        let title = if browser.read(cx).custom.is_some() { "Custom view" } else { "Manuscript datasets" };
        window.open_dialog(cx, move |dialog, window, _| {
            let size = window.viewport_size();
            dialog.title(title).w((size.width - px(48.)).min(px(1120.)))
                .child(div().h(size.height * 0.68).child(browser.clone()))
        });
    }

    pub(super) fn refresh_datasets(&self, cx: &mut App) {
        if let Some(dialog) = self.story_doc.datasets.as_ref().and_then(WeakEntity::upgrade) {
            dialog.update(cx, |browser, cx| browser.refresh(&self.project, cx));
        }
    }

    fn dataset_link(&mut self, source: Source, link: &Link, window: &mut Window, cx: &mut Context<Self>) {
        let target = if let Some(scene) = &link.scene {
            BinderRef::Document(scene.clone())
        } else if source == Source::Sessions {
            BinderRef::View(StoryView::Progress)
        } else {
            let id = link.id.split('/').next().and_then(|s| Slug::new(s).ok());
            let Some(id) = id else { return };
            match source {
                Source::Sections => BinderRef::Section(id),
                Source::Codex => BinderRef::Entity(id),
                Source::Events => BinderRef::Event(id),
                Source::Knowledge => BinderRef::Fact(id),
                Source::Issues => return self.open_issue(id, true, window, cx),
                Source::Sessions => BinderRef::View(StoryView::Progress),
                Source::Scenes | Source::Mentions | Source::Reviews | Source::Threads => return,
            }
        };
        if !self.exists(&target) {
            return self.report("That source is no longer available.".into(), cx);
        }
        if let Some(scene) = &link.scene
            && link.passage.is_some()
            && (self.project.check_review_target(scene).is_err()
                || !self.project.document(scene).is_some_and(|s| link.current(s.prose())))
        {
            return self.report("The passage changed. Refresh the dataset and try again.".into(), cx);
        }
        self.leave_place(cx);
        self.open_item(target.clone(), true, window, cx);
        if let Some(range) = &link.passage
            && self.is_open(&target)
            && let Some(editor) = self.prose_editor(cx)
        {
            if !link.current(&editor.read(cx).text(cx)) {
                return self.report("The passage changed. Refresh the dataset and try again.".into(), cx);
            }
            editor.update(cx, |editor, cx| editor.select_range(range.clone(), window, cx));
        }
    }
}

fn initial(source: Source) -> Query {
    let mut query = Query { source, ..Query::default() };
    if source == Source::Scenes {
        query.columns = ["title", "chapter_title", "words", "pov", "status", "position"]
            .into_iter().map(str::to_owned).collect();
    }
    query
}

fn first_page() -> Page {
    Page { limit: 25, source_limit: 10, ..Page::default() }
}

#[derive(Default)]
struct Choices {
    sources: Vec<(String, Source, Option<Slug>)>,
    scopes: Vec<(String, Scope, Option<Slug>)>,
    columns: Vec<Column>,
}

impl Choices {
    fn from_project(project: &Project) -> Self {
        let mut choices = Self::default();
        for source in Source::ALL {
            choices.sources.push((source.label().into(), source, None));
            if source == Source::Sections {
                choices.sources.extend(project.levels().field_types().map(|l|
                    (format!("Sections · {}", l.name), source, Some(l.id.clone()))));
            }
            if source == Source::Codex {
                choices.sources.extend(project.entity_types().map(|(id, ty)|
                    (format!("Codex · {}", ty.name), source, Some(id.clone()))));
            }
        }
        if project.manuscripts().next().is_none() {
            choices.scopes.push(("Current book".into(), Scope::CurrentBook, None));
        } else {
            choices.scopes.extend(project.manuscripts().map(|s|
                (s.title.clone(), Scope::CurrentBook, Some(s.id.clone()))));
        }
        choices.scopes.push(("Project".into(), Scope::Project, None));
        choices.scopes.push(("Unplaced".into(), Scope::Unplaced, None));
        choices
    }
}

pub(super) struct Browser {
    focus: FocusHandle,
    columns_menu: Option<crate::manuscript::dropdown::Dropdown>,
    workspace: WeakEntity<Workspace>,
    root: PathBuf,
    choices: Choices,
    query: Query,
    page: Page,
    result: Option<Result<Table, String>>,
    task: Option<Task<()>>,
    detail: Option<usize>,
    custom: Option<Design>,
}

impl Browser {
    fn refresh(&mut self, project: &Project, cx: &mut Context<Self>) {
        self.choices = Choices::from_project(project);
        if self.custom.is_some() {
            self.choices.columns = dataset::describe(project,self.query.source,self.query.level.as_ref(),self.query.entry_type.as_ref())
                .map(|d| d.columns).unwrap_or_default();
            return self.preview(cx);
        }
        self.changed(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.page = first_page();
        self.detail = None;
        self.run(cx);
    }

    fn run(&mut self, cx: &mut Context<Self>) {
        if self.custom.is_some() { return self.preview(cx); }
        self.result = None;
        let page = self.page.clone();
        let q = self.query.clone();
        let root = self.root.clone();
        let job = cx.background_spawn(async move { dataset::preview_saved(&root, &q, &page) });
        // Replacing the task discards a result made obsolete by a new request or disk change.
        self.task = Some(cx.spawn(async move |this, cx| {
            let (columns, result) = job.await;
            this.update(cx, |this, cx| {
                this.choices.columns = columns;
                if let Ok(table) = &result {
                    this.page.revision = Some(table.revision.clone());
                }
                this.result = Some(result);
                cx.notify();
            }).ok(); // preview was closed
        }));
        cx.notify();
    }

    fn follow(&self, link: &Link, window: &mut Window, cx: &mut Context<Self>) {
        window.close_dialog(cx);
        let browser = cx.entity();
        self.workspace.update(cx, |ws, cx| {
            ws.dataset_link(self.query.source,link,window,cx);
            if self.custom.is_some() { ws.remember_browser(browser); }
        }).ok(); // closed
    }
}

#[cfg(test)]
mod tests;
