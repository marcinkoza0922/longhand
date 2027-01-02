//! A research document in either pane. Read image data on a
//! worker, and check snapshot coverage separately so changes to the limits,
//! ignore rules or book settings don't require decoding the image again.

use gpui_kit::prelude::FluentBuilder as _;
use longhand_core::items::{ItemPath, records::Index};
use longhand_core::research::visual::{self, Album, Camera, Detail, Kind, Spot};
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;
mod actions;
mod document;
mod search;
mod epub;
mod controls;
mod observations;
mod notes;
mod pdf;
mod player;
mod picture;
use picture::Picture;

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
    entry: Entry,
    size: String,
    image: Option<Picture>,
    player: Option<player::Player>,
    recording_slot: Arc<std::sync::Mutex<()>>,
    pdf: Option<pdf::Reader>,
    epub: Option<epub::Reader>,
    identity: Option<Uuid>,
    notes: Result<String, String>,
    show_details: bool,
    album: Result<Album, String>,
    camera: Camera,
    viewport: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    drag: Option<Point<Pixels>>,
    tool: Option<Kind>,
    start: Option<Spot>,
    selected: Option<Uuid>,
    arrival: crate::arrival::Arrival<Uuid>,
    pending_detail: Option<Uuid>,
    hidden: bool,
    pub(in crate::workspace) fullscreen: bool,
    restore_window: bool,
    location: Option<PathBuf>,
    cancel: Arc<std::sync::atomic::AtomicBool>,
    cover: String,
    coverage: String,
    checking: Option<Task<()>>,
    preview: Option<Task<()>>,
    matches: search::Matches,
    document: Option<Result<document::Preview, String>>,
    linked: Option<Uuid>,
}

impl Workspace {
    pub(in crate::workspace) fn open_research(
        &mut self,
        path: String,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_research(path, focus, focus, window, cx);
    }

