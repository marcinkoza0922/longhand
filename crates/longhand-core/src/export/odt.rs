//! ODT export (`docs/design.md` §9). Placeholder: the writer lands in milestone 8.

use crate::manuscript::Book;
use crate::{Error, Result};

pub(super) fn write(_book: &Book, _options: &super::ManuscriptOptions) -> Result<Vec<u8>> {
    Err(Error::Invalid("ODT export isn't built yet".into()))
}
