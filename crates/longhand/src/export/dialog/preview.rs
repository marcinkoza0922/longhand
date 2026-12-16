//! The visible selection is also the input to the file writer. Only a
//! change to a reader-facing option invalidates a rendered PDF.

use std::sync::Arc;

use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::*;
use longhand_core::export::Format;
use longhand_core::manuscript::sample::Sample;

use super::{ExportDialog, Request};
use crate::export::Proof;
use crate::workspace::format_count;

#[derive(Default)]
pub(super) struct PreviewState {
    request: Option<Request>,
    proof: Option<Proof>,
    error: Option<String>,
    #[cfg(feature = "pdf")]
    task: Option<Task<()>>,
    #[cfg(feature = "pdf")]
    page: usize,
    #[cfg(feature = "pdf")]
    image: Option<Arc<Image>>,
}

impl ExportDialog {
    fn reader_request(&self, cx: &App) -> Request {
        let mut r = self.request(cx);
        r.record = false;
        r.snapshot = None;
        r
    }

    pub(super) fn sample(&self, cx: &App) -> Result<Arc<Sample>, String> {
        let request = self.reader_request(cx);
        if self.preview_state.request.as_ref().is_some_and(|r| r.same_selection(&request))
            && let Some(proof) = &self.preview_state.proof
        {
            return Ok(proof.sample.clone());
        }
        let workspace = self.workspace.upgrade().ok_or("This project has closed.")?;
        request.sample(workspace.read(cx).project()).map(Arc::new)
    }

    pub(super) fn refresh_preview(&mut self, cx: &mut Context<Self>) {
        let request = self.reader_request(cx);
        if self.preview_state.request.as_ref() == Some(&request) {
            return;
        }
        let sample = self.sample(cx);
        self.preview_state = PreviewState { request: Some(request.clone()), ..Default::default() };
        let sample = match sample {
            Ok(sample) => sample,
            Err(e) => {
                self.preview_state.error = Some(e);
                return;
            }
        };
        self.preview_state.proof = Some(Proof::new(request.clone(), sample.clone()));
        #[cfg(feature = "pdf")]
        if request.format == Format::Pdf {
            self.preview_state.task = Some(cx.spawn(async move |this, cx| {
                let result = cx
                    .background_spawn(async move { longhand_pdf::preview(&sample.book, &request.pdf_layout()) })
                    .await;
                // Closing the dialog or changing the settings cancels this task.
                this.update(cx, |this, cx| match result {
                    Ok(pdf) => {
                        if let Some(proof) = &mut this.preview_state.proof {
                            proof.pdf = Some(Arc::new(pdf));
                        }
                        this.set_page(0, cx);
                    }
                    Err(e) => {
                        this.preview_state.error = Some(e);
                        cx.notify();
                    }
                })
                .ok();
            }));
        }
    }

    pub(crate) fn confirmed(&mut self, cx: &mut Context<Self>) -> Option<Proof> {
        if self.preview_state.request.as_ref() != Some(&self.reader_request(cx)) {
            self.message = Some("The selection changed. Check the preview and choose Export again.".into());
            cx.notify();
            return None;
        }
        let mut proof = self.preview_state.proof.clone()?;
        #[cfg(feature = "pdf")]
        if proof.request.format == Format::Pdf && proof.pdf.is_none() {
            self.message = Some("Check the finished PDF preview before exporting.".into());
            cx.notify();
            return None;
        }
        proof.request = self.request(cx);
        Some(proof)
    }

