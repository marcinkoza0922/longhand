//! One self-contained, XML-well-formed HTML file per scene. The body is the
//! only copy of the prose. The editor, anchors and MCP share a reversible
//! text projection, so none of their offsets are offsets into HTML.

use std::path::Path;

use super::SceneMeta;
use crate::{Error, Result};

mod read;
#[cfg(test)]
mod tests;
mod write;

#[derive(Debug, Clone)]
pub struct SceneFile {
    meta: SceneMeta,
    yaml: String,
    prose: String,
    // Keep the exact file for conflict detection until the first change.
    source: Option<String>,
}

impl SceneFile {
    pub fn new(meta: SceneMeta, prose: impl Into<String>) -> Result<Self> {
        let yaml = metadata(&meta)?;
        Ok(Self {
            meta,
            yaml,
            prose: prose.into(),
            source: None,
        })
    }

    pub fn parse(path: &Path, text: &str, fallback: impl FnOnce() -> SceneMeta) -> Result<Self> {
        let (header, prose) = read::decode(text).map_err(|e| Error::parse(path, e))?;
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
            source: Some(text.to_owned()),
        })
    }

    pub fn meta(&self) -> &SceneMeta {
        &self.meta
    }

    pub fn set_meta(&mut self, meta: SceneMeta) -> Result<()> {
        self.yaml = metadata(&meta)?;
        self.meta = meta;
        self.source = None;
        Ok(())
    }

    pub(crate) fn correct_meta(&mut self, correct: impl FnOnce(&mut SceneMeta)) {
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
        self.source.clone().unwrap_or_else(|| write::encode(&self.yaml, &self.prose))
    }

    pub(crate) fn parts(text: &str) -> Option<(Option<String>, String)> {
        read::decode(text).ok()
    }
}

fn metadata(meta: &SceneMeta) -> Result<String> {
    serde_saphyr::to_string(meta).map_err(|e| Error::serialize("scene details", e))
}
