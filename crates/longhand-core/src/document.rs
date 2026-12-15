//! Markdown documents with typed YAML frontmatter.

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::frontmatter;
use crate::{Error, Result};

/// A Markdown file made of typed frontmatter (`M`) and prose.
///
/// The frontmatter text is kept as it was read and regenerated only when the
/// metadata changes, so saving prose never reformats a hand-edited header.
#[derive(Debug, Clone)]
pub struct Document<M> {
    meta: M,
    yaml: String,
    /// Line breaks between the closing `---` and the prose, kept so that
    /// round-tripping a file is exact.
    lead: String,
    prose: String,
    /// The whole text as it was read, if it isn't what the parts above make
    /// (no frontmatter, a BOM, Windows line endings, a `...` closer). Gone
    /// once anything changes.
    source: Option<String>,
}

impl<M: Serialize + DeserializeOwned> Document<M> {
    /// A new document. A blank line separates the frontmatter from the prose.
    pub fn new(meta: M, prose: impl Into<String>) -> Result<Self> {
        let yaml = to_yaml(&meta)?;
        Ok(Self { meta, yaml, lead: "\n".into(), prose: prose.into(), source: None })
    }

    /// Parse a document. If it has no frontmatter, `fallback` provides the
    /// metadata and the whole text becomes prose.
    pub fn parse(path: &Path, text: &str, fallback: impl FnOnce() -> M) -> Result<Self> {
        let split = frontmatter::split(text);
        let body = split.body;
        let prose_start = body.len() - body.trim_start_matches(['\n', '\r']).len();
        let (lead, prose) = body.split_at(prose_start);
        let (meta, yaml) = match split.yaml {
            Some(yaml) => {
                let meta = serde_saphyr::from_str(yaml).map_err(|e| Error::parse(path, e))?;
                (meta, yaml.to_owned())
            }
            None => {
                let meta = fallback();
                let yaml = to_yaml(&meta)?;
                (meta, yaml)
            }
        };
        let lead = if split.yaml.is_none() && lead.is_empty() { "\n" } else { lead };
        let mut doc = Self { meta, yaml, lead: lead.to_owned(), prose: prose.to_owned(), source: None };
        if doc.to_text() != text {
            doc.source = Some(text.to_owned());
        }
        Ok(doc)
    }

    pub fn meta(&self) -> &M {
        &self.meta
    }

    /// Replace the metadata and regenerate the frontmatter text.
    pub fn set_meta(&mut self, meta: M) -> Result<()> {
        self.yaml = to_yaml(&meta)?;
        self.meta = meta;
        self.source = None;
        Ok(())
    }

    /// Correct the metadata in memory only: [`Self::to_text`] keeps the
    /// frontmatter as it was read until [`Self::set_meta`].
    pub(crate) fn correct_meta(&mut self, correct: impl FnOnce(&mut M)) {
        correct(&mut self.meta);
    }

    pub fn prose(&self) -> &str {
        &self.prose
    }

    pub fn set_prose(&mut self, prose: impl Into<String>) {
        self.prose = prose.into();
        self.source = None;
    }

    /// The file's text: exactly as it was read until something changes, so
    /// it can be compared with the file.
    pub fn to_text(&self) -> String {
        if let Some(source) = &self.source {
            return source.clone();
        }
        let mut body = String::with_capacity(self.lead.len() + self.prose.len());
        body.push_str(&self.lead);
        body.push_str(&self.prose);
        frontmatter::join(&self.yaml, &body)
    }
}

fn to_yaml<M: Serialize>(meta: &M) -> Result<String> {
    serde_saphyr::to_string(meta).map_err(|e| Error::serialize("frontmatter", e))
}
