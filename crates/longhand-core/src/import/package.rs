//! Size-limited XML member reads shared by the ODT and DOCX importers.

use std::io::{Cursor, Read};

use crate::num::LossyFrom;
use crate::{Error, Result};

const MAX_PART: u64 = 256 << 20;

/// A part of the package as text, or `None` if it has none by that name.
pub(super) fn part(format: &str, zip: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<Option<String>> {
    let file = match zip.by_name(name) {
        Ok(file) => file,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => {
            return Err(Error::Invalid(format!(
                "the {format} file is damaged: can't read {name} ({e})"
            )));
        }
    };
    let mut bytes = Vec::new();
    file.take(MAX_PART + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| Error::Invalid(format!("the {format} file is damaged: can't read {name} ({e})")))?;
    if u64::lossy_from(bytes.len()) > MAX_PART {
        return Err(Error::Invalid(format!("{name} in the {format} file is too large")));
    }
    Ok(Some(decode(bytes)))
}

/// XML bytes as text: UTF-8, or UTF-16 with a byte-order mark.
fn decode(bytes: Vec<u8>) -> String {
    if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(&bytes)
        && encoding != encoding_rs::UTF_8
    {
        return encoding.decode_with_bom_removal(&bytes).0.into_owned();
    }
    let text = String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    }
}
