//! EPUB export (`docs/design.md` §9). Placeholder: the writer lands in milestone 8.

use crate::manuscript::Book;
use crate::{Error, Result};

pub(super) fn write(_book: &Book, _options: &super::EpubOptions) -> Result<Vec<u8>> {
    Err(Error::Invalid("EPUB export isn't built yet".into()))
}
