//! Bounded, line-oriented web reference headers and immutable source snapshots.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use jiff::civil::Date;
use serde::de::{Error as _, MapAccess, Visitor};
use serde_json::value::RawValue;
use uuid::{Uuid, Variant};

use crate::web::WebAddress;
use crate::{Error, Result};

pub const MAX_HEADER_BYTES: usize = 1024 * 1024;
pub const MAX_EXCERPT_BYTES: usize = 64 * 1024;
const OPEN: &str = "```longhand-web-v1";
const CLOSE: &str = "```";

pub(crate) fn reserved(text: &str) -> bool {
    text.starts_with("```longhand-web-v")
}

pub const COPY_OBSERVATIONS: &str =
    "Copy observations to an ordinary page first.";

fn invalid() -> Error {
    Error::Invalid("Check the web reference details and excerpt.".into())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    pub author: Option<String>,
    pub publication: Option<String>,
    pub accessed: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excerpt {
    pub id: String,
    pub text: String,
    pub source: Source,
}

#[derive(Debug, Clone)]
pub struct Bookmark {
    header: String,
    address: WebAddress,
    source: Source,
    excerpts: Vec<Excerpt>,
}

// Keep even numbers beyond floating-point precision in their original spelling.
type Fields<'a> = BTreeMap<String, &'a RawValue>;

struct Record;

impl<'a> Visitor<'a> for Record {
    type Value = Fields<'a>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON object with unique keys")
    }

    fn visit_map<M: MapAccess<'a>>(self, mut map: M) -> std::result::Result<Self::Value, M::Error> {
        let mut fields = Fields::new();
        while let Some((key, value)) = map.next_entry()? {
            if fields.insert(key, value).is_some() {
                return Err(M::Error::custom("duplicate key"));
            }
        }
        Ok(fields)
    }
}

fn record(line: &str) -> Result<Fields<'_>> {
    let mut reader = serde_json::Deserializer::from_str(line);
    let fields =
        serde::Deserializer::deserialize_map(&mut reader, Record).map_err(|_| invalid())?;
    reader.end().map_err(|_| invalid())?;
    Ok(fields)
}

fn field(fields: &Fields<'_>, key: &str) -> Result<Option<String>> {
    fields
        .get(key)
        .map(|value| serde_json::from_str(value.get()).map_err(|_| invalid()))
        .transpose()
}

impl Source {
    fn read(fields: &Fields<'_>) -> Result<(Self, WebAddress)> {
        let source = Self {
            url: field(fields, "url")?.ok_or_else(invalid)?,
            author: field(fields, "author")?,
            publication: field(fields, "publication")?,
            accessed: field(fields, "accessed")?,
        };
        let address = source.validate()?;
        Ok((source, address))
    }

    fn validate(&self) -> Result<WebAddress> {
        let address = WebAddress::parse(&self.url).map_err(|error| Error::Invalid(error.to_string()))?;
        for value in [&self.author, &self.publication].into_iter().flatten() {
            if value.trim().is_empty()
                || value.contains(['\r', '\n', '\0', '\u{85}', '\u{2028}', '\u{2029}'])
            {
                return Err(invalid());
            }
        }
        if let Some(date) = &self.accessed && !valid_access_date(date) {
            return Err(invalid());
        }
        Ok(address)
    }

    fn write(&self, mut fields: Fields<'_>, excerpt: Option<&Excerpt>) -> Result<String> {
        self.validate()?;
        let mut values = BTreeMap::new();
        for (key, value) in [
            ("url", Some(&self.url)),
            ("author", self.author.as_ref()),
            ("publication", self.publication.as_ref()),
            ("accessed", self.accessed.as_ref()),
        ] {
            fields.remove(key);
            if let Some(value) = value {
                values.insert(key, value);
            }
        }
        if let Some(excerpt) = excerpt {
            values.insert("id", &excerpt.id);
            values.insert("text", &excerpt.text);
        }
        let mut encoded = BTreeMap::new();
        for (key, value) in values {
            encoded.insert(
                key.to_owned(),
                serde_json::value::to_raw_value(value).map_err(|_| invalid())?,
            );
        }
        let fields: Fields<'_> = fields
            .into_iter()
            .chain(
                encoded
                    .iter()
                    .map(|(key, value)| (key.clone(), value.as_ref())),
            )
            .collect();
        serde_json::to_string(&fields).map_err(|_| invalid())
    }
}

impl Excerpt {
    fn read(fields: &Fields<'_>) -> Result<Self> {
        let id = field(fields, "id")?.ok_or_else(invalid)?;
        let uuid = Uuid::parse_str(&id).map_err(|_| invalid())?;
        if uuid.get_version_num() != 4
            || uuid.get_variant() != Variant::RFC4122
            || uuid.to_string() != id
        {
            return Err(invalid());
        }
        let text = field(fields, "text")?.ok_or_else(invalid)?;
        if text.trim().is_empty() || text.contains('\0') || text.len() > MAX_EXCERPT_BYTES {
            return Err(invalid());
        }
        Ok(Self {
            id,
            text,
            source: Source::read(fields)?.0,
        })
    }
}