    #[cfg(feature = "pdf")]
    fn set_page(&mut self, index: usize, cx: &mut Context<Self>) {
        let state = &mut self.preview_state;
        if let Some(pdf) = state.proof.as_ref().and_then(|proof| proof.pdf.as_ref())
            && let Some(svg) = pdf.page(index)
        {
            state.page = index;
            state.image = Some(Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes())));
            cx.notify();
        }
    }

    #[cfg(feature = "pdf")]
    fn pages(&self, cx: &mut Context<Self>) -> Div {
        use gpui_kit::component::button::{Button, ButtonVariants as _};
        use gpui_kit::component::{Disableable as _, Sizable as _, h_flex};
        let state = &self.preview_state;
        let Some(pdf) = state.proof.as_ref().and_then(|proof| proof.pdf.as_ref()) else {
            return div().child("Laying out PDF pages…");
        };
        let current = state.page;
        let last = pdf.count().saturating_sub(1);
        let button = |label: &'static str, index: usize| {
            Button::new(label)
                .small()
                .ghost()
                .label(label)
                .disabled(index == current)
                .on_click(cx.listener(move |this, _, _, cx| this.set_page(index, cx)))
        };
        let controls = h_flex()
            .justify_between()
            .child(button("First", 0))
            .child(button("‹", current.saturating_sub(1)))
            .child(format!("{} of {}", current + 1, pdf.count()))
            .child(button("›", (current + 1).min(last)))
            .child(button("Last", last));
        v_flex().gap_1().child(controls).children(
            state
                .image
                .clone()
                .map(|image| img(image).object_fit(ObjectFit::Contain).bg(white()).w_full().h(px(440.)).flex_none()),
        )
    }

    pub(super) fn render_preview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let note = |s: String| div().text_color(muted).child(s);
        let mut column = v_flex().gap_2().text_xs().min_w_0().flex_none();
        if let Some(error) = &self.preview_state.error {
            return column.child(div().text_color(cx.theme().danger).child(error.clone()));
        }
        let Some(proof) = &self.preview_state.proof else { return column };
        let sample = &proof.sample;
        let book = &sample.book;
        let request = &proof.request;
        let contact = &request.manuscript.contact;
        let block = std::iter::once(&contact.legal_name)
            .chain(&contact.lines)
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        column = column
            .child(div().text_sm().font_semibold().child(book.title.clone()))
            .child(div().debug_selector(|| "export-summary".into()).text_sm().child(self.summary(cx)))
            .child(note(format!("Byline · {}", if book.byline.is_empty() { "None" } else { &book.byline })))
            .child(note(if block.is_empty() { "No contact block".into() } else { block }));
        let cover = if request.format == Format::Epub {
            self.preview(cx).cover.as_ref().map_or("No cover image", |(name, _)| name.as_str())
        } else {
            "No cover image"
        };
        column = column.child(note(cover.into()));
        if sample.stopped {
            let status = if sample.chapters.last().is_some_and(|c| c.partial) {
                "Word limit reached · Partial final chapter"
            } else {
                "Word limit reached · Ends between chapters"
            };
            column = column.child(div().text_color(cx.theme().warning).child(status));
        }
        if self.format == Format::Pdf {
            #[cfg(feature = "pdf")]
            {
                column = column.child(self.pages(cx));
            }
        } else {
            column = column.child(note("Approximate layout · Line and page breaks depend on the reader.".into()));
        }
        if sample.prose().next().is_some() {
            let opening = sample.prose().take(2).map(|p| p.with_marks()).collect::<Vec<_>>();
            let mut ending = sample.prose().rev().take(2).map(|p| p.with_marks()).collect::<Vec<_>>();
            ending.reverse();
            column = column
                .child(super::render::heading("Opening", cx))
                .child(div().text_sm().child(opening.join("\n")))
                .child(super::render::heading("Ending", cx))
                .child(div().text_sm().child(ending.join("\n")));
        } else {
            column = column.child(div().text_color(cx.theme().warning).child("No written scenes in this selection."));
        }
        column = column
            .child(note(format!("Counts scene text and headings. Excludes generated titles, breaks and {} footnotes.", book.notes.len())))
            .child(note(format!("{} chapters outside the selection · {} scenes filtered by status · {} empty. Comments, suggestions, cuts and revision marks stay private.", sample.unselected, sample.filtered, sample.empty)))
            .child(super::render::heading("Included in reading order", cx));
        for (chapter, source) in sample.chapters.iter().zip(&book.chapters) {
            for part in &chapter.divisions {
                column = column.child(div().font_semibold().child(part.clone()));
            }
            let title = if chapter.heading.is_empty() { "No visible heading" } else { &chapter.heading };
            let label = if chapter.partial { " · Partial" } else { "" };
            column =
                column.child(div().font_semibold().child(format!("{} · {}{label}", chapter.number, chapter.title)));
            if title != chapter.title {
                column = column.child(note(format!("Heading · {title}")));
            }
            if request.standard() && source.opening.is_some() {
                column =
                    column.child(note(format!("Replaces template heading “{}” with binder title.", source.heading())));
            }
            for (scene, original) in chapter.scenes.iter().zip(&source.scenes) {
                if let Some(marker) = &scene.marker {
                    let text = if marker.is_empty() { "blank space" } else { marker.as_str() };
                    let custom = original.marker.as_deref().unwrap_or(&book.scene_break);
                    column = column.child(note(if request.standard() && marker != custom {
                        format!("Break · # replaces “{custom}”")
                    } else {
                        format!("Break · {text}")
                    }));
                }
                column =
                    column.child(div().pl_2().child(format!("{} · {} words", scene.title, format_count(scene.words))));
            }
        }
        column
    }
}
