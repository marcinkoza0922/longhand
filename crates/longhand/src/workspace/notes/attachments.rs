//! Attachment commands and the page inspector.

use super::*;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use longhand_core::items::{ItemPath, links, records::Index};

pub(in crate::workspace) struct PageFiles {
    page: NotePath,
    files: Vec<(uuid::Uuid, Option<String>, Option<std::path::PathBuf>, bool)>,
}

impl Workspace {
    // Resolve file records when pages or the project change, outside the render path.
    pub(in crate::workspace) fn refresh_page_files(&mut self) {
        self.panels.page_files = self.panes().filter_map(|pane| {
            let page = pane.open.as_ref()?.note_path()?;
            let index = Index::read(self.root()).ok()?;
            let ids = index.record(index.find(&ItemPath::from_note(page)?)?)?.attachments.clone();
            let files = ids.into_iter().map(|id| {
                let record = index.record(id);
                let path = record.map(|r| r.path.project_path());
                let source = path.as_ref().and_then(|path| links::source(self.root(), path).ok());
                let linked = record.is_some_and(|r| r.storage == Some(longhand_core::items::records::Storage::Linked));
                (id, path, source, linked)
            }).collect();
            Some(PageFiles { page: page.clone(), files })
        }).collect();
    }

    fn page_files(&self, page: &NotePath) -> Option<&PageFiles> {
        self.panels.page_files.iter().find(|files| &files.page == page && !files.files.is_empty())
    }