/// Require a real Gregorian date in exactly YYYY-MM-DD form.
pub fn valid_access_date(date: &str) -> bool {
    date.len() == 10 && date.parse::<Date>().is_ok_and(|parsed| parsed.to_string() == date)
}

/// A raw editor may still show the header after a repair, until reopen.
pub fn raw_header_end(text: &str) -> usize {
    if reserved(text) { repair_header_end(text) } else { 0 }
}

/// Once repair starts, the opening fence itself is editable.
pub fn repair_header_end(text: &str) -> usize {
    boundary(text).unwrap_or(text.len())
}

fn boundary(text: &str) -> Option<usize> {
    let mut end = 0;
    let mut saw_opener = false;
    for line in text
        .as_bytes()
        .get(..text.len().min(MAX_HEADER_BYTES))?
        .split_inclusive(|byte| *byte == b'\n')
    {
        end += line.len();
        // Leading blank lines can shift an opener whose version was erased.
        if !saw_opener {
            saw_opener = !line.iter().all(u8::is_ascii_whitespace);
            continue;
        }
        if matches!(line, b"```\n" | b"```\r\n") {
            return Some(end);
        }
    }
    None
}

impl Bookmark {
    pub(super) fn read(text: &str) -> std::result::Result<(Self, &str), usize> {
        let end = boundary(text).ok_or(text.len())?;
        let (header, prose) = text.split_at_checked(end).ok_or(end)?;
        let page = Self::decode(header).map_err(|_| end)?;
        Ok((page, prose))
    }

    fn decode(header: &str) -> Result<Self> {
        let mut lines = header.lines();
        if lines.next() != Some(OPEN) || lines.next_back() != Some(CLOSE) {
            return Err(invalid());
        }
        let (source, address) = Source::read(&record(lines.next().ok_or_else(invalid)?)?)?;
        let mut ids = BTreeSet::new();
        let mut excerpts = Vec::new();
        for line in lines {
            let excerpt = Excerpt::read(&record(line)?)?;
            if !ids.insert(excerpt.id.clone()) {
                return Err(invalid());
            }
            excerpts.push(excerpt);
        }
        Ok(Self {
            header: header.to_owned(),
            address,
            source,
            excerpts,
        })
    }

    fn finish(header: String) -> Result<Self> {
        if header.len() > MAX_HEADER_BYTES {
            return Err(Error::Invalid(
                "The web reference exceeds 1 MiB. Use a shorter excerpt or another page.".into(),
            ));
        }
        Self::decode(&header)
    }

    pub fn new(source: &Source) -> Result<Self> {
        let line = source.write(Fields::new(), None)?;
        Self::finish(format!("{OPEN}\n{line}\n{CLOSE}\n"))
    }

    pub fn header(&self) -> &str {
        &self.header
    }
    pub fn source(&self) -> &Source {
        &self.source
    }
    pub fn address(&self) -> &WebAddress {
        &self.address
    }
    pub fn excerpts(&self) -> &[Excerpt] {
        &self.excerpts
    }

    pub fn with_source(&self, source: &Source) -> Result<Self> {
        if source == &self.source {
            return Ok(self.clone());
        }
        let old = self.header.lines().nth(1).ok_or_else(invalid)?;
        let line = source.write(record(old)?, None)?;
        let start = self.header.find('\n').ok_or_else(invalid)? + 1;
        let mut header = self.header.clone();
        header.replace_range(start..start + old.len(), &line);
        if header.len() > MAX_HEADER_BYTES {
            return Err(Error::Invalid(
                "Shorten the source details. The web reference, including excerpts, must fit in 1 MiB.".into(),
            ));
        }
        Self::finish(header)
    }

    pub fn with_excerpt(&self, excerpt: &Excerpt) -> Result<Self> {
        if excerpt.text.trim().is_empty() || excerpt.text.contains('\0') {
            return Err(Error::Invalid("Enter a passage without NUL characters.".into()));
        }
        if excerpt.text.len() > MAX_EXCERPT_BYTES {
            return Err(Error::Invalid(
                "Use a shorter excerpt. The limit is 64 KiB.".into(),
            ));
        }
        let line = excerpt.source.write(Fields::new(), Some(excerpt))?;
        let (prefix, closing) = self.header.rsplit_once(CLOSE).ok_or_else(invalid)?;
        let newline = if closing == "\r\n" { "\r\n" } else { "\n" };
        Self::finish(format!("{prefix}{line}{newline}{CLOSE}{closing}"))
    }

    pub fn without_excerpt(&self, id: &str) -> Result<Self> {
        let index = self
            .excerpts
            .iter()
            .position(|excerpt| excerpt.id == id)
            .ok_or_else(invalid)?;
        let mut lines = self.header.split_inclusive('\n');
        let start = lines.by_ref().take(index + 2).map(str::len).sum::<usize>();
        let length = lines.next().ok_or_else(invalid)?.len();
        let mut header = self.header.clone();
        header.replace_range(start..start + length, "");
        Self::finish(header)
    }
}
