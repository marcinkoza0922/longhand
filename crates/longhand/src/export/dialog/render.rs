//! Drawing the Export dialog: the formats beside the options for the one
//! chosen (PDF layout, manuscript format, cover).

use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::export::{Format, ManuscriptFont, PageSize};

use super::super::{CONTEXT, PdfLayout, Trim, format_note, is_manuscript};
use super::{ExportDialog, ExportEvent};
use crate::sheet::form_row;

impl ExportDialog {
    fn render_formats(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let selected = self.formats.iter().position(|f| *f == self.format);
        let radios = self.formats.iter().map(|format| {
            Radio::new(SharedString::from(format!("format-{}", format.extension()))).label(format.label()).child(
                div().text_xs().text_color(muted).child(format!(".{} · {}", format.extension(), format_note(*format))),
            )
        });
        let formats = self.formats.clone();
        v_flex().w(px(320.)).flex_none().gap_2().child(heading("Format", cx)).child(
            RadioGroup::vertical("export-format").selected_index(selected).children(radios).on_click(cx.listener(
                move |this, ix: &usize, _, cx| {
                    if let Some(format) = formats.get(*ix) {
                        this.set_format(*format, cx);
                    }
                },
            )),
        )
    }

    fn render_options(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let note = |text: SharedString| div().text_xs().text_color(muted).child(text);
        let summary = self.summary(cx);
        let scenes = form_row("Scenes", cx).child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().w(px(200.)).child(Select::new(&self.filter).small().menu_width(px(200.))))
                .child(div().debug_selector(|| "export-summary".into()).text_sm().child(summary)),
        );
        let mut column = v_flex().flex_1().min_w_0().gap_3().child(heading("Options", cx));
        if self.preview(cx).id.is_some() {
            column = column.child(form_row("Manuscript", cx).child(
                div().flex_1().min_w_0().child(Select::new(&self.selector).small().menu_width(px(320.)))
            ));
        }
        column = column.child(scenes);
        if self.format == Format::Pdf {
            column = column.child(self.render_pdf_layout(cx));
        }
        if is_manuscript(self.format, self.pdf_layout) {
            column = column.child(self.render_manuscript(cx));
        }
        if is_manuscript(self.format, self.pdf_layout) {
            column = column.child(
                RadioGroup::horizontal("draft-layout")
                    .selected_index(Some(usize::from(self.draft)))
                    .child(Radio::new("standard").label("Standard manuscript"))
                    .child(Radio::new("draft").label("Draft formatting"))
                    .on_click(cx.listener(|this, i: &usize, _, cx| {
                        this.draft = *i == 1;
                        cx.notify();
                    })),
            );
        }
        if is_manuscript(self.format, self.pdf_layout) && !self.draft {
            column = column.child(note("Uses binder titles and # between scenes. Keeps emphasis and small caps. Uses manuscript typography and omits colors, highlights, underlines and strikeout.".into()));
        } else {
            let info = match self.format {
                Format::Pdf => "Uses bundled fonts only. Missing faces fall back to Libertinus Serif.",
                Format::Epub => "Readers may override fonts, colors and spacing. Fonts are not embedded.",
                Format::Markdown => {
                    "Writes resolved styles as bracketed spans. Other readers may ignore their attributes."
                }
                Format::Docx | Format::Odt => {
                    "Uses draft styles on manuscript pages. The reader needs the requested fonts."
                }
            };
            column = column.child(note(self.preview(cx).example(self.min_status(cx)).into()));
            column = column.child(note(info.into())).child(
                RadioGroup::horizontal("private")
                    .selected_index(Some(usize::from(self.highlights)))
                    .child(Radio::new("private-off").label("Omit highlights"))
                    .child(Radio::new("private-on").label("Include highlights"))
                    .on_click(cx.listener(|this, i: &usize, _, cx| {
                        this.highlights = *i == 1;
                        cx.notify();
                    })),
            );
        }
        match self.format {
            Format::Epub => column.child(self.render_cover(cx)),
            Format::Markdown => column.child(note(
                "One Markdown file with the chapters as headings and the scenes' prose as written, which Pandoc can \
                 turn into other formats."
                    .into(),
            )),
            Format::Docx | Format::Odt | Format::Pdf => column,
        }
    }

    fn render_pdf_layout(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let layouts = [PdfLayout::Book, PdfLayout::Manuscript];
        let layout = form_row("Layout", cx).child(
            RadioGroup::horizontal("pdf-layout")
                .pt(px(4.))
                .selected_index(layouts.iter().position(|l| *l == self.pdf_layout))
                .child(Radio::new("pdf-layout-book").label("Book"))
                .child(Radio::new("pdf-layout-manuscript").label("Manuscript"))
                .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                    if let Some(&value) = layouts.get(*ix) {
                        this.pdf_layout = value;
                    }
                    cx.notify();
                })),
        );
        let mut rows = v_flex().gap_3().child(layout);
        if self.pdf_layout == PdfLayout::Book {
            let trims = [Trim::Digest, Trim::A5];
            rows = rows.child(
                form_row("Page", cx).child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            RadioGroup::horizontal("pdf-trim")
                                .pt(px(4.))
                                .selected_index(trims.iter().position(|t| *t == self.trim))
                                .child(Radio::new("trim-digest").label("5.5 × 8.5 in"))
                                .child(Radio::new("trim-a5").label("A5"))
                                .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                                    if let Some(&value) = trims.get(*ix) {
                                        this.trim = value;
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child("A reading copy: Libertinus Serif, running heads, each chapter on a new page."),
                        ),
                ),
            );
        }
        rows
    }

    fn render_manuscript(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let pages = [PageSize::Letter, PageSize::A4];
        let fonts = [ManuscriptFont::Times, ManuscriptFont::Courier];
        let page = form_row("Paper", cx).child(
            RadioGroup::horizontal("manuscript-page")
                .pt(px(4.))
                .selected_index(pages.iter().position(|p| *p == self.page))
                .child(Radio::new("page-letter").label("Letter"))
                .child(Radio::new("page-a4").label("A4"))
                .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                    if let Some(&value) = pages.get(*ix) {
                        this.page = value;
                    }
                    cx.notify();
                })),
        );
        let font = form_row("Font", cx).child(
            RadioGroup::horizontal("manuscript-font")
                .pt(px(4.))
                .selected_index(fonts.iter().position(|f| *f == self.font))
                .child(Radio::new("font-times").label("Times New Roman"))
                .child(Radio::new("font-courier").label(if self.format == Format::Pdf {
                    "Courier Prime"
                } else {
                    "Courier New"
                }))
                .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                    if let Some(&value) = fonts.get(*ix) {
                        this.font = value;
                    }
                    cx.notify();
                })),
        );
        let name = form_row("Name", cx).child(div().flex_1().child(Input::new(&self.legal_name).small()));
        let contact = form_row("Contact", cx).child(
            v_flex().flex_1().min_w_0().gap_1().child(Textarea::new(&self.contact).small()).child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Top left of the cover page. Shared across projects. ")
                    .child(div().id("contact-settings").text_color(cx.theme().link).cursor_pointer()
                        .hover(|link| link.underline()).child("Close Export and open Settings")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ExportEvent::ContactSettings)))),
            ),
        );
        v_flex().gap_3().child(page).child(font).child(name).child(contact)
    }

    fn render_cover(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let picker = crate::export::cover::control(
            self.preview(cx).cover.as_ref().map(|(name, path)| (name.as_str(), path.as_path())), false,
            cx.listener(|this, _, _, cx| {
                crate::export::cover::choose(this.root.clone(), cx, |this, result, cx| match result {
                    Ok(path) => cx.emit(ExportEvent::Cover(Some(path))),
                    Err(e) => this.cover_changed(Err(e), cx),
                });
            }),
            cx.listener(|_, _, _, cx| cx.emit(ExportEvent::Cover(None))),
            cx,
        );
        form_row("Cover", cx).child(v_flex().gap_1().child(picker)
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child("Saved for this manuscript immediately."))
            .children(self.cover_error.clone().map(|e| div().text_xs().text_color(cx.theme().danger).child(e))))
    }
}

fn heading(text: &'static str, cx: &App) -> Div {
    div().text_xs().font_semibold().text_color(cx.theme().muted_foreground).child(text.to_uppercase())
}

impl Render for ExportDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        h_flex()
            .id("export-dialog")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_help))
            .items_start()
            // As tall as the tallest options, so the dialog doesn't jump.
            .min_h(px(320.))
            .gap_4()
            .child(v_flex().w(px(320.)).flex_none().gap_3()
                .child(self.render_formats(cx))
                .child(v_flex().gap_1()
                    .child(heading("Save snapshot", cx))
                    .child(Input::new(&self.snapshot).small())
                    .child(div().text_xs().text_color(cx.theme().muted_foreground)
                        .child("Name the whole project in History if this export succeeds. Includes scenes outside the filter."))))
            .child(div().w(px(1.)).flex_none().self_stretch().bg(border))
            .child(self.render_options(cx))
    }
}
