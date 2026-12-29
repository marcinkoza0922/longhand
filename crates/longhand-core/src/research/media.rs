//! Recording observations, edition checks and millisecond time entry.
use crate::{Error, Result, items::records::Index};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::Path};
use uuid::Uuid;
pub mod transcript;

/// An idle commit can succeed while leaving out a file because of ignore rules or size.
pub fn require_checkpoint(root: &Path, id: Uuid, edition: Option<&str>) -> Result<()> {
    let path = match edition {
        None => format!("item-links/{id}.toml"),
        Some(hash) if digest(hash) => format!("transcripts/{id}/{hash}.json"),
        Some(_) => return Err(Error::Invalid("Invalid recording edition.".into())),
    };
    let file = crate::fsutil::checked_path(root, &path)?;
    let contents = crate::fsutil::read_to_string(&file)?;
    let head = crate::vcs::history::head_id(root)
        .ok_or_else(|| Error::Invalid("History unavailable.".into()))?;
    if crate::vcs::history::file_at(root, &head, &path)?.as_deref() != Some(contents.as_bytes()) {
        return Err(Error::Invalid(format!(
            "History did not save {path}. Check ignore rules and Large files…"
        )));
    }
    Ok(())
}

pub fn supported(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "mp3" | "mp4" | "m4a" | "ogg" | "wav" | "flac" | "webm"
        )
    })
}
pub fn time(ms: u64) -> String {
    format!(
        "{}:{:02}:{:02}.{:03}",
        ms / 3600000,
        ms / 60000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}
pub fn parse_time(text: &str, limit: u64) -> Option<u64> {
    let text = text.trim();
    let (whole, frac) = match text.split_once('.') {
        Some((t, f)) if !f.is_empty() && f.len() <= 3 && f.bytes().all(|b| b.is_ascii_digit()) => {
            (t, format!("{f:0<3}").parse::<u64>().ok()?)
        }
        Some(_) => return None,
        None => (text, 0),
    };
    let mut n = 0u64;
    for (i, part) in whole.split(':').enumerate() {
        if i >= 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let val = part.parse::<u64>().ok()?;
        if i > 0 && val > 59 {
            return None;
        }
        n = n.checked_mul(60)?.checked_add(val)?;
    }
    let ms = n.checked_mul(1000)?.checked_add(frac)?;
    (ms <= limit && i64::try_from(ms).is_ok()).then_some(ms)
}
pub(crate) fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn text_ok(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= 16384 && !text.contains('\0')
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub id: String,
    pub digest: String,
    pub start_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_ms: Option<u64>,
    pub text: String,
}
impl Observation {
    pub fn matches(&self, hash: &str, duration: u64) -> bool {
        self.digest == hash && self.end_ms.unwrap_or(self.start_ms) <= duration
    }
    pub fn label(&self) -> String {
        let mut label = time(self.start_ms);
        if let Some(end) = self.end_ms {
            label.push_str(&format!(" – {}", time(end)))
        }
        label
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Marks {
    #[serde(default)]
    pub observations: Vec<Observation>,
}
impl Marks {
    fn valid(&self) -> bool {
        let mut ids = BTreeSet::new();
        self.observations.iter().all(|m| {
            digest(&m.digest)
                && text_ok(&m.text)
                && Uuid::parse_str(&m.id).is_ok_and(|id| {
                    id.get_version_num() == 4
                        && id.get_variant() == uuid::Variant::RFC4122
                        && id.to_string() == m.id
                })
                && ids.insert(&m.id)
                && m.end_ms.is_none_or(|end| end > m.start_ms)
                && i64::try_from(m.end_ms.unwrap_or(m.start_ms)).is_ok()
        })
    }
    pub fn read(index: &Index, id: Uuid) -> Result<Self> {
        #[derive(Deserialize)]
        struct Fields {
            #[serde(default)]
            media: Marks,
        }
        let bad = || {
            Error::Invalid(format!(
                "Check recording data in item-links/{id}.toml before editing."
            ))
        };
        let rec = index
            .record(id)
            .filter(|r| r.storage.is_some())
            .ok_or_else(bad)?;
        let mut marks = toml::from_str::<Fields>(&rec.original)
            .map_err(|_| bad())?
            .media;
        if !marks.valid() {
            return Err(bad());
        }
        marks.sort();
        Ok(marks)
    }
    pub fn sort(&mut self) {
        self.observations
            .sort_by(|a, b| (a.start_ms, &a.id).cmp(&(b.start_ms, &b.id)))
    }
    pub fn save(&self, root: &Path, id: Uuid, before: &Self) -> Result<()> {
        let index = Index::read(root)?;
        if !self.valid() {
            return Err(Error::Invalid(
                "Check observation times and enter up to 16 KiB of text.".into(),
            ));
        }
        if &Self::read(&index, id)? != before {
            return Err(Error::Invalid(
                "Observations changed on disk. Copy your edits and reopen the file.".into(),
            ));
        }
        let doc = toml::to_string(self)
            .map_err(|e| Error::Invalid(e.to_string()))?
            .parse::<toml_edit::DocumentMut>()
            .map_err(|e| Error::Invalid(e.to_string()))?;
        index.edit_record(root, id, |r| {
            r.insert("media", toml_edit::Item::Table(doc.into_table()));
        })
    }
}

#[cfg(test)]
mod tests;
