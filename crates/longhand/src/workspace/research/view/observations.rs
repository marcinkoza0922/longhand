//! Search and edit observations and named views without touching image bytes.
use super::*;
use crate::picker::{Picker, PickerItem};
use gpui_kit::component::WindowExt as _;

impl ResearchView {
    pub(super) fn current(&self) -> Option<&Detail> {
        self.album
            .as_ref()
            .ok()?
            .details
            .iter()
            .find(|d| Some(d.id) == self.selected)
    }
    pub(super) fn matches(&self, d: &Detail) -> bool {
        self.same_edition(d) && self.pdf_page() == d.page
    }
    fn same_edition(&self, d: &Detail) -> bool {
        self.pdf.is_some() == d.page.is_some()
            && self.image.as_ref().is_some_and(|p| p.digest == d.digest)
    }
    pub(super) fn caption(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut messages = Vec::new();
        let detail = self.current().filter(|_| self.tool.is_none());
        if self.preview.is_some() && research::is_image(std::path::Path::new(&self.path)) {
            messages.push("Loading image…".to_owned());
        }
        if let Err(e) = &self.album {
            messages.push(e.clone());
        }
        if let Some(origin) = self.album.iter().find_map(|a| a.origin.as_ref()) {
            messages.push(format!("Cropped from {}", origin.path));
        }
        if let Some(tool) = self.tool {
            let target = match (tool, self.start) {
                (Kind::Pin, _) => "the pin",
                (Kind::Arrow, None) => "the arrow start",
                (Kind::Arrow, Some(_)) => "the arrow tip",
                (_, None) => "one corner",
                (_, Some(_)) => "the opposite corner",
            };
            messages.push(format!(
                "Click to place {target} or pan and press Enter at the center. Esc cancels."
            ));
        } else if let Some(d) = detail {
            if !self.matches(d) {
                messages.push("This detail belongs to another version of the file.".into());
            }
        } else if let Ok(a) = &self.album
            && self.image.is_some()
            && a.details.iter().any(|d| !self.same_edition(d))
        {
            messages.push("Some details belong to another version of this file.".into());
        }
        if messages.is_empty() && detail.is_none() {
            return None;
        }
        Some(
            v_flex()
                .max_h(px(112.))
                .id("image-caption")
                .debug_selector(|| "image-caption".into())
                .overflow_y_scroll()
                .text_sm()
                .children((!messages.is_empty()).then(|| messages.join("\n")))
                .children(detail.map(|d| {
                    div().relative().children(self.arrival.overlay(&d.id, cx)).child(title(d))
                }))
                .when(
                    self.image.is_none()
                        && self.pdf.is_none()
                        && self.album.as_ref().is_ok_and(|a| !a.details.is_empty()),
                    |el| {
                        el.child(
                            Button::new("previous-details")
                                .small()
                                .label("Find details…")
                                .on_click(cx.listener(|v, _, window, cx| v.find(window, cx))),
                        )
                    },
                )
                .into_any_element(),
        )
    }
    pub(super) fn find(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(a) = &self.album else { return };
        let ids = a.details.iter().map(|d| d.id).collect::<Vec<_>>();
        let items = a
            .details
            .iter()
            .map(|d| {
                let status = if self.same_edition(d) {
                    ""
                } else {
                    " · Earlier version"
                };
                let page = d.page.map_or_else(String::new, |n| format!("Page {n} · "));
                PickerItem::new(title(d).replace('\n', " "))
                    .detail(format!("{page}{:?}{status}", d.kind))
            })
            .collect();
        let view = cx.entity().downgrade();
        Picker::open(
            if self.pdf.is_some() {
                "PDF annotations"
            } else {
                "Find observations and views"
            },
            items,
            move |i, _, cx| {
                view.update(cx, |v, cx| {
                    v.reveal_detail(ids.get(i).copied(), cx);
                    if let Some(id) = v.current().map(|detail| detail.id) {
                        v.flash_detail(id, cx);
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn add(
        &self,
        kind: Kind,
        start: Spot,
        end: Spot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(image) = &self.image else { return };
        let d = Detail {
            id: Uuid::new_v4(),
            kind,
            page: self.pdf_page(),
            start,
            end,
            digest: image.digest.clone(),
            text: String::new(),
            camera: self.camera,
        };
        self.prompt_detail(d, window, cx);
    }

    pub(super) fn edit(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = self.current() {
            self.prompt_detail(d.clone(), window, cx);
        }
    }

    fn prompt_detail(&self, d: Detail, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity().downgrade();
        self.workspace
            .update(cx, |ws, cx| {
                if let Err(e) = &self.album {
                    return ws.report(e.clone().into(), cx);
                }
                let named = d.kind == Kind::View;
                let highlight = d.kind == Kind::Highlight;
                let title = if d.page.is_some() {
                    if highlight {
                        "Highlight"
                    } else {
                        "PDF annotation"
                    }
                } else {
                    "Image observation"
                };
                let mut label = if highlight {
                    "Observation (optional)"
                } else if named {
                    "Name *"
                } else {
                    "Observation *"
                }
                .to_owned();
                let upgrade =
                    ws.project.manifest.format < longhand_core::manifest::ITEM_LINKS_FORMAT;
                if upgrade {
                    label.push_str(concat!(
                        "\nSaving upgrades the project to format 14. ",
                        "Future snapshots and pushes omit reference files. ",
                        "Back up other checkouts first."
                    ));
                }
                let button = if upgrade { "Upgrade and save" } else { "Save" };
                let initial = d.text.clone();
                let submit = move |ws: &mut Workspace,
                                   text: String,
                                   _: &mut Window,
                                   cx: &mut Context<Workspace>| {
                    if !highlight && text.trim().is_empty() {
                        return Err(if named {
                            "Enter a name."
                        } else {
                            "Enter an observation."
                        }
                        .into());
                    }
                    let mut next = d.clone();
                    next.text = text.trim().to_owned();
                    save(ws, &view, d.id, Some(next), cx)
                };
                if named {
                    ws.prompt("Save view", label, initial, button, submit, window, cx);
                } else {
                    ws.prompt_text(title, label, initial, button, submit, window, cx);
                }
            })
            .ok();
    }

    pub(super) fn remove_detail(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.current() else { return };
        let (id, text, ws, view) = (
            d.id,
            title(d),
            self.workspace.clone(),
            cx.entity().downgrade(),
        );
        window.open_alert_dialog(cx, move |a, _, _| {
            let (view, ws) = (view.clone(), ws.clone());
            a.confirm()
                .title("Remove this detail?")
                .description(format!(
                    "Remove “{text}” from this file’s details. Binder undo cannot restore it."
                ))
                .ok_text("Remove")
                .on_ok(move |_, _, cx| {
                    ws.update(cx, |ws, cx| {
                        if let Err(e) = save(ws, &view, id, None, cx) {
                            ws.report(e.into(), cx)
                        }
                    })
                    .ok();
                    true
                })
        });
    }

    pub(super) fn crop(&self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(source), Some(d)) = (self.identity, self.current()) else {
            return;
        };
        if d.kind != Kind::Rectangle || !self.matches(d) {
            return;
        }
        let origin = visual::Origin {
            source,
            path: self.path.clone(),
            digest: d.digest.clone(),
            start: d.start,
            end: d.end,
        };
        let root = self.root.clone();
        self.workspace
            .update(cx, |ws, cx| {
                let Some(cancel) = ws.begin_file_import(cx) else {
                    return;
                };
                let task = cx.background_spawn(async move {
                    if cancel.load(std::sync::atomic::Ordering::Acquire) {
                        return None;
                    }
                    Some(visual::crop(&root, &origin))
                });
                cx.spawn_in(window, async move |ws, cx| {
                    let result = task.await;
                    ws.update_in(cx, |ws, window, cx| {
                        ws.end_file_import(usize::from(matches!(result, Some(Ok(_)))), cx);
                        ws.refresh_from_disk(window, cx);
                        match result {
                            Some(Ok(path)) => {
                                ws.commit(Some(format!("Saved {path}")), cx);
                                ws.report_info(format!("Saved {path}").into(), None, cx);
                            }
                            Some(Err(e)) => ws.report_error(e, cx),
                            None => {}
                        }
                    })
                    .ok();
                })
                .detach();
            })
            .ok();
    }
}

fn title(d: &Detail) -> String {
    if d.text.trim().is_empty() {
        "Highlight".into()
    } else {
        d.text.clone()
    }
}

fn save(
    ws: &mut Workspace,
    view: &WeakEntity<ResearchView>,
    id: Uuid,
    detail: Option<Detail>,
    cx: &mut Context<Workspace>,
) -> Result<(), String> {
    let (path, original, album) = view
        .read_with(cx, |v, _| (v.path.clone(), v.identity, v.album.clone()))
        .map_err(|e| e.to_string())?;
    let album = album?;
    if original.is_none() {
        ws.before_rename(cx)
            .and_then(|()| ws.project.enable_item_links())
            .map_err(|e| e.to_string())?;
    }
    let index = Index::read(ws.root()).map_err(|e| e.to_string())?;
    let item = ItemPath::parse(&path)
        .and_then(|p| index.find(&p))
        .filter(|i| original.is_none_or(|old| old == *i))
        .ok_or("Reopen the file before editing.")?;
    let mut next = album.clone();
    let selected = detail.as_ref().map(|d| d.id);
    match detail {
        None => next.details.retain(|d| d.id != id),
        Some(d) => {
            if let Some(old) = next.details.iter_mut().find(|old| old.id == id) {
                *old = d
            } else {
                next.details.push(d)
            }
        }
    }
    next.save(ws.root(), item, &album)
        .map_err(|e| e.to_string())?;
    view.update(cx, |v, cx| {
        v.arrival.clear();
        v.identity = Some(item);
        v.album = Ok(next);
        v.selected = selected;
        v.hidden = false;
        cx.notify();
    })
    .map_err(|e| e.to_string())?;
    ws.reload_related(cx);
    ws.commit(Some(format!("Updated file details for {path}")), cx);
    Ok(())
}

impl ResearchView {
    pub(super) fn flash_detail(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.arrival.flash(id, |view| &mut view.arrival, cx);
    }

    pub(super) fn reveal_detail(&mut self, id: Option<Uuid>, cx: &mut Context<Self>) {
        if self.selected != id {
            self.arrival.clear();
        }
        self.selected = id;
        self.tool = None;
        self.start = None;
        if let Some(d) = self.current().cloned()
            && self.same_edition(&d)
        {
            if let Some(page) = d.page
                && Some(page) != self.pdf_page()
            {
                self.go_to(page, cx);
                self.selected = Some(d.id);
            }
            let old = self.camera.turns;
            self.camera = d.camera;
            if d.kind != Kind::View {
                self.camera.center = Spot {
                    x: (d.start.x + d.end.x) / 2.,
                    y: (d.start.y + d.end.y) / 2.,
                };
            }
            self.hidden = false;
            if old != self.camera.turns && self.pdf.is_none() {
                self.load_picture(cx)
            }
        }
        cx.notify();
    }
    pub(super) fn finish_related(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.pending_detail.take()
            && self.selected == Some(id)
        {
            self.reveal_detail(Some(id), cx);
        }
    }
}