    pub(in crate::workspace) fn select_research(
        &mut self,
        path: String,
        focus: bool,
        load: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(page) = longhand_core::note::NotePath::page_path(&path)
            .filter(|p| self.project.note(p).is_some())
        {
            return self.open_note(page, focus, window, cx);
        }
        let target = BinderRef::Research(path.clone());
        if !self.show_open(&target, window, cx) {
            let Some(entry @ Entry::File { .. }) = self
                .project
                .research()
                .get(&path)
                .or_else(|| self.project.note_files().get(&path))
            else {
                return;
            };
            let entry = entry.clone();
            let again = path.clone();
            if !self.may_open(
                move |ws, window, cx| ws.select_research(again, focus, load, window, cx),
                window,
                cx,
            ) {
                return;
            }
            let workspace = cx.entity().downgrade();
            let view = cx.new(|cx| ResearchView::new(self, workspace, path, entry, cx));
            let subscription = cx.observe(&view, |_, _, _| {});
            self.set_open(
                OpenDoc {
                    target,
                    doc: Doc::Research(view),
                    _subscription: subscription,
                },
                cx,
            );
        }
        if load && let Some(Doc::Research(v)) = self.pane.open.as_ref().map(|o| &o.doc) {
            v.update(cx, |v,cx| v.load_recording(false,cx));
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
    fn compact_header(&self) -> bool {
        // The PDF reader also renders its pages as pictures.
        self.player.is_some() || (self.image.is_some() && self.pdf.is_none())
    }

    pub(in crate::workspace) fn file_changed(&self, ws: &Workspace) -> bool {
        ws.project
            .research()
            .get(&self.path)
            .or_else(|| ws.project.note_files().get(&self.path))
            != Some(&self.entry)
    }

    #[cfg(test)]
    pub(in crate::workspace) fn details(&self) -> (&str, &str, &str) {
        (&self.size, &self.cover, &self.coverage)
    }

    fn new(
        ws: &Workspace,
        workspace: WeakEntity<Workspace>,
        path: String,
        entry: Entry,
        cx: &mut Context<Self>,
    ) -> Self {
        let root = ws.project.root().to_owned();
        let bytes = match entry {
            Entry::File { bytes, .. } => bytes,
            Entry::Folder => 0,
        };
        let index = Index::read(&root).unwrap_or_default();
        let identity = ItemPath::parse(&path).and_then(|p| index.find(&p));
        let linked = identity.filter(|id| {
            index
                .record(*id)
                .is_some_and(|r| r.storage == Some(longhand_core::items::records::Storage::Linked))
        });
        let player = player::Player::new(&path, identity, &index, &root);
        let location = if player.is_some() {
            if let Some(id) = linked {
                longhand_core::items::links::recorded_location(&root, id).ok()
            } else if identity.and_then(|id| index.record(id)).is_some_and(|r| r.missing) {
                None
            } else {
                Some(root.join(&path))
            }
        } else {
            longhand_core::items::links::source(&root, &path).ok()
        };
        let size = match &location {
            None => "File unavailable".into(),
            Some(_) if player.is_some() && linked.is_some() => String::new(),
            Some(_) if player.is_some() => size_label(bytes),
            Some(file) => size_label(file.metadata().map_or(bytes, |meta| meta.len())),
        };
        let album = identity
            .map(|id| Album::read(&index, id))
            .transpose()
            .map(Option::unwrap_or_default)
            .map_err(|e| e.to_string());
        let camera = ws
            .view_states
            .get(&state_key(identity, &path))
            .and_then(|t| Camera::deserialize(t.clone()).ok())
            .filter(|c| c.valid())
            .unwrap_or_default();
        cx.on_release(|v, cx| { v.release_picture(cx); v.release_video(cx); v.release_epub(cx); }).detach();
        let mut view = Self {
            focus: cx.focus_handle().tab_stop(true),
            workspace,
            root: root.clone(),
            path: path.clone(),
            entry,
            identity,
            notes: identity.map(|id| index.file_notes(id)).transpose()
                .map(Option::unwrap_or_default).map_err(|e| e.to_string()),
            show_details: false,
            album,
            camera,
            viewport: Default::default(),
            drag: None,
            tool: None,
            start: None,
            selected: None,
            arrival: Default::default(),
            pending_detail: None,
            hidden: false,
            fullscreen: false,
            restore_window: false,
            location,
            cancel: Default::default(),
            size,
            image: None,
            pdf: None,
            epub: None,
            player,
            recording_slot: ws.pane.recording_slot.clone(),
            cover: String::new(),
            coverage: "Checking snapshot coverage…".into(),
            checking: None,
            preview: None,
            matches: search::Matches::default(),
            document: None,
            linked,
        };
        view.check(ws, cx);
        if research::is_image(std::path::Path::new(&path)) {
            view.load_picture(cx);
        } else if path.to_ascii_lowercase().ends_with(".pdf") && view.location.is_some() {
            view.open_pdf(ws, cx);
        } else if path.to_ascii_lowercase().ends_with(".epub") && view.location.is_some() {
            view.open_epub(ws, cx);
        } else if super::documents::rich(std::path::Path::new(&path)) {
            view.load_document(cx);
        }
        view
    }

    fn check(&mut self, ws: &Workspace, cx: &mut Context<Self>) {
        let manifest = &ws.project.manifest;
        let matches = |cover: Option<&str>| {
            cover.is_some_and(|p| self.root.join(p.trim()) == self.root.join(&self.path))
        };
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
                    Ok(Inclusion::Excluded) => {
                        "Excluded from history. A new snapshot will omit this file."
                    }
                    Ok(Inclusion::HeldBack(HoldReason::FileTooLarge)) => {
                        "Held back by the file size limit. Snapshots omit it. See Large files…"
                    }
                    Ok(Inclusion::HeldBack(HoldReason::BinariesTooLarge)) => {
                        "Held back by the total size limit. Snapshots omit it. See Large files…"
                    }
                    Err(_) => "Snapshot coverage unavailable.",
                }
                .into();
                cx.notify();
            })
            .ok(); // The document may have closed.
        }));
    }
}

