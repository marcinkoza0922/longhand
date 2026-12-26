//! Edit a saved question in the dataset browser. Device-only state stays here.

use super::{Browser, CustomViews, NewView, Workspace, first_page};
use crate::{
    binder::ManuscriptView,
    picker::{Picker, PickerItem},
};
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::{
    Project, Slug,
    dataset::{Query, Scope},
    record_suggestion::RecordSuggestion,
    views::{self, Preview, View},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(super) struct Design {
    pub view: View,
    pub current: Option<Slug>,
    pub source: String,
    pub before: Option<String>,
    pub preview: Option<Preview>,
    pub image: Option<Arc<Image>>,
    pub message: String,
    pub raw: Option<String>,
    pub zoom: f32,
    pub table: bool,
    pub review: Option<Vec<Slug>>,
    pub selected: Option<usize>,
    selected_link: Option<String>,
    pub endpoint: Option<Slug>,
    cancel: Arc<AtomicBool>,
}

impl Drop for Design {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Design {
    fn new(view: View, current: Option<Slug>, before: Option<String>) -> Self {
        let source = view.sources.keys().next().cloned().unwrap_or_else(|| "data".into());
        Self {
            view,
            current,
            source,
            before,
            preview: None,
            image: None,
            message: String::new(),
            raw: None,
            zoom: 1.,
            table: false,
            review: None,
            selected: None,
            selected_link: None,
            endpoint: None,
            cancel: Arc::default(),
        }
    }

    pub(super) fn active_query(&self) -> Query {
        let mut q = self.view.sources.get(&self.source).unwrap_or(&self.view.query).clone();
        q.scope = self.view.query.scope;
        q.book.clone_from(&self.view.query.book);
        q
    }

    fn update_query(&mut self, query: &Query) {
        if self.view.sources.is_empty() {
            self.view.query.clone_from(query);
        } else {
            self.view.query.scope = query.scope;
            self.view.query.book.clone_from(&query.book);
            self.view
                .sources
                .insert(self.source.clone(), Query { scope: Scope::CurrentBook, book: None, ..query.clone() });
        }
    }
}

fn fresh(p: &Project, name: &str) -> Result<Slug, String> {
    let id = Slug::from_title(name).ok_or("Give the view a name with letters or digits.")?;
    let saved = p.views().map_err(|e| e.to_string())?;
    Ok(Slug::unique(id, |id| saved.iter().any(|s| &s.id == id)))
}

impl Workspace {
    pub(in crate::workspace) fn on_new_view(&mut self, _: &NewView, window: &mut Window, cx: &mut Context<Self>) {
        let view = View::new(Slug::new("new-view").expect("valid slug"), "New view".into(), Query::default());
        self.browse(Some(Design::new(view, self.active_book(cx), None)), window, cx);
    }

    pub(in crate::workspace) fn on_custom_views(
        &mut self,
        _: &CustomViews,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved = match self.project.views() {
            Ok(saved) => saved,
            Err(e) => return self.report_error(e, cx),
        };
        if saved.is_empty() {
            return self.on_new_view(&NewView, window, cx);
        }
        let items = saved
            .iter()
            .map(|s| match &s.definition {
                Ok(v) => PickerItem::new(v.name.clone()).detail(format!("views/{}.toml", s.id)),
                Err(e) => PickerItem::new(format!("Repair {}", s.id)).detail(e.clone()),
            })
            .collect();
        let ws = cx.entity().downgrade();
        Picker::open(
            "Custom views",
            items,
            move |ix, w, cx| {
                let Some(s) = saved.into_iter().nth(ix) else { return };
                ws.update(cx, |ws, cx| {
                    let mut design = match s.definition {
                        Ok(view) => Design::new(view, ws.active_book(cx), Some(s.text)),
                        Err(e) => {
                            let view = View::new(s.id, "Repair view".into(), Query::default());
                            let mut d = Design::new(view, ws.active_book(cx), Some(s.text.clone()));
                            d.raw = Some(s.text);
                            d.message = e;
                            d
                        }
                    };
                    ws.restore_chart_state(&mut design);
                    ws.browse(Some(design), w, cx);
                })
                .ok(); // Project closed.
            },
            window,
            cx,
        );
    }

    pub(in crate::workspace) fn preview_proposal(
        &mut self,
        proposal: &RecordSuggestion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = match View::parse(&proposal.proposed) {
            Ok(v) => v,
            Err(e) => return self.report(e.into(), cx),
        };
        let data = match proposal.review_data() {
            Ok(data) => data,
            Err(e) => return self.report_error(e, cx),
        };
        let mut d = Design::new(view, data.book, None);
        d.review = Some(data.dependencies);
        self.browse(Some(d), window, cx);
    }

    fn restore_chart_state(&self, d: &mut Design) {
        let Some(state) = self.view_states.get(&format!("custom-{}", d.view.id)) else { return };
        if let Some(source) = state.get("source").and_then(toml::Value::as_str)
            && (source == d.source || d.view.sources.contains_key(source))
        {
            d.source = source.into();
            d.selected_link = state.get("link").and_then(toml::Value::as_str).map(str::to_owned);
        }
        if let Some(z) = state.get("zoom").and_then(toml::Value::as_float).filter(|z| z.is_finite()) {
            use longhand_core::num::LossyFrom as _;
            d.zoom = f32::lossy_from(z).clamp(0.6, 3.);
        }
    }

    pub(super) fn remember_browser(&mut self, browser: Entity<Browser>) {
        if let Some(item) = self.pane.target() {
            self.story_doc.resume_view = Some((item.clone(), browser));
        }
    }

    pub(in crate::workspace) fn can_resume_view(&self) -> bool {
        self.story_doc.resume_view.as_ref().is_some_and(|(target, _)| self.pane.target() == Some(target))
    }

    pub(in crate::workspace) fn back_to_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.can_resume_view() {
            return false;
        }
        if let Err(message) = self.save_both(cx) {
            self.report(message.into(), cx);
            return true;
        }
        let Some((_, browser)) = self.story_doc.resume_view.take() else { return false };
        self.planning.highlighted.clear();
        self.refresh_planning(cx);
        browser.update(cx, |b, cx| b.refresh(&self.project, cx));
        self.show_browser(browser, window, cx);
        true
    }
}

impl Browser {
    pub(super) fn cancel(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = &self.custom {
            d.cancel.store(true, Ordering::Relaxed);
        }
        self.task = None;
        self.result = Some(Err("Preview cancelled. Refresh to retry.".into()));
        cx.notify();
    }

    pub(super) fn preview(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.custom else { return };
        d.update_query(&self.query);
        d.cancel.store(true, Ordering::Relaxed);
        d.cancel = Arc::default();
        let cancel = d.cancel.clone();
        self.task = None;
        if let Some(p) = &d.preview {
            d.selected_link =
                d.selected.and_then(|i| p.tables.get(&d.source)?.rows.get(i)?.sources.first()).map(|l| l.id.clone());
        }
        d.preview = None;
        d.image = None;
        self.result = None;
        cx.notify();
        if d.raw.is_some() {
            self.result = Some(Err(d.message.clone()));
            return;
        }
        let (root, view, current, pending) =
            (self.root.clone(), d.view.clone(), d.current.clone(), d.review.clone().unwrap_or_default());
        let palette = super::graphic::palette(cx);
        let query = self.query.clone();
        let job = cx.background_spawn(async move {
            let preview = views::preview_saved(&root, &view, current.as_ref(), &pending, &cancel).and_then(|p| {
                let image = (!p.graphic.hits.is_empty()).then(|| p.graphic.png(&palette)).transpose()?;
                Ok((p, image))
            });
            (query, preview)
        });
        self.task = Some(cx.spawn(async move |this, cx| {
            let (q, preview) = job.await;
            this.update(cx, |b, cx| {
                let Some(d) = &mut b.custom else { return };
                if let Some(ws) = b.workspace.upgrade() {
                    b.choices.columns = longhand_core::dataset::describe(
                        &ws.read(cx).project,
                        q.source,
                        q.level.as_ref(),
                        q.entry_type.as_ref(),
                    )
                    .map(|s| s.columns)
                    .unwrap_or_default();
                }
                match preview {
                    Ok((p, image)) => {
                        d.image = image.map(|png| Arc::new(Image::from_bytes(ImageFormat::Png, png)));
                        if let Some(link) = &d.selected_link {
                            d.selected = p
                                .tables
                                .get(&d.source)
                                .and_then(|t| t.rows.iter().position(|r| r.sources.iter().any(|l| &l.id == link)));
                            if let Some(i) = d.selected {
                                b.page.offset = i / b.page.limit * b.page.limit;
                                if b.detail.is_some() {
                                    b.detail = Some(i - b.page.offset);
                                }
                            } else {
                                b.detail = None;
                            }
                        }
                        d.preview = Some(p);
                        b.show_page();
                    }
                    Err(e) => b.result = Some(Err(e)),
                }
                cx.notify();
            })
            .ok(); // Closed.
        }));
    }

    pub(super) fn show_page(&mut self) {
        let Some(d) = &self.custom else { return };
        let Some(t) = d.preview.as_ref().and_then(|p| p.tables.get(&d.source)) else { return };
        self.page.offset = self.page.offset.min(t.rows.len().saturating_sub(1));
        let mut page = longhand_core::dataset::Table {
            revision: t.revision.clone(),
            source: t.source,
            scope: t.scope,
            book: t.book.clone(),
            columns: t.columns.clone(),
            matched: t.matched,
            total_rows: t.total_rows,
            rows: Vec::new(),
            warnings: Vec::new(),
        };
        for row in t.rows.iter().skip(self.page.offset).take(self.page.limit) {
            let sources =
                row.sources.iter().skip(self.page.source_offset).take(self.page.source_limit).cloned().collect();
            page.rows.push(longhand_core::dataset::Row {
                values: row.values.clone(),
                source_count: row.source_count,
                sources,
            });
        }
        if self.detail.is_some_and(|i| i >= page.rows.len()) {
            self.detail = None;
        }
        self.result = Some(Ok(page));
    }

    pub(super) fn highlight(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &self.custom else { return };
        let Some(row) = d
            .preview
            .as_ref()
            .and_then(|p| p.tables.get(&d.source))
            .and_then(|t| t.rows.get(self.page.offset + self.detail?))
        else {
            return;
        };
        let browser = cx.entity();
        window.close_dialog(cx);
        self.workspace
            .update(cx, |ws, cx| {
                ws.planning.highlighted = row.sources.iter().filter_map(|link| link.scene.clone()).collect();
                ws.open_manuscript(ManuscriptView::Outline, true, window, cx);
                ws.refresh_planning(cx);
                ws.remember_browser(browser);
            })
            .ok(); // Closed.
    }

    pub(super) fn edit_toml(&self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &self.custom else { return };
        let raw = d.raw.clone().unwrap_or_else(|| d.view.text().unwrap_or_default());
        let this = cx.entity().downgrade();
        self.workspace
            .update(cx, |ws, cx| {
                ws.prompt_text(
                    "Edit view TOML",
                    "Preview checks the definition. Save separately to update the project.",
                    raw,
                    "Preview",
                    move |_, text, _, cx| {
                        this.update(cx, |b, cx| {
                            let Some(d) = &mut b.custom else { return };
                            match View::parse(&text) {
                                Ok(view) if d.before.is_none() || view.id == d.view.id => {
                                    d.source = view.sources.keys().next().cloned().unwrap_or_else(|| "data".into());
                                    d.view = view;
                                    d.raw = None;
                                    d.message.clear();
                                    b.query = d.active_query();
                                }
                                result => {
                                    d.message = result
                                        .err()
                                        .unwrap_or_else(|| "Keep the file ID, or duplicate this view first.".into());
                                    d.raw = Some(text);
                                }
                            }
                            b.changed(cx);
                        })
                        .ok(); // Closed.
                        Ok(())
                    },
                    w,
                    cx,
                );
            })
            .ok(); // Closed.
    }

    pub(super) fn save(&mut self, copy: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &self.custom else { return };
        let view = d.view.clone();
        let before = d.before.clone().filter(|_| !copy);
        let current = d.current.clone();
        let name = if copy { format!("{} copy", view.name) } else { view.name.clone() };
        let this = cx.entity().downgrade();
        self.workspace
            .update(cx, |ws, cx| {
                ws.prompt(
                    "Save custom view",
                    "Name",
                    name,
                    "Save",
                    move |ws, name, _, cx| {
                        let mut v = view.clone();
                        v.name = name.trim().into();
                        if before.is_none() && (copy || v.id.as_str() == "new-view") {
                            v.id = fresh(&ws.project, &name)?;
                        }
                        let saved = ws.project.save_view(&v, current.as_ref(), before.as_deref());
                        if saved.is_ok() {
                            ws.schedule_commit(cx);
                        }
                        this.update(cx, |b, cx| {
                            let Some(d) = &mut b.custom else { return };
                            match saved {
                                Ok(text) => {
                                    d.view = v;
                                    d.before = Some(text);
                                    d.message = "Saved".into();
                                }
                                Err(e) => d.message = e.to_string(),
                            }
                            cx.notify();
                        })
                        .ok(); // Closed.
                        Ok(())
                    },
                    w,
                    cx,
                );
            })
            .ok(); // Closed.
    }

    pub(super) fn delete(&self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &self.custom else { return };
        let Some(before) = d.before.clone() else { return };
        let id = d.view.id.clone();
        let ws = self.workspace.clone();
        w.open_alert_dialog(cx, move |alert, _, _| {
            let (ws, id, before) = (ws.clone(), id.clone(), before.clone());
            alert
                .confirm()
                .title(format!("Delete view “{id}”?"))
                .description("The manuscript stays unchanged.")
                .ok_text("Delete")
                .on_ok(move |_, w, cx| {
                    ws.update(cx, |ws, cx| {
                        if !ws.commit_first("The view wasn't deleted", cx) {
                            return;
                        }
                        match ws.project.delete_view(&id, &before) {
                            Ok(()) => {
                                ws.schedule_commit(cx);
                                w.defer(cx, |w, cx| w.close_dialog(cx));
                            }
                            Err(e) => ws.report_error(e, cx),
                        }
                    })
                    .ok(); // Closed.
                    true
                })
        });
    }

    pub(super) fn switch_source(&mut self, key: String, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.custom {
            d.source = key;
            d.selected = None;
            d.selected_link = None;
            self.query = d.active_query();
            self.page = first_page();
            self.detail = None;
            self.show_page();
            cx.notify();
        }
    }
}
