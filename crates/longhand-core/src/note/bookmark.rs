//! Local web references. Keep the original header byte-for-byte across prose edits.
use super::*;
use url::Url;
pub const LIMIT: usize = 8192;
pub fn browser_url(raw: &str) -> Option<Url> {
    if raw.len() > LIMIT || raw.contains(|c: char| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return None;
    }
    let (scheme, rest) = raw.split_once("://")?;
    if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        || rest.starts_with(['/', '?', '#'])
    {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    (url.has_host() && url.as_str().len() <= LIMIT).then_some(url)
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
}

pub fn marked(text: &str) -> bool {
    text.trim_start().starts_with(MARK)
}

impl Note {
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
