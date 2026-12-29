//! Local web references. Keep the original header byte-for-byte across prose edits.
use super::*;
use url::Url;
mod wikipedia;
mod youtube;
pub use wikipedia::Article;
pub use youtube::{Moment, Video};
pub const LIMIT: usize = crate::web::MAX_ADDRESS_BYTES;
pub fn browser_url(raw: &str) -> Option<Url> {
    crate::web::WebAddress::parse(raw)
        .ok()
        .map(|address| address.into_url())
}

const MARK: &str = "<!-- longhand-bookmark";
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bookmark {
    pub address: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub publication: String,
    #[serde(default)]
    pub accessed: String,
    #[serde(default)]
    pub excerpt: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moments: Vec<Moment>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub revision: String,
}

pub fn marked(text: &str) -> bool {
    text.trim_start().starts_with(MARK)
}

impl Note {
    pub(crate) fn bookmark_header(&self) -> Option<&str> {
        if let Body::Web(header, ..) = &self.body {
            Some(header)
        } else {
            None
        }
    }

    pub fn bookmark(&self) -> Option<&Bookmark> {
        match &self.body {
            Body::Web(_, data, _) => Some(data),
            Body::Text(_) | Body::Fields(_) => None,
        }
    }

    pub(crate) fn web(data: Bookmark, prose: &str) -> Result<Self> {
        if browser_url(&data.address).is_none() {
            return Err(Error::Invalid(
                "Enter a valid HTTP or HTTPS address up to 8,192 bytes.".into(),
            ));
        }
        data.validate_details()?;
        let json = serde_json::to_string(&data)
            .map_err(|e| Error::Invalid(e.to_string()))?
            .replace('>', "\\u003e")
            .replace('<', "\\u003c");
        Ok(Self {
            body: Body::Web(
                format!("{MARK} {json} -->\n"),
                Box::new(data),
                prose.to_owned(),
            ),
        })
    }

    pub(super) fn parse_web(text: &str) -> Option<Self> {
        let (line, prose) = text.split_once('\n')?;
        let json = line.trim_end().strip_prefix(MARK)?.strip_suffix("-->")?;
        // Serde also accepts positional arrays for structs. Only named
        // fields are part of the bookmark format.
        if !json.trim_start().starts_with('{') {
            return None;
        }
        let data: Bookmark = serde_json::from_str(json).ok()?;
        browser_url(&data.address)?;
        data.validate_details().ok()?;
        Some(Self {
            body: Body::Web(format!("{line}\n"), Box::new(data), prose.to_owned()),
        })
    }
}

#[test]
fn positional_metadata_stays_visible_as_raw_text() {
    let text = "<!-- longhand-bookmark [\"https://example.org\"] -->\nNotes";
    let note = Note::parse(&NotePath::new("Source.md").unwrap(), text);
    assert!(note.bookmark().is_none());
    assert_eq!(note.prose(), text);
}

impl Bookmark {
    pub fn video(&self) -> Option<Video> {
        Video::parse(&self.address)
    }

    fn validate_details(&self) -> Result<()> {
        if !self.moments.is_empty()
            && (self.video().is_none() || !Moment::valid_list(&self.moments))
        {
            return Err(Error::Invalid(
                "Check the YouTube moments and video address.".into(),
            ));
        }
        if !self.revision.is_empty() && self.article().is_none() {
            return Err(Error::Invalid("Paste a permanent link with the same Wikipedia article title and a revision number, or clear the link.".into()));
        }
        Ok(())
    }

    pub(crate) fn check_retarget(&self, next: &Self) -> Result<()> {
        if !self.revision.is_empty() && self.address != next.address && !self.keeps_article(next) {
            return Err(Error::Invalid(
                "Clear the saved link in Set revision… before changing articles or using a permanent link as the source.".into(),
            ));
        }
        if !self.moments.is_empty() && self.video().map(|v| v.id) != next.video().map(|v| v.id) {
            return Err(Error::Invalid(
                "Clear the saved moments before changing videos.".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
