//! PDF navigation in the file pane. Only the last successfully drawn page survives close.
use super::*;
use crate::picker::{Picker, PickerItem};
use gpui_kit::component::{
    Disableable as _, WindowExt as _,
    input::{Textarea, TextareaState},
};
use std::sync::atomic::Ordering;
mod ocr;
mod source;
type Scans = std::collections::BTreeMap<usize, Arc<str>>;
use source::Document;

// Worker responses, page rasters and OCR output can contain private text.
fn private_dir() -> std::io::Result<tempfile::TempDir> {
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    builder.tempdir()
}

fn cache_scan(scans: &mut Scans, page: usize, text: &str) {
    const LIMIT: usize = 8 * 1024 * 1024;
    scans.remove(&page);
    let mut bytes = scans.values().map(|s| s.len()).sum::<usize>() + text.len();
    while bytes > LIMIT {
        let Some((_, removed)) = scans.pop_first() else {
            return;
        };
        bytes -= removed.len();
    }
    scans.insert(page, Arc::from(text));
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Position {
    page: usize,
    digest: String,
}

#[derive(Default)]
pub(super) struct Reader {
    doc: Option<Arc<Document>>,
    page: usize,
    saved: Option<Position>,
    message: String,
    rendering: bool,
    scans: Scans,
}

enum Request {
    Ocr,
    Outline,
    Text,
    Find(String),
}
enum Content {
    Pages(Vec<(usize, String)>),
    Text(String),
}

impl ResearchView {
    #[cfg(test)]
    pub(in crate::workspace) fn visible_marks(&self) -> usize {
        self.marks().count()
    }

    #[cfg(test)]
    pub(in crate::workspace) fn ocr_text(&self) -> &str {
        self.pdf
            .as_ref()
            .and_then(|r| r.scans.get(&r.page))
            .map_or("", AsRef::as_ref)
    }

    pub(super) fn pdf_busy(&self) -> bool {
        self.pdf.as_ref().is_some_and(|reader| reader.rendering)
    }

    fn pdf_key(&self) -> String {
        format!(
            "pdf-{}",
            self.identity
                .map_or_else(|| self.path.clone(), |id| id.to_string())
        )
    }

    pub(super) fn remember_pdf(
        &self,
        states: &mut std::collections::BTreeMap<String, toml::Table>,
    ) {
        if let Some(saved) = self.pdf.as_ref().and_then(|r| r.saved.as_ref())
            && let Ok(table) = toml::Table::try_from(saved)
        {
            states.insert(self.pdf_key(), table);
        }
    }

    pub(super) fn open_pdf(&mut self, ws: &Workspace, cx: &mut Context<Self>) {
        let saved = ws
            .view_states
            .get(&self.pdf_key())
            .and_then(|t| Position::deserialize(t.clone()).ok());
        self.pdf = Some(Reader {
            message: "Opening PDF…".into(),
            ..Reader::default()
        });
        let (root, path, cancel) = (self.root.clone(), self.path.clone(), self.cancel.clone());
        let task = cx.background_spawn(async move { Document::open(&root, &path, &cancel) });
        self.preview = Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |v, cx| {
                let Some(reader) = &mut v.pdf else { return };
                match result {
                    Ok(doc) => {
                        let page = doc.resume(saved);
                        reader.doc = Some(Arc::new(doc));
                        v.go_to(page, cx);
                        v.selected = v.pending_detail;
                    }
                    Err(e) => {
                        reader.message = e.to_string();
                        cx.notify();
                    }
                }
            })
            .ok(); // The pane may have closed.
        }));
    }

    pub(super) fn pdf_page(&self) -> Option<usize> {
        self.pdf.as_ref().map(|r| r.page)
    }

    pub(super) fn go_to(&mut self, page: usize, cx: &mut Context<Self>) {
        let Some(reader) = &mut self.pdf else { return };
        let Some(doc) = reader.doc.clone() else {
            return;
        };
        if !(1..=doc.pages).contains(&page) {
            return;
        }
        self.tool = None;
        self.start = None;
        self.selected = None;
        reader.page = page;
        reader.rendering = true;
        reader.message = "Loading page…".into();
        self.release_picture(cx);
        self.drag = None;
        self.camera = Camera::default();
        self.cancel = Arc::default();
        let cancel = self.cancel.clone();
        let task = cx.background_spawn(async move {
            let pixels = doc.render(page, &cancel)?;
            let picture = Picture::tile(pixels, doc.digest.clone(), &cancel)?;
            anyhow::Ok(picture)
        });
        self.preview = Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |v, cx| {
                let Some(reader) = &mut v.pdf else { return };
                reader.rendering = false;
                match result {
                    Ok(p) => {
                        reader.saved = Some(Position {
                            page,
                            digest: p.digest.clone(),
                        });
                        reader.message.clear();
                        v.image = Some(p);
                        v.finish_related(cx);
                    }
                    Err(e) => reader.message = format!("Page {page} · {e}"),
                }
                cx.notify();
            })
            .ok(); // The pane may have closed.
        }));
        cx.notify();
    }

    pub(super) fn pdf_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let reader = self.pdf.as_ref().expect("PDF controls need a reader");
        let mut column = v_flex()
            .gap_1()
            .text_sm()
            .debug_selector(|| "pdf-reader".into());
        if let Some(doc) = &reader.doc {
            let page = reader.page;
            let mut row = h_flex().flex_wrap().gap_1();
            let number = format!("{page} / {}…", doc.pages);
            for (label, key, disabled) in [
                ("Previous", "pageup", page <= 1),
                (number.as_str(), "g", false),
                ("Next", "pagedown", page >= doc.pages),
                ("−", "-", self.image.is_none()),
                ("+", "=", self.image.is_none()),
                ("Fit", "0", self.image.is_none()),
                ("Find…", "/", reader.rendering),
                ("Outline…", "o", reader.rendering),
                ("Page text…", "t", reader.rendering),
                ("OCR page…", "x", self.image.is_none()),
                ("Annotate…", "m", self.image.is_none()),
                (
                    "Annotations…",
                    "n",
                    self.image.is_none()
                        || !self.album.as_ref().is_ok_and(|a| !a.details.is_empty()),
                ),
            ] {
                row = row.child(
                    Button::new(key)
                        .small()
                        .label(label.to_owned())
                        .disabled(disabled)
                        .on_click(cx.listener(move |v, _, window, cx| {
                            window.focus(&v.focus, cx);
                            v.command(key, window, cx);
                        })),
                );
            }
            column = column.child(row);
        }
        column.when(!reader.message.is_empty(), |el| {
            el.child(reader.message.clone())
        })
    }

    pub(super) fn pdf_command(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(reader) = &self.pdf else {
            return false;
        };
        let Some(doc) = &reader.doc else { return false };
        let (page, pages) = (reader.page, doc.pages);
        if reader.rendering && matches!(key, "t" | "o" | "/" | "x" | "n" | "m") {
            return true;
        }
        match key {
            "pageup" => self.go_to(page.saturating_sub(1), cx),
            "pagedown" => self.go_to(page + 1, cx),
            "home" => self.go_to(1, cx),
            "end" => self.go_to(pages, cx),
            "g" | "/" => {
                let jump = key == "g";
                let (title, label, button) = if jump {
                    ("Go to page", format!("Page (1–{pages}) *"), "Go")
                } else {
                    ("Find in PDF", "Text *".to_owned(), "Find")
                };
                let view = cx.entity().downgrade();
                self.workspace
                    .update(cx, |ws, cx| {
                        ws.prompt(
                            title,
                            label,
                            String::new(),
                            button,
                            move |_, input, window, cx| {
                                let value = input.trim();
                                if jump {
                                    let target = value
                                        .parse::<usize>()
                                        .ok()
                                        .filter(|n| (1..=pages).contains(n))
                                        .ok_or_else(|| {
                                            format!("Enter a page from 1 to {pages}.")
                                        })?;
                                    view.update(cx, |v, cx| v.go_to(target, cx)).ok();
                                } else {
                                    if value.is_empty() {
                                        return Err("Enter text to find.".into());
                                    }
                                    view.update(cx, |v, cx| {
                                        v.extract(Request::Find(value.into()), window, cx)
                                    })
                                    .ok();
                                }
                                Ok(())
                            },
                            window,
                            cx,
                        )
                    })
                    .ok();
            }
            "x" if self.image.is_some() => self.extract(Request::Ocr, window, cx),
            "m" if self.image.is_some() => self.more(window, cx),
            "n" if self.image.is_some() => self.find(window, cx),
            "t" => self.extract(Request::Text, window, cx),
            "o" => self.extract(Request::Outline, window, cx),
            _ => return false,
        }
        true
    }

    fn extract(&mut self, request: Request, window: &Window, cx: &mut Context<Self>) {
        let Some(reader) = &mut self.pdf else { return };
        let Some(doc) = reader.doc.clone() else {
            return;
        };
        let page = reader.page;
        let searching = matches!(request, Request::Find(_));
        if searching {
            self.matches.clear();
        }
        let ocr = matches!(request, Request::Ocr);
        let scans = reader.scans.clone();
        let recognized = ocr || scans.contains_key(&page);
        reader.message = if ocr {
            "Recognizing page text…"
        } else {
            "Reading PDF text…"
        }
        .into();
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::default();
        let cancel = self.cancel.clone();
        let task = cx.background_spawn(async move {
            match request {
                Request::Ocr => {
                    ocr::recognize(&doc.render(page, &cancel)?, &cancel).map(Content::Text)
                }
                Request::Text => scans
                    .get(&page)
                    .map_or_else(|| doc.text(page, &cancel), |s| Ok(s.to_string()))
                    .map(Content::Text),
                Request::Outline => doc.outline(&cancel).map(Content::Pages),
                Request::Find(query) => doc.find(&query, &scans, &cancel).map(Content::Pages),
            }
        });
        self.preview = Some(cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |v, window, cx| {
                let Some(reader) = &mut v.pdf else { return };
                reader.message.clear();
                if ocr && let Ok(Content::Text(text)) = &result {
                    cache_scan(&mut reader.scans, page, text);
                }
                match result {
                    Err(e) => reader.message = e.to_string(),
                    Ok(_) if ocr && !v.focus.is_focused(window) => {
                        reader.message = "OCR complete. Choose Page text… to copy.".into()
                    }
                    Ok(_) if !v.focus.is_focused(window) => {
                        reader.message = "Return to the PDF and try again.".into()
                    }
                    Ok(Content::Text(text)) => {
                        let input = cx
                            .new(|cx| TextareaState::new(window, cx).rows(12).default_value(text));
                        window.open_dialog(cx, move |dialog, _, _| {
                            dialog
                                .title(if recognized {
                                    format!("Page {page} · OCR")
                                } else {
                                    format!("Page {page}")
                                })
                                .child(Textarea::new(&input).readonly(true))
                        });
                    }
                    Ok(Content::Pages(rows)) if searching => {
                        v.show_matches(rows.into_iter().map(|(page, label)| search::Hit::Pdf(page, label)).collect(), window, cx);
                    }
                    Ok(Content::Pages(rows)) => {
                        let items = rows
                            .iter()
                            .map(|(n, title)| {
                                PickerItem::new(title.clone()).detail(format!("Page {n}"))
                            })
                            .collect();
                        let view = cx.entity().downgrade();
                        Picker::open(
                            "Choose a page",
                            items,
                            move |i, _, cx| {
                                if let Some((n, _)) = rows.get(i) {
                                    view.update(cx, |v, cx| v.go_to(*n, cx)).ok();
                                }
                            },
                            window,
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok(); // The pane may have closed.
        }));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Scans, cache_scan};

    #[cfg(unix)]
    #[test]
    fn pdf_reader_work_directory_is_owner_only() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = super::private_dir().unwrap();
        let mode = dir.path().metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
    }

    #[test]
    fn pdf_reader_replacing_ocr_only_evicts_pages_when_needed() {
        let mut scans = Scans::new();
        let full = "a".repeat(1024 * 1024);
        for page in 1..=8 {
            cache_scan(&mut scans, page, &full);
        }
        cache_scan(&mut scans, 8, "corrected");
        assert_eq!(scans.len(), 8);
        assert_eq!(&*scans[&8], "corrected");
        cache_scan(&mut scans, 9, &full);
        assert_eq!(scans.len(), 8);
        assert!(!scans.contains_key(&1));
    }
}
