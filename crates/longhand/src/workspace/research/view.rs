//! A read-only research document in either pane. Read image data on a
//! worker, and check snapshot coverage separately so changes to the limits,
//! ignore rules or book settings don't require decoding the image again.

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::research::{self, Entry};
use longhand_core::vcs::{HoldReason, Inclusion};

use super::super::{Doc, OpenDoc, Workspace};
use crate::binder::BinderRef;
use crate::research_dialog::size_label;

pub(in crate::workspace) struct ResearchView {
    pub(in crate::workspace) focus: FocusHandle,
    workspace: WeakEntity<Workspace>,
    root: PathBuf,
    path: String,
    size: String,
    image: Option<Arc<Image>>,
    cover: String,
    coverage: String,
    checking: Option<Task<()>>,
    preview: Option<Task<()>>,
    linked: Option<uuid::Uuid>,
}

impl Workspace {
    pub(in crate::workspace) fn open_research(
        &mut self, path: String, focus: bool, window: &mut Window, cx: &mut Context<Self>,
    ) {
        if let Some(page) = longhand_core::note::NotePath::page_path(&path).filter(|p| self.project.note(p).is_some()) {
            return self.open_note(page, focus, window, cx);
        }
        let target = BinderRef::Research(path.clone());
        if !self.show_open(&target, window, cx) {
            let Some(Entry::File { bytes, .. }) = self.project.research().get(&path).or_else(|| self.project.note_files().get(&path)) else { return };
            let bytes = *bytes;
            let again = path.clone();
            if !self.may_open(move |ws, window, cx| ws.open_research(again, focus, window, cx), window, cx) {
                return;
            }
            let workspace = cx.entity().downgrade();
            let view = cx.new(|cx| ResearchView::new(self, workspace, path, bytes, cx));
            let subscription = cx.observe(&view, |_, _, _| {});
            self.set_open(OpenDoc { target, doc: Doc::Research(view), _subscription: subscription }, cx);
        }
        if focus {
            self.focus_open(window, cx);
        }
    }

    pub(in crate::workspace) fn refresh_research_status(&self, cx: &mut Context<Self>) {
        for pane in self.panes() {
            if let Some(Doc::Research(view)) = pane.open.as_ref().map(|open| &open.doc) {
                view.update(cx, |view, cx| view.check(self, cx));
            }
        }
    }
}

impl ResearchView {
    #[cfg(test)]
    pub(in crate::workspace) fn details(&self) -> (&str, &str, &str) {
        (&self.size, &self.cover, &self.coverage)
    }

    fn new(ws: &Workspace, workspace: WeakEntity<Workspace>, path: String, bytes: u64, cx: &mut Context<Self>) -> Self {
        let root = ws.project.root().to_owned();
        let source = longhand_core::items::links::source(&root, &path);
        let size = match &source {
            Ok(file) => size_label(file.metadata().map_or(bytes, |meta| meta.len())),
            Err(_) => "File unavailable".into(),
        };
        let linked = longhand_core::items::records::Index::read(&root).ok().and_then(|index| {
            let id = index.find(&longhand_core::items::ItemPath::parse(&path)?)?;
            (index.record(id)?.storage == Some(longhand_core::items::records::Storage::Linked)).then_some(id)
        });
        let mut view = Self {
            focus: cx.focus_handle(), workspace, root: root.clone(), path: path.clone(),
            size, image: None, cover: String::new(),
            coverage: "Checking snapshot coverage…".into(), checking: None, preview: None, linked,
        };
        view.check(ws, cx);
        if research::is_image(std::path::Path::new(&path)) {
            let task = cx.background_spawn(async move {
                let file = longhand_core::items::links::source(&root, &path)?;
                research::preview(&file)
            });
            view.preview = Some(cx.spawn(async move |this, cx| {
                let result = task.await;
                this.update(cx, |view, cx| {
                    match result {
                        Ok((width, height, png)) => {
                            view.size = format!("{width} × {height} px   ·   {}", view.size);
                            view.image = Some(Arc::new(Image::from_bytes(ImageFormat::Png, png)));
                        }
                        Err(_) => view.size.push_str("   ·   Preview unavailable"),
                    }
                    cx.notify();
                }).ok(); // The writer may have moved on.
            }));
        }
        view
    }