impl Render for ResearchView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        if self.fullscreen {
            return v_flex()
                .size_full()
                .p_2()
                .gap_2()
                .track_focus(&self.focus)
                .when(self.pdf.is_some(), |el| self.search_actions(el, cx))
                .on_key_down(cx.listener(Self::key))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("exit-image")
                                .small()
                                .label("Exit fullscreen")
                                .on_click(
                                    cx.listener(|v, _, window, cx| v.toggle_fullscreen(window, cx)),
                                ),
                        )
                        .when(self.image.is_some(), |el| {
                            el.child(self.controls(window, cx))
                        }),
                )
                .when(self.image.is_some(), |el| el.child(self.surface(cx)))
                .children(self.caption(cx));
        }
        let name = self
            .path
            .rsplit('/')
            .next()
            .unwrap_or(&self.path)
            .to_owned();
        let repair = self.workspace.clone();
        let copy = self.workspace.clone();
        let folder = self.workspace.clone();
        let extension = name.rsplit_once('.').map_or("File".into(), |(_, ext)| ext.to_uppercase());
        let document = super::documents::rich(std::path::Path::new(&self.path));
        let reader = self.pdf.is_some() || self.epub.is_some();
        let preview = document || self.image.is_some() || self.player.is_some() || reader;
        let compact = self.compact_header();
        let metadata = if compact {
            let summary = if self.size.is_empty() {
                extension
            } else {
                format!("{extension} · {}", self.size)
            };
            h_flex()
                .flex_wrap()
                .gap_x_4()
                .gap_y_1()
                .text_sm()
                .child(div().child(summary))
                .child(div().min_w_0().child(self.path.clone()))
        } else {
            v_flex()
                .gap_2()
                .child(crate::page::source_field("Format", extension))
                .child(crate::page::source_field("Location", self.path.clone()))
        };
        let details = v_flex()
            .id("file-details")
            .overflow_y_scroll()
            .w_full()
            .when(compact, |el| el.gap_1())
            .when(!compact, |el| el.gap_2().px_4().py_2())
            .max_h(relative(if preview { 0.45 } else { 1.0 }))
            .when(!preview, |el| {
                el.child(crate::page::source_title(super::file_icon(&self.path), name.clone(), cx))
            })
            .child(self.file_actions(preview, name, cx))
            .when(document, |el| el.child(self.document_controls(cx)));
        let metadata = metadata
            .children(
                self.location
                    .as_ref()
                    .filter(|source| !source.starts_with(&self.root))
                    .map(|source| {
                        div()
                            .text_sm()
                            .child(format!("Linked · {}", source.display()))
                    }),
            )
            .when(!compact && !self.size.is_empty(), |el| el.child(crate::page::source_field("Size", self.size.clone())))
            .children(self.linked.map(|id| {
                if self.location.is_none() {
                    Button::new("locate-link")
                        .label("Locate…")
                        .on_click(move |_, window, cx| {
                            repair
                                .update(cx, |ws, cx| ws.locate_attachment(id, window, cx))
                                .ok();
                        })
                } else {
                    Button::new("copy-link")
                        .label("Copy into project…")
                        .on_click(move |_, window, cx| {
                            copy.update(cx, |ws, cx| ws.copy_link_into_project(id, window, cx))
                                .ok();
                        })
                }
            }))
            .children(self.linked.filter(|_| self.location.is_none()).map(|id| {
                Button::new("locate-folder")
                    .label("Locate folder…")
                    .on_click(move |_, window, cx| {
                        folder
                            .update(cx, |ws, cx| ws.locate_folder(id, window, cx))
                            .ok();
                    })
            }))
            .children((!self.cover.is_empty()).then(|| div().text_sm().child(self.cover.clone())))
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(self.coverage.clone()),
            );
        let details = details
            .child(metadata.flex_shrink_0())
            .children(self.notes_section(cx));
        if !preview {
            return crate::page::source_desk(cx)
                .debug_selector(|| "research-view".into())
                .track_focus(&self.focus)
                .child(crate::page::source_card(cx).child(details).children(self.caption(cx)));
        }
        v_flex()
            .size_full()
            .p_2()
            .gap_2()
            .relative()
            .debug_selector(|| "research-view".into())
            .track_focus(&self.focus)
            .when(reader || document, |el| self.search_actions(el, cx))
            .when(reader, |el| el.child(
                h_flex().child(Button::new("toggle-file-details").small().ghost()
                    .debug_selector(|| "toggle-file-details".into())
                    .label(if self.show_details { "Hide details" } else { "File details and notes" })
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.show_details = !view.show_details;
                        cx.notify();
                    })))))
            .when(!reader || self.show_details, |el| el.child(details))
            .when(self.epub.is_some(), |el| {
                el.on_key_down(cx.listener(Self::epub_key)).child(self.epub_body(cx))
            })
            .when(document, |el| el.child(self.document_body(cx)))
            .when(self.player.is_some(), |el| el.on_key_down(cx.listener(Self::player_key)).child(self.player_surface(window, cx)))
            .when(self.pdf.is_some(), |el| {
                el.on_key_down(cx.listener(Self::key))
                    .child(self.pdf_controls(cx))
            })
            .when(self.image.is_some() && self.pdf.is_none(), |el| {
                el.on_key_down(cx.listener(Self::key))
                    .child(self.controls(window, cx))
                    .child(self.surface(cx))
            })
            .when(self.pdf.is_some() && self.image.is_some(), |el| {
                el.child(self.surface(cx))
            })
            .children(self.caption(cx))
    }
}

use serde::Deserialize as _;
fn state_key(id: Option<Uuid>, path: &str) -> String {
    format!(
        "picture-{}",
        id.map_or_else(|| path.to_owned(), |id| id.to_string())
    )
}
impl ResearchView {
    pub(in crate::workspace) fn remember(
        &self,
        states: &mut std::collections::BTreeMap<String, toml::Table>,
    ) {
        self.remember_player(states);
        self.remember_epub(states);
        if self.pdf.is_some() {
            return self.remember_pdf(states);
        }
        if self.image.is_some()
            && let Ok(table) = toml::Table::try_from(self.camera)
        {
            states.insert(state_key(self.identity, &self.path), table);
        }
    }
}
