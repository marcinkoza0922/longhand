//! Independent, device-local export presets. Ordinary exports always
//! reopen on the full manuscript with the project's status filter.

use gpui_kit::component::button::Button;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::*;
use longhand_core::export::{Format, ManuscriptFont, PageSize};
use longhand_core::scene::DocumentStatus;

use super::{ExportDialog, ExportEvent, PdfLayout, Trim, format_from_key};
use crate::config::{ExportConfig, FontConfig, PageConfig};
use crate::ui_state::{ExportPreset, ExportState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Preset {
    General,
    Submission,
    Beta,
}

impl Preset {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::General => "Manuscript",
            Self::Submission => "Submission",
            Self::Beta => "Beta reader",
        }
    }
}

impl ExportDialog {
    fn current(&self, cx: &App) -> ExportPreset {
        ExportPreset {
            format: self.format.extension().to_owned(),
            layout: self.pdf_layout.key().to_owned(),
            trim: self.trim.key().to_owned(),
            draft: self.draft,
            embed_images: self.embed_images,
            highlights: self.highlights,
            contact: self.include_contact,
            font: match self.font {
                ManuscriptFont::Courier => FontConfig::Courier,
                ManuscriptFont::Times => FontConfig::Times,
            },
            page: match self.page {
                PageSize::A4 => PageConfig::A4,
                PageSize::Letter => PageConfig::Letter,
            },
            min_status: self.min_status(cx),
            chapters: self.chapters.read(cx).value().to_string(),
            limit: self.limit.read(cx).value().to_string(),
        }
    }

    pub fn remember(&self, state: &mut ExportState, cx: &App) {
        let choice = self.current(cx);
        state.submission.clone_from(&self.state.submission);
        state.beta.clone_from(&self.state.beta);
        match self.preset {
            Preset::General => {
                state.format = Some(choice.format);
                state.pdf_layout = Some(choice.layout);
                state.trim = Some(choice.trim);
            }
            Preset::Submission => state.submission = Some(choice),
            Preset::Beta => state.beta = Some(choice),
        }
    }

    pub(crate) fn select_preset(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&next) = PRESETS.get(index) else { return };
        if self.preset == next {
            return;
        }
        let mut state = self.state.clone();
        self.remember(&mut state, cx);
        self.state = state;
        self.preset = next;
        let saved = match next {
            Preset::General => None,
            Preset::Submission => self.state.submission.as_ref(),
            Preset::Beta => self.state.beta.as_ref(),
        };
        let beta = next == Preset::Beta;
        self.format = saved.and_then(|p| format_from_key(&p.format)).unwrap_or_else(|| match next {
            Preset::General => self.state.format.as_deref().and_then(format_from_key).unwrap_or(Format::Docx),
            Preset::Beta if cfg!(feature = "pdf") => Format::Pdf,
            Preset::Beta | Preset::Submission => Format::Docx,
        });
        self.pdf_layout = saved.and_then(|p| PdfLayout::from_key(&p.layout)).unwrap_or_else(|| match next {
            Preset::General => self.state.pdf_layout.as_deref().and_then(PdfLayout::from_key).unwrap_or_default(),
            Preset::Submission => PdfLayout::Manuscript,
            Preset::Beta => PdfLayout::Book,
        });
        self.trim = saved
            .and_then(|p| Trim::from_key(&p.trim))
            .or_else(|| self.state.trim.as_deref().and_then(Trim::from_key))
            .unwrap_or_default();
        self.draft = saved.map_or(beta, |p| p.draft);
        self.embed_images = saved.is_some_and(|p| p.embed_images);
        self.highlights = saved.is_some_and(|p| p.highlights);
        self.include_contact = saved.map_or(!beta, |p| p.contact);
        let config = saved.map(|p| ExportConfig { page: Some(p.page), font: p.font, ..Default::default() });
        let config = config.as_ref().unwrap_or(&self.config);
        self.page = config.page();
        self.font = config.font();
        let status = saved.map_or(self.include, |p| p.min_status).filter(|s| *s != DocumentStatus::Idea);
        self.filter.update(cx, |field, cx| field.set_selected_value(&status, window, cx));
        self.chapters.update(cx, |field, cx| field.set_value(saved.map_or("", |p| &p.chapters).to_owned(), window, cx));
        self.limit.update(cx, |field, cx| field.set_value(saved.map_or("", |p| &p.limit).to_owned(), window, cx));
        self.message = None;
        cx.notify();
    }

    pub(super) fn render_presets(&self, cx: &mut Context<Self>) -> Div {
        let group = RadioGroup::horizontal("presets")
            .selected_index(PRESETS.iter().position(|&p| p == self.preset))
            .children(PRESETS.into_iter().map(|p| Radio::new(p.label()).label(p.label())))
            .on_click(cx.listener(|this, i: &usize, window, cx| this.select_preset(*i, window, cx)));
        let mut row = h_flex().gap_3().child(group);
        if self.preset != Preset::General {
            row = row.child(
                Button::new("save-preset")
                    .small()
                    .outline()
                    .label("Save preset")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ExportEvent::SavePreset))),
            );
        }
        row
    }
}

const PRESETS: [Preset; 3] = [Preset::General, Preset::Submission, Preset::Beta];
