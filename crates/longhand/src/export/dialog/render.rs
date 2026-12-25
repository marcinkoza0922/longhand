//! Drawing the Export dialog: the formats beside the options for the one
//! chosen (PDF layout, manuscript format, cover).

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::export::{Format, ManuscriptFont, PageSize};

use super::super::{CONTEXT, PdfLayout, Trim, format_note, is_manuscript};
use super::{ExportDialog, ExportEvent};
use crate::sheet::form_row;

impl ExportDialog {
    fn render_formats(&self, wide: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let selected = self.formats.iter().position(|f| *f == self.format);
        let radios = self.formats.iter().map(|format| {
            let radio = Radio::new(SharedString::from(format!("format-{}", format.extension())));
            if wide {
                radio.label(format.label()).child(
                    div()
                        .min_w_0()
                        .whitespace_normal()
                        .text_xs()
                        .text_color(muted)
                        .child(format!(".{} · {}", format.extension(), format_note(*format))),
                )
            } else {
                radio.label(format.extension().to_uppercase()).accessibility_label(format.label()).tooltip(format.label())
            }
        });
        let formats = self.formats.clone();
        let group = if wide { RadioGroup::vertical("export-format") } else { RadioGroup::horizontal("export-format") };
        v_flex().flex_none().gap_2().child(heading("Format", cx)).child(
            group.selected_index(selected).children(radios).on_click(cx.listener(
                move |this, ix: &usize, _, cx| {
                    if let Some(format) = formats.get(*ix) {
                        this.set_format(*format, cx);
                    }
                },
            )),
        ).children((!wide).then(|| div().text_xs().text_color(muted).child(format_note(self.format))))
    }

    fn render_options(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let note = |text: SharedString| div().text_xs().text_color(muted).child(text);
        let scenes = form_row("Scenes", cx).child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().w(px(200.)).child(Select::new(&self.filter).small().menu_width(px(200.)))),
        );
        let mut column = v_flex().flex_1().min_w_0().gap_3()
            .child(heading("Options", cx).debug_selector(|| "export-options-title".into()));
        if self.preview(cx).id.is_some() {
            column = column.child(form_row("Manuscript", cx).child(
                div().flex_1().min_w_0().child(Select::new(&self.selector).small().menu_width(px(320.)))
            ));
        }
        column = column.child(scenes)
            .child(form_row("Chapters", cx).child(div().flex_1().child(Input::new(&self.chapters).small())))
            .child(form_row("Word limit", cx).child(div().flex_1().child(Input::new(&self.limit).small())));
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
            column = column.child(note("Uses binder titles and # between scenes. Keeps emphasis and small caps. Uses manuscript typography and omits colors, text backgrounds, underlines and strikeout.".into()));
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
            column = column.child(note(info.into())).child(
                Checkbox::new("private-highlights")
                    .label("Include text backgrounds")
                    .checked(self.highlights)
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        this.highlights = *on;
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
            #[cfg(feature = "pdf")]
            { rows = rows.child(self.edition_list(cx)); }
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
            v_flex().flex_1().min_w_0().gap_1().child(
                div().debug_selector(|| "export-contact".into()).child(Textarea::new(&self.contact).small())
            ).child(
                v_flex().items_start().gap_1()
                    .child(div().text_xs().text_color(muted).child("Top left of the cover page. Shared across projects."))
                    // Enter normally confirms the whole dialog. Limit this override
                    // to the focused Settings button.
                    .child(div()
                        .capture_action(cx.listener(|_, _: &gpui_base::actions::Confirm, _, cx| {
                            cx.stop_propagation();
                            cx.emit(ExportEvent::ContactSettings);
                        }))
                        .capture_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                            if event.keystroke.key == "space" && event.keystroke.modifiers == Modifiers::none() {
                                cx.stop_propagation();
                                cx.emit(ExportEvent::ContactSettings);
                            }
                        }))
                        .child(Button::new("contact-settings").ghost().small()
                            .label("Close Export and open Settings")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ExportEvent::ContactSettings))))),
            ),
        );
        let toggle = Checkbox::new("include-contact").label("Include contact block").checked(self.include_contact)
            .on_click(cx.listener(|this, value: &bool, _, cx| { this.include_contact = *value; cx.notify(); }));
        let rows = v_flex().gap_3().child(page).child(font).child(toggle);
        if self.include_contact { rows.child(name).child(contact) } else { rows }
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

pub(super) fn heading(text: &'static str, cx: &App) -> Div {
    div().text_xs().font_semibold().text_color(cx.theme().muted_foreground).child(text.to_uppercase())
}

impl Render for ExportDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh_preview(cx);
        let border = cx.theme().border;
        let height = (window.viewport_size().height * 0.62).min(px(620.));
        let wide = window.viewport_size().width >= px(1050.);
        let (settings, width, id) = self.settings_panel(wide, cx);
        let controls = div().relative().min_h_0()
            .child(v_flex().id(id).size_full().overflow_y_scroll().track_scroll(&self.options_scroll).pr_3().child(settings))
            .child(Scrollbar::vertical(&self.options_scroll).mode(ScrollbarMode::Always));
        let preview = div().relative().min_w_0().min_h_0().flex_1()
            .child(v_flex().id("export-preview").size_full().gap_2()
                .overflow_y_scroll().track_scroll(&self.preview_scroll).pr_3()
                .child(heading("Preview", cx)).child(self.render_preview(height, cx)))
            .child(Scrollbar::vertical(&self.preview_scroll).mode(ScrollbarMode::Always));
        let body = if window.viewport_size().width >= px(800.) {
            h_flex().h(height).items_start().gap_3()
                .child(controls.h_full().w(px(width)).flex_none())
                .child(div().w(px(1.)).self_stretch().bg(border))
                .child(preview.h_full())
        } else {
            v_flex().h(height).gap_2().child(controls.h(height * 0.55).flex_none()).child(preview)
        };
        v_flex()
            .id("export-dialog")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_help))
            .gap_3()
            .child(self.render_presets(cx))
            .children(self.message.clone().map(|m| div().text_sm().text_color(cx.theme().warning).child(m)))
            .child(body)
    }
}

impl ExportDialog {
    fn settings_panel(&self, wide: bool, cx: &mut Context<Self>) -> (Div, f32, &'static str) {
        #[cfg(feature = "pdf")]
        if let Some(editor) = self.designer(cx) {
            return (editor.render(&self.preview(cx).title, cx), 377., "print-options");
        }
        let border = cx.theme().border;
        let snapshot = v_flex().flex_none().gap_3()
            .child(heading("Save snapshot", cx))
            .child(Input::new(&self.snapshot).small())
            .child(Checkbox::new("record-export").label("Keep a record of this export").checked(self.record)
                .on_click(cx.listener(|this, value: &bool, _, cx| { this.record = *value; cx.notify(); })))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(if self.record {
                "Saves the sample and a snapshot in History. Mark it sent there after you send the file."
            } else {
                "A name saves the whole project in History if this export succeeds."
            }));
        let settings = if wide {
            h_flex().items_start().gap_4().flex_none()
                .child(v_flex().w(px(252.)).flex_none().gap_3().child(self.render_formats(true, cx)).child(snapshot))
                .child(div().w(px(1.)).flex_none().self_stretch().bg(border))
                .child(self.render_options(cx))
        } else {
            v_flex().gap_4().flex_none()
                .child(self.render_formats(false, cx))
                .child(div().flex_none().child(self.render_options(cx)))
                .child(snapshot)
        };
        (settings, if wide { 700. } else { 446. }, "export-options")
    }
}
