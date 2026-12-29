//! A research document in either pane. Read image data on a
//! worker, and check snapshot coverage separately so changes to the limits,
//! ignore rules or book settings don't require decoding the image again.

use gpui_kit::prelude::FluentBuilder as _;
use longhand_core::items::{ItemPath, records::Index};
use longhand_core::research::visual::{self, Album, Camera, Detail, Kind, Spot};
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;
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
                move |ws, window, cx| ws.open_research(again, focus, window, cx),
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
        if focus {
            if let Some(Doc::Research(v)) = self.pane.open.as_ref().map(|o| &o.doc) { v.update(cx, |v,cx| v.load_recording(false,cx)); }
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
        cx.on_release(|v, cx| { v.release_picture(cx); v.release_video(cx); }).detach();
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
            pending_detail: None,
            hidden: false,
            fullscreen: false,
            restore_window: false,
            location,
            cancel: Default::default(),
            size,
            image: None,
            pdf: None,
            player,
            recording_slot: ws.pane.recording_slot.clone(),
            cover: String::new(),
            coverage: "Checking snapshot coverage…".into(),
            checking: None,
            preview: None,
            linked,
        };
        view.check(ws, cx);
        if research::is_image(std::path::Path::new(&path)) {
            view.load_picture(cx);
        } else if path.to_ascii_lowercase().ends_with(".pdf") && view.location.is_some() {
            view.open_pdf(ws, cx);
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
        let (root, path) = (self.root.clone(), self.path.clone());
        let (workspace, remove_path) = (self.workspace.clone(), self.path.clone());
        let repair = self.workspace.clone();
        let copy = self.workspace.clone();
        let folder = self.workspace.clone();
        let extension = name.rsplit_once('.').map_or("File".into(), |(_, ext)| ext.to_uppercase());
        let preview = self.image.is_some() || self.player.is_some() || self.pdf.is_some();
        let width = px(760.);
        let details = v_flex()
            .id("file-details")
            .when(!preview, |el| el.max_w(width))
            .overflow_y_scroll()
            .w_full()
            .gap_2()
            .px_4()
            .py_2()
            .max_h(relative(if preview { 0.45 } else { 1.0 }))
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .font_semibold()
                            .truncate()
                            .text_lg().child(name),
                    )
                    .child(
                        Button::new("remove-research")
                            .small()
                            .ghost()
                            .label(if self.linked.is_some() {
                                "Remove link"
                            } else {
                                "Remove"
                            })
                            .on_click(move |_, window, cx| {
                                workspace
                                    .update(cx, |ws, cx| {
                                        ws.ask_to_remove_research(
                                            remove_path.clone(),
                                            false,
                                            window,
                                            cx,
                                        )
                                    })
                                    .ok();
                            }),
                    )
                    .child(
                        Button::new("show-in-folder")
                            .small()
                            .label("Show in folder")
                            .on_click(move |_, _, cx| {
                                let (root, path) = (root.clone(), path.clone());
                                let task = cx.background_spawn(async move {
                                    longhand_core::items::links::source(&root, &path)
                                });
                                cx.spawn(async move |cx| {
                                    if let Ok(file) = task.await {
                                        cx.update(|cx| cx.reveal_path(&file));
                                    }
                                }).detach();
                            }),
                    ),
            )
            .child(crate::page::source_field("Format", extension))
            .child(crate::page::source_field("Location", self.path.clone()))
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
            .when(!self.size.is_empty(), |el| el.child(crate::page::source_field("Size", self.size.clone())))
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
            )
            .child(self.notes_section(cx));
        v_flex()
            .size_full()
            .p_2()
            .gap_2()
            .relative()
            .when(!preview, |el| el.items_center().child(crate::page::backdrop(width, cx)))
            .debug_selector(|| "research-view".into())
            .track_focus(&self.focus)
            .when(self.pdf.is_some(), |el| el.child(
                h_flex().child(Button::new("toggle-file-details").small().ghost()
                    .label(if self.show_details { "Hide details" } else { "File details and notes" })
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.show_details = !view.show_details;
                        cx.notify();
                    })))))
            .when(self.pdf.is_none() || self.show_details, |el| el.child(details))
            .when(self.player.is_some(), |el| el.on_key_down(cx.listener(Self::player_key)).child(self.player_surface(cx)))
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
