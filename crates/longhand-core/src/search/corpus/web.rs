//! Desktop-only fields for the current source and the saved snapshots.

use super::{Doc, Field};
use crate::note::web::{Bookmark, Source};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WebField {
    pub excerpt_id: Option<String>,
    number: usize,
    pub part: WebPart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WebPart {
    Text,
    Address,
    Author,
    Publication,
    Accessed,
}

impl WebField {
    pub(super) fn label(&self) -> String {
        let prefix = if self.excerpt_id.is_some() {
            format!("Excerpt {}", self.number)
        } else {
            "Source".into()
        };
        let detail = match self.part {
            WebPart::Text => return prefix,
            WebPart::Address => "Web address",
            WebPart::Author => "Author",
            WebPart::Publication => "Publication",
            WebPart::Accessed => "Access date",
        };
        format!("{prefix} · {detail}")
    }
}

impl Doc {
    pub fn web_fields(&self) -> impl Iterator<Item = &(Field, String)> {
        self.fields.iter().filter(|(field, _)| matches!(field, Field::Web(_)))
    }

    /// Use the editor's original page for live observations. A repair
    /// buffer contains the full file and stays raw until reopened.
    pub fn with_bookmark(mut self, page: Option<&Bookmark>) -> Self {
        if let Some(page) = page {
            self.protected_end = 0;
            self.add_source(page.source(), None, 0);
            for (index, excerpt) in page.excerpts().iter().enumerate() {
                let id = Some(excerpt.id.clone());
                let number = index + 1;
                let field = WebField { excerpt_id: id.clone(), number, part: WebPart::Text };
                self.fields.push((Field::Web(field), excerpt.text.clone()));
                self.add_source(&excerpt.source, id, number);
            }
        }
        self
    }

    fn add_source(&mut self, source: &Source, excerpt_id: Option<String>, number: usize) {
        for (part, value) in [
            (WebPart::Address, Some(&source.url)),
            (WebPart::Author, source.author.as_ref()),
            (WebPart::Publication, source.publication.as_ref()),
            (WebPart::Accessed, source.accessed.as_ref()),
        ] {
            if let Some(value) = value {
                let field = WebField { excerpt_id: excerpt_id.clone(), number, part };
                self.fields.push((Field::Web(field), value.clone()));
            }
        }
    }
}
