//! Resolve the heading of a chapter and the break before each incoming
//! scene. Read and Export can supply different first included scenes.

use super::{Chapter, Inline};
use crate::draft::Properties;
use crate::scene::DocumentMeta;
use crate::structure::Section;
use crate::templates::{Heading, Kind, Template};
use crate::{Project, Slug};

#[derive(Debug, Clone, PartialEq)]
pub struct Opening {
    pub text: String,
    pub inlines: Vec<Inline>,
}

impl Opening {
    pub fn style(&self) -> Option<&Properties> {
        crate::draft::output::paragraph(&self.inlines)
    }
}

impl Chapter {
    /// The visible heading can be deliberately empty. The original title
    /// always remains available for navigation and standard manuscripts.
    pub fn heading(&self) -> &str {
        self.opening.as_ref().map_or(&self.title, |o| &o.text).trim()
    }

    pub fn navigation(&self) -> &str {
        let heading = self.heading();
        if heading.is_empty() { self.title.trim() } else { heading }
    }
}

impl Project {
    pub fn chapter_number(&self, section: &Section) -> usize {
        let book = self.manuscript_of(&section.id);
        let start = book.and_then(|b| self.structure.section_index(&b.id)).unwrap_or_default();
        self.structure
            .sections
            .iter()
            .skip(start)
            .take_while(|s| s.id != section.id)
            .filter(|s| s.is_chapter(self.levels()))
            .count()
            + 1
    }

    pub fn chapter_opening(&self, section: &Section, first: Option<&Slug>, highlights: bool) -> Option<Opening> {
        let styles = crate::draft::effective_styles(&self.manifest.styles);
        self.styled_opening(section, first, highlights, &styles)
    }

    pub(super) fn styled_opening(
        &self, section: &Section, first: Option<&Slug>, highlights: bool, styles: &crate::draft::Styles,
    ) -> Option<Opening> {
        self.styled_opening_numbered(section, self.chapter_number(section), first, highlights, styles)
    }

    pub(super) fn styled_opening_numbered(
        &self, section: &Section, number: usize, first: Option<&Slug>, highlights: bool, styles: &crate::draft::Styles,
    ) -> Option<Opening> {
        let template = self.chapter_template(section);
        if template.heading == Heading::Title && template.style.is_none() {
            return None;
        }
        let pov = first.and_then(|id| self.document(id)).and_then(|s| s.meta().pov.as_ref());
        let text = template.heading_text(number, &section.title, self.pov_name(pov));
        let mut inlines = Vec::new();
        for (index, line) in text.trim().split('\n').enumerate() {
            if index > 0 {
                inlines.push(Inline::LineBreak);
            }
            inlines.push(Inline::Text(line.to_owned()));
        }
        if let Some(style) = template.style.as_ref().and_then(|id| styles.get(id)) {
            let mut props = style.properties.clone();
            if !highlights {
                props.remove("highlight");
            }
            inlines =
                vec![Inline::Styled(true, props.clone(), vec![]), Inline::Styled(false, props.character(), inlines)];
        }
        Some(Opening { text, inlines })
    }

    pub fn scene_marker<'a>(
        &'a self,
        chapter: &'a Template,
        book: Option<&Slug>,
        document: &DocumentMeta,
    ) -> Option<&'a str> {
        let template = self.template(Kind::Scene, book, document.template.as_ref());
        template.marker.as_deref().or(chapter.marker.as_deref())
    }
}

pub fn visible_separator(text: &str) -> &str {
    if text.trim().is_empty() { "*" } else { text }
}
