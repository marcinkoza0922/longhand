//! DOCX export (`docs/design.md` §9). Placeholder: the writer lands in milestone 8.

// Used by the writer; named here so the placeholder builds without warnings.
use docx_rs as _;

use crate::manuscript::Book;
use crate::{Error, Result};

pub(super) fn write(_book: &Book, _options: &super::ManuscriptOptions) -> Result<Vec<u8>> {
    Err(Error::Invalid("DOCX export isn't built yet".into()))
}
