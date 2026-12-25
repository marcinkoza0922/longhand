//! Import a manuscript from the welcome screen. The split view owns the
//! draft until the writer approves the chapters and picks a destination.

use std::path::PathBuf;

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::import::split::SourceDoc;

use super::{LonghandApp, Screen};
use crate::import::view::{ImportView, ImportViewEvent};
use crate::import::{ImportManuscript, ManuscriptKind, choose_manuscript, file_name, read_manuscript};

impl LonghandApp {
    pub(super) fn show_import_options(&self, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.entity();
        window.open_dialog(cx, move |dialog, _, _| {
            use ManuscriptKind::{Docx, Markdown, Odt, Rtf, Text};
            let scrivener = app.clone();
            let options = v_flex().gap_2()
                .child(Button::new("import-scrivener").label("Scrivener project (.scriv)").on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    scrivener.update(cx, |app, cx| app.on_import_scrivener(&super::ImportScrivener, window, cx));
                }))
                .children([Docx, Odt, Rtf, Markdown, Text].into_iter().map(|kind| {
                    let app = app.clone();
                    Button::new(kind.label()).debug_selector(move || kind.label().to_owned())
                        .label(kind.label()).on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            app.update(cx, |app, cx| app.choose_import(Some(kind), window, cx));
                        })
                }));
            dialog.title("What would you like to import?").w(px(380.)).child(options)
        });
    }

    pub(super) fn on_welcome_import(&mut self, _: &ImportManuscript, window: &mut Window, cx: &mut Context<Self>) {
        self.choose_import(None, window, cx);
    }

    fn choose_import(&mut self, kind: Option<ManuscriptKind>, window: &mut Window, cx: &mut Context<Self>) {
        let file = choose_manuscript(kind, cx);
        cx.spawn_in(window, async move |this, cx| {
            let result = file.await;
            this.update_in(cx, |this, window, cx| match result {
                Ok(Some(path)) => this.preview_manuscript_from(path, window, cx),
                Ok(None) => {}
                Err(message) => this.show_error(message, cx),
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn preview_manuscript_from(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = file_name(&path);
        self.manual = None;
        self.forward.clear();
        self.settings = None;
        self.show_info(format!("Reading {name}…"), cx);
        let task = cx.background_spawn(async move {
            let result = read_manuscript(&path);
            (path, result)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (path, result) = task.await;
            this.update_in(cx, |this, window, cx| {
                if matches!(this.screen, Screen::Welcome) {
                    this.show_info(String::new(), cx);
                    match result {
                        Ok(doc) => this.preview_manuscript(path, doc, window, cx),
                        Err(e) => this.show_error(format!("Couldn't read {name}: {e}"), cx),
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn preview_manuscript(&mut self, path: PathBuf, doc: SourceDoc, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(|cx| ImportView::new(file_name(&path), doc, None, window, cx));
        let subscription = cx.subscribe_in(&view, window, move |this, view, event, window, cx| match event {
            ImportViewEvent::Import => {
                let title = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                this.ask_where_to_import(&path, title, view.read(cx).plan().clone(), window, cx);
            }
            ImportViewEvent::Cancel => {
                this.manuscript = None;
                this.error = None;
                this.focus.focus(window, cx);
                cx.notify();
            }
        });
        view.read(cx).focus_handle(cx).focus(window, cx);
        self.manuscript = Some((view, subscription));
        cx.notify();
    }

    pub(super) fn render_preview(&self, view: &Entity<ImportView>, cx: &App) -> AnyElement {
        v_flex()
            .size_full()
            .children(self.info.clone().map(|text| div().p_2().text_color(cx.theme().muted_foreground).child(text)))
            .children(self.error.clone().map(|text| div().p_2().text_color(cx.theme().danger).child(text)))
            .child(div().flex_1().min_h_0().child(view.clone()))
            .into_any_element()
    }

    /// Give the keyboard back to a preview after leaving Settings or Help.
    pub(super) fn focus_welcome(&self, window: &mut Window, cx: &mut App) {
        if let Some((view, _)) = &self.manuscript {
            view.read(cx).focus_handle(cx).focus(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
    }
}
