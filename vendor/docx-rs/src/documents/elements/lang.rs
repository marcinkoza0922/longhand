// longhand: a run's language (`w:lang`), new: Word uses it for spelling,
// grammar and hyphenation. Only `w:val`; `w:eastAsia` and `w:bidi` aren't
// written. Modelled on `Highlight`; the value is escaped, as `Name`'s is.
use serde::{Deserialize, Serialize, Serializer};
use std::io::Write;

use crate::documents::BuildXML;
use crate::escape::escape_owned;
use crate::xml_builder::*;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Lang {
    val: String,
}

impl Lang {
    /// A BCP 47 language tag, e.g. `en-GB`.
    pub fn new(val: impl Into<String>) -> Lang {
        Lang {
            val: escape_owned(val.into()),
        }
    }
}

impl BuildXML for Lang {
    fn build_to<W: Write>(
        &self,
        stream: crate::xml::writer::EventWriter<W>,
    ) -> crate::xml::writer::Result<crate::xml::writer::EventWriter<W>> {
        XMLBuilder::from(stream).lang(&self.val)?.into_inner()
    }
}

impl Serialize for Lang {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.val)
    }
}

#[cfg(test)]
mod tests {

    use super::*;
    #[cfg(test)]
    use pretty_assertions::assert_eq;
    use std::str;

    #[test]
    fn test_lang() {
        let c = Lang::new("en-GB");
        let b = c.build();
        assert_eq!(str::from_utf8(&b).unwrap(), r#"<w:lang w:val="en-GB" />"#);
    }

    #[test]
    fn test_lang_json() {
        let c = Lang::new("en-GB");
        assert_eq!(serde_json::to_string(&c).unwrap(), r#""en-GB""#);
    }
}
