//! One background scan per open note body, with only the latest edit waiting.

use gpui_kit::component::{ActiveTheme as _, input::TextDecoration};
use gpui_kit::*;
use longhand_core::markdown::web::{self, Format, Occurrence};

use super::{ProseKind, SceneEditor};

#[derive(Default)]
pub(super) struct Analysis {
    revision: u64,
    running: bool,
    pending: Option<SharedString>,
    hits: Vec<Occurrence>,
    #[cfg(test)]
    scans: usize,
}

impl SceneEditor {
    pub(crate) fn enable_web(&mut self, cx: &mut Context<Self>) {
        self.web.get_or_insert_default();
        self.scan_web(cx);
    }

    pub(crate) fn suspend_web(&mut self, cx: &mut Context<Self>) {
        if let Some(web) = &mut self.web {
            web.revision += 1;
            web.pending = None;
            web.hits.clear();
            self.restyle(cx);
        }
    }

    pub(super) fn scan_web(&mut self, cx: &mut Context<Self>) {
        let Some(web) = &mut self.web else { return };
        web.revision += 1;
        web.hits.clear();
        web.pending = Some(self.text.clone());
        self.start_web_scan(cx);
    }

    fn start_web_scan(&mut self, cx: &mut Context<Self>) {
        let Some(web) = &mut self.web else { return };
        if web.running {
            return;
        }
        let Some(text) = web.pending.take() else { return };
        web.running = true;
        #[cfg(test)]
        {
            web.scans += 1;
        }
        let revision = web.revision;
        let format = match self.kind {
            ProseKind::Formatted => Format::Markdown,
            ProseKind::PlainText => Format::Literal,
        };
        let task = cx.background_spawn(async move { web::occurrences(&text, format) });
        cx.spawn(async move |this, cx| {
            let hits = task.await;
            // A closed editor no longer needs the result.
            this.update(cx, |editor, cx| {
                let Some(web) = &mut editor.web else { return };
                web.running = false;
                if revision == web.revision {
                    web.hits = hits;
                    editor.restyle(cx);
                    cx.notify();
                }
                editor.start_web_scan(cx);
            }).ok();
        }).detach();
    }

    pub(super) fn decorate_web(&self, decorations: &mut Vec<TextDecoration>, cx: &App) {
        let Some(web) = &self.web else { return };
        let style = HighlightStyle {
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                color: Some(cx.theme().blue.opacity(0.5)),
                wavy: false,
            }),
            ..Default::default()
        };
        decorations.extend(web.hits.iter().map(|hit| {
            let range = if hit.display.is_empty() { &hit.target.destination } else { &hit.display };
            TextDecoration::new(range.clone(), style)
        }));
    }

    #[cfg(test)]
    pub(crate) fn web_stats(&self) -> (usize, usize) {
        self.web.as_ref().map_or((0, 0), |web| (web.scans, web.hits.len()))
    }
}