    pub(in crate::workspace) fn page_menu(&self, page: &NotePath, cx: &Context<Self>) -> impl IntoElement {
        let workspace = cx.weak_entity();
        let target = page.clone();
        use gpui_kit::assets::IconName;
        use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
        let focus = self.focus.clone();
        let root = self.root().to_owned();
        let path = page.to_project();
        let attachments = self.page_files(page).is_some();
        Button::new("page-more").ghost().xsmall().icon(IconName::Ellipsis)
            .debug_selector(|| "page-more".into())
            .tooltip("More").accessibility_label("More")
            .dropdown_menu(move |menu, _, cx| {
                let mut menu = menu.action_context(focus.clone());
                let size = root.join(&path).metadata().map_or(0, |meta| meta.len());
                if let Some(origin) = workspace.upgrade().and_then(|ws| {
                    let ws = ws.read(cx);
                    (ws.open_note_path() == Some(&target)).then(|| ws.source_origin(cx, workspace.clone()))?
                }) {
                    for (label, open) in [("Open in browser…", true), ("Copy web address", false)] {
                        let origin = origin.clone();
                        menu = menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
                            origin.run_source(open, window, cx);
                        }));
                    }
                    let capture = origin.clone();
                    menu = menu.item(PopupMenuItem::new("Add excerpt…").on_click(move |_, window, cx| {
                        capture.capture(window, cx);
                    }));
                    if origin.has_excerpts() {
                        let saved = origin.clone();
                        menu = menu.item(PopupMenuItem::new("Show excerpts").on_click(move |_, window, cx| {
                            saved.show_excerpts(window, cx);
                        }));
                    }
                    menu = menu.item(PopupMenuItem::new("Edit source…").on_click(move |_, window, cx| {
                        origin.edit(window, cx);
                    })).separator();
                }
                menu = menu.menu("Attach file…", Box::new(AttachFile));
                if attachments {
                    menu = menu.menu("Show attachments", Box::new(ShowAttachments));
                }
                let (root, path) = (root.clone(), path.clone());
                menu.separator()
                    .item(PopupMenuItem::new(format!("{path} · {size} bytes")).disabled(true))
                    .item(PopupMenuItem::new("Show in folder").on_click(move |_, _, cx| {
                        if let Ok(file) = longhand_core::items::file_path(&root, &path) {
                            cx.reveal_path(&file);
                        }
                    }))
            })
    }

    pub(in crate::workspace) fn page_attachments(&self) -> Option<&PageFiles> {
        let page = self.pane.open.as_ref()?.note_path()?;
        self.page_files(page)
    }

    pub(super) fn on_show_attachments(&mut self, _: &ShowAttachments, window: &mut Window, cx: &mut Context<Self>) {
        if self.page_attachments().is_some() {
            self.set_inspector_shown(true, window, cx);
        }
    }

    pub(super) fn on_attach_file(&mut self, _: &AttachFile, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.pane.open.as_ref().and_then(OpenDoc::note_path).cloned() else {
            return;
        };
        let workspace = cx.entity().downgrade();
        Picker::open(
            "Attach file…",
            vec![PickerItem::new("Choose from project…"), PickerItem::new("Add files…")],
            move |ix, window, cx| {
                workspace
                    .update(cx, |ws, cx| {
                        if ix == 0 {
                            ws.choose_attachment(page, window, cx);
                        } else {
                            let folder = page
                                .parent()
                                .map_or_else(|| page.section().directory().to_owned(), |p| p.to_project());
                            ws.choose_files(folder, Some(page), window, cx);
                        }
                    })
                    .ok(); // Window closed.
            },
            window,
            cx,
        );
    }

    fn choose_attachment(&mut self, page: NotePath, window: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<_> = self
            .project
            .reference_files()
            .filter_map(|path| ItemPath::parse(path))
            .collect();
        if paths.is_empty() {
            return self.report("Choose Add files… to bring in a reference file first.".into(), cx);
        }
        use gpui_kit::component::checkbox::Checkbox;
        use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
        use std::cell::RefCell;
        use std::rc::Rc;
        let selected = Rc::new(RefCell::new(Vec::new()));
        let workspace = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let mut list = v_flex().id("attachment-picker").max_h_80().overflow_y_scroll().gap_2();
            for path in &paths {
                let checked = selected.borrow().contains(path);
                let path = path.clone();
                let selection = selected.clone();
                list = list.child(
                    Checkbox::new(SharedString::from(path.project_path()))
                        .label(path.project_path())
                        .checked(checked)
                        .on_click(move |on: &bool, _, _| {
                            let mut items = selection.borrow_mut();
                            if *on && !items.contains(&path) {
                                items.push(path.clone());
                            } else if !on {
                                items.retain(|item| item != &path);
                            }
                        }),
                );
            }
            let (workspace, page, selected) = (workspace.clone(), page.clone(), selected.clone());
            dialog
                .title("Choose from project")
                .child(list)
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("attach-files").primary().label("Attach"))),
                )
                .on_ok(move |_, window, cx| {
                    let paths = selected.borrow().clone();
                    if paths.is_empty() {
                        return false;
                    }
                    window.close_dialog(cx);
                    workspace
                        .update(cx, |ws, cx| ws.attach_to_page(page.clone(), paths, window, cx))
                        .ok();
                    false
                })
        });
    }

    pub(in crate::workspace) fn attach_to_page(
        &mut self,
        page: NotePath,
        paths: Vec<ItemPath>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.project.manifest.format < longhand_core::manifest::ITEM_LINKS_FORMAT {
            let workspace = cx.entity().downgrade();
            let count = self.project.reference_files().count();
            window.open_alert_dialog(cx, move |alert, _, _| {
                let (workspace, page, paths) = (workspace.clone(), page.clone(), paths.clone());
                alert.confirm().title("Enable file attachments?")
                    .description(format!("Longhand will upgrade this project and track {count} reference files by name and identity. History will keep earlier versions. Future snapshots and pushes will omit reference bytes. Back up the originals on other computers before updating them."))
                    .ok_text("Upgrade and attach")
                    .on_ok(move |_, window, cx| {
                        window.close_dialog(cx);
                        workspace.update(cx, |ws, cx| ws.finish_attachment(&page, &paths, window, cx)).ok();
                        false
                    })
            });
        } else {
            self.finish_attachment(&page, &paths, window, cx);
        }
    }

    fn finish_attachment(&mut self, page: &NotePath, paths: &[ItemPath], window: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) = self
            .before_rename(cx)
            .and_then(|()| self.project.attach_files(page, paths))
        {
            return self.report_error(error, cx);
        }
        self.refresh_page_files();
        self.commit(Some("Attached files to a page".into()), cx);
        self.set_inspector_shown(true, window, cx);
        cx.notify();
    }

    pub(in crate::workspace) fn locate_attachment(
        &mut self,
        id: uuid::Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok(index) = Index::read(self.root()) else { return };
        let count = index.uses(id).len();
        let paths = cx.prompt_for_paths(PathPromptOptions {
            directory: None,
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Locate file".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let Some(path) = paths.first().cloned() else { return };
            let workspace = this.clone();
            this.update_in(cx, |_, window, cx| {
                window.open_alert_dialog(cx, move |alert, _, _| {
                    let (this, path) = (workspace.clone(), path.clone());
                    alert
                        .confirm()
                        .title("Reconnect this file?")
                        .description(format!("Use {} for all {count} attached pages.", path.display()))
                        .ok_text("Reconnect")
                        .on_ok(move |_, window, cx| {
                            window.close_dialog(cx);
                            this.update_in(cx, |ws, window, cx| match ws.project.locate_item(id, &path) {
                                Ok(()) => {
                                    ws.project.refresh();
                                    ws.refresh_binder(cx);
                                    ws.reopen_reference(window, cx);
                                    ws.commit(Some("Reconnected a reference file".into()), cx);
                                }
                                Err(error) => ws.report_error(error, cx),
                            })
                            .ok();
                            false
                        })
                });
            })
            .ok();
        })
        .detach();
    }

    pub(in crate::workspace) fn attachments_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let files = self.page_attachments()?;
        let page = &files.page;
        let mut panel = v_flex()
            .id("attachments")
            .debug_selector(|| "attachments".into())
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .gap_2()
            .child(div().font_semibold().child("Attachments"));
        for (id, path, source, linked) in files.files.iter().cloned() {
            let label = path.clone().unwrap_or_else(|| id.to_string());
            let name = label.rsplit('/').next().unwrap_or(&label).to_owned();
            let workspace = cx.entity().downgrade();
            let owner = page.clone();
            let remove = Button::new(SharedString::from(format!("detach-{id}")))
                .small()
                .ghost()
                .label("Remove attachment")
                .on_click(move |_, _, cx| {
                    workspace
                        .update(cx, |ws, cx| {
                            let before = match ws.project.attachments(&owner) {
                                Ok(before) => before,
                                Err(error) => return ws.report_error(error, cx),
                            };
                            match ws.project.detach_file(&owner, id) {
                                Ok(()) => {
                                    ws.refresh_page_files();
                                    ws.record_detach(&owner, before, cx);
                                    ws.commit(Some("Removed attachment".into()), cx);
                                }
                                Err(error) => ws.report_error(error, cx),
                            }
                            cx.notify();
                        })
                        .ok();
                });
            let mut row = v_flex()
                .gap_1()
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(label));
            if let (Some(path), Some(source)) = (path, source) {
                if linked
                {
                    row = row.child(div().text_xs().child("🔗 Linked"));
                }
                let workspace = cx.entity().downgrade();
                let here = workspace.clone();
                let target = path.clone();
                row = row
                    .child(
                        Button::new(SharedString::from(format!("attachment-{id}")))
                            .label(name)
                            .on_click(move |_, window, cx| {
                                workspace
                                    .update(cx, |ws, cx| {
                                        ws.open_to_side(BinderRef::Research(path.clone()), window, cx)
                                    })
                                    .ok();
                            }),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                Button::new(SharedString::from(format!("here-{id}")))
                                    .small()
                                    .ghost()
                                    .label("Open here")
                                    .on_click(move |_, window, cx| {
                                        here.update(cx, |ws, cx| ws.open_research(target.clone(), true, window, cx))
                                            .ok();
                                    }),
                            )
                            .child(
                                Button::new(SharedString::from(format!("show-{id}")))
                                    .small()
                                    .ghost()
                                    .label("Show in folder")
                                    .on_click(move |_, _, cx| cx.reveal_path(&source)),
                            ),
                    );
            } else {
                let workspace = cx.entity().downgrade();
                row = row.child(div().child("File unavailable")).child(
                    Button::new(SharedString::from(format!("locate-{id}")))
                        .label("Locate…")
                        .on_click(move |_, window, cx| {
                            workspace.update(cx, |ws, cx| ws.locate_attachment(id, window, cx)).ok();
                        }),
                );
            }
            panel = panel.child(row.child(remove));
        }
        Some(panel.into_any_element())
    }
}
