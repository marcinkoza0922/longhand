//! Reading a DOCX manuscript into a [`SourceDoc`] (`docs/design.md` §9):
//! a forgiving reader over `word/document.xml`, `styles.xml` and
//! `footnotes.xml` with `quick-xml`. Placeholder: lands in milestone 8.

use super::split::SourceDoc;
use crate::{Error, Result};

pub fn read(_bytes: &[u8]) -> Result<SourceDoc> {
    Err(Error::Invalid("DOCX import isn't built yet".into()))
}