    fn check(&mut self, ws: &Workspace, cx: &mut Context<Self>) {
        let manifest = &ws.project.manifest;
        let matches = |cover: Option<&str>| cover.is_some_and(|p| self.root.join(p.trim()) == self.root.join(&self.path));
        let mut covers = Vec::new();
        if matches(manifest.export.cover.as_deref()) {
            covers.push("Project cover".to_owned());
        }
        for (book, settings) in &manifest.manuscript.books {
            if matches(settings.cover.as_deref()) {
                covers.push(format!("Cover for {book}"));
            }
        }
        self.cover = covers.join("   ·   ");
        let Some(vcs) = ws.vcs.clone() else {
            self.coverage = "Snapshot coverage unavailable.".into();
            return;
        };
        let (path, limits) = (self.path.clone(), manifest.versioning.clone());
        let task = cx.background_spawn(async move {
            let vcs = vcs.lock().unwrap_or_else(|e| e.into_inner());
            vcs.inclusion(&path, &limits)
        });
        self.checking = Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |view, cx| {
                view.coverage = match result {
                    Ok(Inclusion::Included) => "A new snapshot can recover this file.",
                    Ok(Inclusion::Excluded) => "Excluded from history. A new snapshot will omit this file.",
                    Ok(Inclusion::HeldBack(HoldReason::FileTooLarge)) =>
                        "Held back by the file size limit. Snapshots omit it. See Large files…",
                    Ok(Inclusion::HeldBack(HoldReason::BinariesTooLarge)) =>
                        "Held back by the total size limit. Snapshots omit it. See Large files…",
                    Err(_) => "Snapshot coverage unavailable.",
                }.into();
                cx.notify();
            }).ok(); // The document may have closed.
        }));
    }
}

impl Render for ResearchView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let name = self.path.rsplit('/').next().unwrap_or(&self.path).to_owned();
        let (root, path) = (self.root.clone(), self.path.clone());
        let (workspace, remove_path) = (self.workspace.clone(), self.path.clone());
        let repair = self.workspace.clone();
        let copy = self.workspace.clone();
        let folder = self.workspace.clone();
        v_flex()
            .size_full().p_5().gap_2()
            .debug_selector(|| "research-view".into())
            .track_focus(&self.focus)
            .child(h_flex().gap_2()
                .child(div().min_w_0().flex_1().font_semibold().truncate().child(name))
                .child(Button::new("remove-research").small().ghost().label(if self.linked.is_some() { "Remove link" } else { "Remove" }).on_click(move |_, window, cx| {
                    workspace.update(cx, |ws, cx| ws.ask_to_remove_research(remove_path.clone(), false, window, cx)).ok();
                }))
                .child(Button::new("show-in-folder").small().label("Show in folder").on_click(move |_, _, cx| {
                    if let Ok(file) = longhand_core::items::links::source(&root, &path) {
                        cx.reveal_path(&file);
                    }
                })))
            .child(div().text_sm().text_color(muted).child(self.path.clone()))
            .children(longhand_core::items::links::source(&self.root, &self.path).ok()
                .filter(|source| !source.starts_with(&self.root))
                .map(|source| div().text_sm().child(format!("Linked · {}", source.display()))))
            .child(div().text_sm().child(self.size.clone()))
            .children(self.linked.map(|id| {
                if longhand_core::items::links::resolve(&self.root, id).is_err() {
                    Button::new("locate-link").label("Locate…").on_click(move |_, window, cx| {
                        repair.update(cx, |ws, cx| ws.locate_attachment(id, window, cx)).ok();
                    })
                } else {
                    Button::new("copy-link").label("Copy into project…").on_click(move |_, window, cx| {
                        copy.update(cx, |ws, cx| ws.copy_link_into_project(id, window, cx)).ok();
                    })
                }
            }))
            .children(self.linked.filter(|id| longhand_core::items::links::resolve(&self.root,*id).is_err()).map(|id| {
                Button::new("locate-folder").label("Locate folder…").on_click(move |_, window, cx| {
                    folder.update(cx, |ws, cx| ws.locate_folder(id,window,cx)).ok();
                })
            }))
            .children((!self.cover.is_empty()).then(|| div().text_sm().child(self.cover.clone())))
            .child(div().text_sm().text_color(muted).child(self.coverage.clone()))
            .children(self.image.clone().map(|image| {
                div().flex_1().min_h_0().w_full().pt_2()
                    .debug_selector(|| "research-image".into())
                    .child(img(image).size_full().object_fit(ObjectFit::Contain))
            }))
    }
}
