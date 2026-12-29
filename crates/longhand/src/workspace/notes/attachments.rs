//! Attachment commands and the page inspector.

use super::*;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use longhand_core::items::{ItemPath, records::Index};

impl Workspace {
    pub(in crate::workspace) fn page_menu(&self, page: &NotePath) -> impl IntoElement {
        use gpui_kit::assets::IconName;
        use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
        let focus = self.focus.clone();
        let root = self.root().to_owned();
        let path = page.to_project();
        let attachments = self.project.attachments(page).is_ok_and(|items| !items.is_empty());
        let size = self.project.note_file(page).metadata().map_or(0, |meta| meta.len());
        Button::new("page-more").ghost().xsmall().icon(IconName::Ellipsis)
            .tooltip("More").accessibility_label("More")
            .dropdown_menu(move |menu, _, _| {
                let mut menu = menu.action_context(focus.clone())
                    .menu("Attach file…", Box::new(AttachFile));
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

    pub(in crate::workspace) fn page_attachments(&self) -> Option<(NotePath, Vec<uuid::Uuid>)> {
        let page = self.pane.open.as_ref()?.note_path()?;
        let attachments = self.project.attachments(page).ok()?;
        (!attachments.is_empty()).then(|| (page.clone(), attachments))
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
        let Some(record) = index.record(id) else { return };
        let original = BinderRef::Research(record.path.project_path());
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
                    let original = original.clone();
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
                                    if ws.pane.target() == Some(&original)
                                        && let Ok(index) = Index::read(ws.root())
                                        && let Some(record) = index.record(id)
                                    {
                                        ws.close_open(cx);
                                        ws.open_research(record.path.project_path(), true, window, cx);
                                    }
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
        let page = self.pane.open.as_ref()?.note_path()?;
        let index = Index::read(self.project.root()).ok()?;
        let page_id = index.find(&ItemPath::from_note(page)?)?;
        let ids = &index.record(page_id)?.attachments;
        if ids.is_empty() {
            return None;
        }
        let mut panel = v_flex()
            .id("attachments")
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .gap_2()
            .child(div().font_semibold().child("Attachments"));
        for &id in ids {
            let path = index.record(id).map(|r| r.path.project_path());
            let source = index.attachment_source(self.root(), id).ok();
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
                            match ws.project.detach_from_page(&owner, page_id, id) {
                                Ok(before) => {
                                    ws.record_detach(&owner, page_id, before, cx);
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
            if source.is_some() {
                if index
                    .record(id)
                    .is_some_and(|record| record.storage == Some(longhand_core::items::records::Storage::Linked))
                {
                    row = row.child(div().text_xs().child("🔗 Linked"));
                }
                let workspace = cx.entity().downgrade();
                let here = workspace.clone();
                let reveal = workspace.clone();
                let current = move |ws: &Workspace| {
                    let index = Index::read(ws.root()).ok()?;
                    let file = index.attachment_source(ws.root(), id).ok()?;
                    Some((index.record(id)?.path.project_path(), file))
                };
                row = row
                    .child(
                        Button::new(SharedString::from(format!("attachment-{id}")))
                            .label(name)
                            .on_click(move |_, window, cx| {
                                workspace
                                    .update(cx, |ws, cx| {
                                        if let Some((target, _)) = current(ws) {
                                            ws.open_to_side(BinderRef::Research(target), window, cx)
                                        }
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
                                        here.update(cx, |ws, cx| {
                                            if let Some((target, _)) = current(ws) {
                                                ws.open_research(target, true, window, cx)
                                            }
                                        })
                                            .ok();
                                    }),
                            )
                            .child(
                                Button::new(SharedString::from(format!("show-{id}")))
                                    .small()
                                    .ghost()
                                    .label("Show in folder")
                                    .on_click(move |_, _, cx| {
                                        reveal.update(cx, |ws, cx| {
                                            if let Some((_, file)) = current(ws) {
                                                cx.reveal_path(&file);
                                            }
                                        }).ok();
                                    }),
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
