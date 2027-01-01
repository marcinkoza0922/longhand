//! The visible selection is also the input to the file writer. Only a
//! change to a reader-facing option invalidates a rendered PDF.

use std::sync::Arc;

use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::*;
use longhand_core::export::Format;
use longhand_core::manuscript::sample::Sample;

use super::{ExportDialog, Filter, Request};
use crate::export::Proof;
use crate::workspace::format_count;

#[derive(Default)]
pub(super) struct PreviewState {
    request: Option<Request>,
    pub(super) proof: Option<Proof>,
    error: Option<String>,
    #[cfg(feature = "pdf")]
    task: Option<Task<()>>,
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
        if let Err(e) = &request.edition {
            return Err(e.clone());
        }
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
        #[cfg(feature = "pdf")]
        {
            self.page_view.cancel();
            if request.format != Format::Pdf {
                self.page_view = Default::default();
            }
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
                if request.edition.as_ref().is_ok_and(Option::is_some) {
                    cx.background_executor().timer(std::time::Duration::from_millis(180)).await;
                }
                let result = cx
                    .background_spawn(async move { longhand_pdf::preview(&sample.book, &request.pdf_layout()) })
                    .await;
                // Closing the dialog or changing the settings cancels this task.
                this.update(cx, |this, cx| match result {
                    Ok(pdf) => {
                        if let Some(proof) = &mut this.preview_state.proof {
                            proof.pdf = Some(Arc::new(pdf));
                        }
                        this.set_page(this.page_view.index, cx);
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
        if proof.request.format == Format::Pdf && (proof.pdf.is_none() || self.page_view.pending()) {
            self.message = Some("Check the finished PDF preview before exporting.".into());
            cx.notify();
            return None;
        }
        proof.request = self.request(cx);
        Some(proof)
    }

    #[cfg(feature = "pdf")]
    pub(super) fn pdf(&self) -> Option<&Arc<longhand_pdf::Preview>> {
        self.preview_state.proof.as_ref()?.pdf.as_ref()
    }

    pub(crate) fn source_changed(&mut self, cx: &mut Context<Self>) {
        self.preview_state = PreviewState::default();
        cx.notify();
    }

    pub(super) fn render_preview(&self, _height: Pixels, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let note = |s: String| div().text_color(muted).child(s);
        let mut column = v_flex().gap_2().text_xs().min_w_0().flex_none();
        if let Some(error) = &self.preview_state.error {
            column = column.child(div().text_color(cx.theme().danger).child(error.clone()));
        } else if let Some(proof) = &self.preview_state.proof {
            let (sample, request) = (&proof.sample, &proof.request);
            let mut choices = vec![Filter::label(request.min_status).to_owned()];
            if !request.chapters.is_empty() {
                choices.push(format!("Chapters {}", request.chapters));
            }
            if !request.limit.is_empty() {
                choices.push(format!("Up to {} words", request.limit));
            }
            let mut exclusions = Vec::new();
            let mut excluded = |n, name: &str, why: &str| {
                if n > 0 {
                    let suffix = if n == 1 { "" } else { "s" };
                    exclusions.push(format!("{} {name}{suffix} {why}", format_count(n)));
                }
            };
            excluded(sample.unselected, "chapter", "outside the selection");
            excluded(sample.filtered, "scene", "below the selected status");
            excluded(sample.empty, "scene", "without text");
            column = column
                .child(div().text_sm().font_semibold().child(sample.book.title.clone()))
                .child(div().debug_selector(|| "export-summary".into()).text_sm().child(format!("Export · {}", self.summary(cx))))
                .child(note(choices.join(" · ")))
                .child(note("This count includes headings within scenes and excludes generated titles, breaks and footnotes. It can differ from the status bar.".into())
                    .debug_selector(|| "export-count-note".into()));
            if !exclusions.is_empty() {
                column = column.child(note(exclusions.join(" · ")));
            }
            for chapter in &sample.book.chapters {
                for scene in chapter.written_scenes() {
                    for (index, block) in scene.blocks.iter().enumerate() {
                        let longhand_core::manuscript::Block::Paragraph(items) = block else { continue };
                        let Some(p) = longhand_core::draft::output::paragraph(items) else { continue };
                        let reason = if request.standard() && (p.get("keep").is_some() || p.on("reveal") || p.on("shape")) {
                            "Standard manuscript layout omits paragraph layout choices."
                        } else if request.format == Format::Markdown && (p.get("keep").is_some() || p.on("reveal") || p.on("shape")) {
                            "Markdown keeps the instructions. Page layout depends on the reader."
                        } else if request.format != Format::Pdf && p.on("reveal") {
                            "Reveal after page turn requests a page break. The reader controls facing pages."
                        } else {
                            continue;
                        };
                        column = column.child(note(format!("{} · Paragraph {} · {reason}", scene.id, index + 1)));
                    }
                }
            }
            if request.format == Format::Epub {
                for (id, opening) in sample.book.navigation.openings() {
                    if *opening == longhand_core::structure::Opening::Recto {
                        column = column.child(note(format!("“{id}” starts on a new page. EPUB readers control which side it opens on.")));
                    }
                }
            }
            if sample.stopped {
                let status = if sample.chapters.last().is_some_and(|c| c.partial) {
                    "Word limit reached · Partial final chapter"
                } else {
                    "Word limit reached · Ends between chapters"
                };
                column = column.child(div().text_color(cx.theme().warning).child(status));
            }
        }
        #[cfg(feature = "pdf")]
        if self.format == Format::Pdf {
            column = column.child(self.pages(self.preview_state.error.is_some(), _height - px(110.), cx));
        }
        if self.preview_state.error.is_some() {
            return column;
        }
        let Some(proof) = &self.preview_state.proof else { return column };
        let sample = &proof.sample;
        let book = &sample.book;
        let request = &proof.request;
        if request.highlights && request.edition.as_ref().is_ok_and(Option::is_some) {
            column = column.child(div().text_color(cx.theme().warning).child("This copy includes text background colors."));
        }
        let contact = &request.manuscript.contact;
        let block = std::iter::once(&contact.legal_name)
            .chain(&contact.lines)
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        column = column
            .child(note(format!("Byline · {}", if book.byline.is_empty() { "None" } else { &book.byline })))
            .child(note(if block.is_empty() { "No contact block".into() } else { block }));
        let cover = if request.format == Format::Epub {
            self.preview(cx).cover.as_ref().map_or("No cover image", |(name, _)| name.as_str())
        } else {
            "No cover image"
        };
        column = column.child(note(cover.into()));
        column = column.child(note("Comments, suggestions and cuts stay private.".into()));
        if !sample.draft_marks.is_empty() {
            column = column.child(
                div().debug_selector(|| "export-draft-marks".into()).text_color(cx.theme().warning)
                    .child(format!("This export includes {}.", sample.draft_marks.summary())),
            );
        }
        if self.format != Format::Pdf {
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
        column = column.child(super::render::heading("Included in reading order", cx));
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
            // Continue has a source scene but no new printed scene or marker.
            let mut printed = source.scenes.iter().skip(1);
            for scene in &chapter.scenes {
                if let Some(marker) = &scene.marker {
                    let text = if marker.is_empty() { "blank space" } else { marker.as_str() };
                    let custom = printed.next().and_then(|s| s.marker.as_deref()).unwrap_or(&book.scene_break);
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
