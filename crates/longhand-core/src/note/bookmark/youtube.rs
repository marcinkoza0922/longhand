//! Recognize shared videos locally and keep only the time and writer's label.
use super::{Deserialize, Serialize, browser_url};
use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
pub struct Video {
    pub id: String,
    pub start: Option<u32>,
}

impl Video {
    pub(super) fn parse(raw: &str) -> Option<Self> {
        let url = browser_url(raw)?;
        if url.port().is_some() {
            return None;
        }
        let mut ids = url
            .query_pairs()
            .filter(|(k, _)| k == "v")
            .map(|(_, v)| v.into_owned());
        let path = url.path().trim_end_matches('/');
        let id = match (url.host_str()?, path) {
            ("youtu.be", p) => p.strip_prefix('/')?.to_owned(),
            (
                "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com",
                "/watch",
            ) => ids.next()?,
            ("youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com", p) => {
                let (kind, id) = p.strip_prefix('/')?.split_once('/')?;
                if !matches!(kind, "shorts" | "live" | "embed") {
                    return None;
                }
                id.to_owned()
            }
            _ => return None,
        };
        if ids.next().is_some()
            || id.len() != 11
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return None;
        }
        let mut times = url
            .query_pairs()
            .filter(|(k, _)| k == "t" || k == "start")
            .map(|(_, v)| v)
            .chain(
                url.fragment()
                    .and_then(|f| f.strip_prefix("t="))
                    .map(Into::into),
            );
        let start = times
            .next()
            .and_then(|s| duration(&s))
            .filter(|_| times.next().is_none());
        Some(Self { id, start })
    }

    pub fn destination(&self, seconds: u32) -> String {
        format!("https://www.youtube.com/watch?v={}&t={seconds}s", self.id)
    }

    pub fn moments(&self, text: &str) -> Result<Vec<Moment>, String> {
        let mut result = Vec::new();
        let mut seen = HashSet::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let (time, label) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let label = label.trim();
            let number = index + 1;
            let seconds = clock(time)
                .or_else(|| Self::parse(time).filter(|v| v.id == self.id)?.start)
                .ok_or_else(|| {
                    format!("Line {number} needs a time or a timed link to this video.")
                })?;
            if !seen.insert(seconds) {
                return Err(format!("Line {number} repeats a time."));
            }
            if !valid_label(label) {
                return Err(format!(
                    "Shorten the label on line {number} to 256 bytes and remove control characters."
                ));
            }
            if result.len() >= 100 {
                return Err(format!(
                    "Line {number} exceeds the limit of 100 moments per page."
                ));
            }
            result.push(Moment {
                seconds,
                label: label.into(),
            });
        }
        Ok(result)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Moment {
    pub seconds: u32,
    pub label: String,
}

// Serde's derived struct reader also accepts [seconds, label]. Require
// named fields so malformed headers remain visible for repair.
impl<'de> Deserialize<'de> for Moment {
    fn deserialize<D: serde::Deserializer<'de>>(reader: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> serde::de::Visitor<'de> for Object {
            type Value = Moment;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a moment with seconds and label")
            }

            fn visit_map<M: serde::de::MapAccess<'de>>(self, map: M) -> Result<Moment, M::Error> {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Fields {
                    seconds: u32,
                    label: String,
                }
                let Fields { seconds, label } =
                    Fields::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                Ok(Moment { seconds, label })
            }
        }
        reader.deserialize_map(Object)
    }
}

impl Moment {
    pub(super) fn valid_list(list: &[Self]) -> bool {
        let mut seen = HashSet::new();
        list.len() <= 100
            && list
                .iter()
                .all(|m| seen.insert(m.seconds) && valid_label(&m.label))
    }

    pub fn time(seconds: u32) -> String {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }

    pub fn line(&self) -> String {
        format!("{} {}", Self::time(self.seconds), self.label)
            .trim_end()
            .to_owned()
    }
}

fn valid_label(label: &str) -> bool {
    label.len() <= 256 && !label.chars().any(char::is_control)
}

fn number(s: &str) -> Option<u32> {
    s.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| s.parse().ok())?
}

fn clock(s: &str) -> Option<u32> {
    let mut parts = s.split(':');
    let mut value = number(parts.next()?)?;
    for (index, part) in parts.enumerate() {
        let n = number(part)?;
        if index >= 2 || part.len() != 2 || n >= 60 {
            return None;
        }
        value = value.checked_mul(60)?.checked_add(n)?;
    }
    Some(value)
}

fn duration(mut s: &str) -> Option<u32> {
    if s.is_empty() {
        return None;
    }
    if let Some(value) = number(s) {
        return Some(value);
    }
    let mut seconds = 0u32;
    for (suffix, scale) in [('h', 3600), ('m', 60), ('s', 1)] {
        if let Some((digits, rest)) = s.split_once(suffix) {
            seconds = seconds.checked_add(number(digits)?.checked_mul(scale)?)?;
            s = rest;
        }
    }
    s.is_empty().then_some(seconds)
}
