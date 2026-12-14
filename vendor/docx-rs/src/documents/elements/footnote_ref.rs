// longhand: the footnote reference mark (`w:footnoteRef`), new: the
// footnote's own number, at the start of its text. Without it Word shows
// no number in the footnote. Not to be confused with `FootnoteReference`
// (`w:footnoteReference`), the number in the body that refers to the
// footnote. Modelled on `CarriageReturn`.
use serde::ser::{Serialize, SerializeStruct, Serializer};
use serde::Deserialize;
use std::io::Write;

use crate::documents::BuildXML;
use crate::xml_builder::*;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct FootnoteRef {}

impl Default for FootnoteRef {
    fn default() -> Self {
        Self::new()
    }
}

impl FootnoteRef {
    pub fn new() -> FootnoteRef {
        FootnoteRef {}
    }
}

impl BuildXML for FootnoteRef {
    fn build_to<W: Write>(
        &self,
        stream: crate::xml::writer::EventWriter<W>,
    ) -> crate::xml::writer::Result<crate::xml::writer::EventWriter<W>> {
        XMLBuilder::from(stream).footnote_ref()?.into_inner()
    }
}

impl Serialize for FootnoteRef {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let t = serializer.serialize_struct("FootnoteRef", 0)?;
        t.end()
    }
}

#[cfg(test)]
mod tests {

    use super::*;
    #[cfg(test)]
    use pretty_assertions::assert_eq;
    use std::str;

    #[test]
    fn test_footnote_ref_build() {
        let b = FootnoteRef::new().build();
        assert_eq!(str::from_utf8(&b).unwrap(), r#"<w:footnoteRef />"#);
    }
}
