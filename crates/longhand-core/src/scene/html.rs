//! One self-contained, XML-well-formed HTML file per scene. The body is the
//! only copy of the prose. The editor, anchors and MCP share a reversible
//! text projection, so none of their offsets are offsets into HTML.

use std::borrow::Cow;
use std::path::Path;

use super::DocumentMeta;
use crate::{Error, Result};

mod cells;
mod css;
pub(crate) use css::stylesheet;
mod images;
mod read;
#[cfg(test)]
mod tests;
mod write;

#[derive(Debug, Clone)]
pub struct DocumentFile {
    meta: DocumentMeta,
    yaml: String,
    prose: String,
    // Keep the exact file for conflict detection until the first change.
    source: Option<String>,
}

impl DocumentFile {
    pub fn new(meta: DocumentMeta, prose: impl Into<String>) -> Result<Self> {
        let yaml = metadata(&meta)?;
        Ok(Self {
            meta,
            yaml,
            prose: prose.into(),
            source: None,
        })
    }

    pub fn parse(path: &Path, text: &str, fallback: impl FnOnce() -> DocumentMeta) -> Result<Self> {
        Self::parse_owned(path, text.to_owned(), fallback)
    }

    /// Keep the file buffer itself for exact conflict checks on later saves.
    pub(crate) fn parse_owned(path: &Path, text: String, fallback: impl FnOnce() -> DocumentMeta) -> Result<Self> {
        let (header, prose) = read::decode(&text).map_err(|e| Error::parse(path, e))?;
        let (meta, yaml) = match header {
            Some(yaml) => (serde_saphyr::from_str(&yaml).map_err(|e| Error::parse(path, e))?, yaml),
            None => {
                let meta = fallback();
                let yaml = metadata(&meta)?;
                (meta, yaml)
            }
        };
        Ok(Self {
            meta,
            yaml,
            prose,
            source: Some(text),
        })
    }

    pub(crate) fn validate_styles(&self, path: &Path, styles: &crate::draft::Styles) -> Result<()> {
        for span in crate::draft::spans(&self.prose) {
            if let Some(id) = span.props.get("style")
                && !styles.get(id).is_some_and(|style| style.paragraph == span.paragraph)
            {
                return Err(Error::parse(path, format!("unknown or incompatible style class lh-{id}")));
            }
        }
        Ok(())
    }

    pub(crate) fn checked_text(&self, path: &Path, styles: &crate::draft::Styles) -> Result<String> {
        self.validate_styles(path, styles)?;
        for paragraph in self.prose.split("\n\n") {
            if (paragraph.starts_with("⟪grid:") || paragraph.starts_with("⟪table:")) && crate::cells::block(paragraph).is_none() {
                return Err(Error::parse(path, "incomplete table or grid"));
            }
        }
        let text = self.to_text();
        let (yaml, prose) = read::decode(&text).map_err(|e| Error::parse(path, e))?;
        if prose != self.prose || yaml.as_deref() != Some(&self.yaml) {
            return Err(Error::parse(path, "the scene cannot be saved without changing its text or details"));
        }
        Ok(text)
    }

    pub fn meta(&self) -> &DocumentMeta {
        &self.meta
    }

    pub fn set_meta(&mut self, meta: DocumentMeta) -> Result<()> {
        self.yaml = metadata(&meta)?;
        self.meta = meta;
        self.source = None;
        Ok(())
    }

    pub(crate) fn correct_meta(&mut self, correct: impl FnOnce(&mut DocumentMeta)) {
        correct(&mut self.meta);
    }

    pub fn prose(&self) -> &str {
        &self.prose
    }

    pub fn set_prose(&mut self, prose: impl Into<String>) {
        self.prose = prose.into();
        self.source = None;
    }

    pub fn to_text(&self) -> String {
        self.file_text().into_owned()
    }

    pub(crate) fn file_text(&self) -> Cow<'_, str> {
        match &self.source {
            Some(text) => Cow::Borrowed(text),
            None => Cow::Owned(write::encode(&self.yaml, &self.prose)),
        }
    }

    pub(crate) fn parts(text: &str) -> Option<(Option<String>, String)> {
        read::decode(text).ok()
    }
}

fn metadata(meta: &DocumentMeta) -> Result<String> {
    serde_saphyr::to_string(meta).map_err(|e| Error::serialize("scene details", e))
}
