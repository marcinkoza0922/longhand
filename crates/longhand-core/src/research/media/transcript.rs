//! On-demand, edition-specific, literal transcript files.
use super::*;
use crate::fsutil::{checked_path, write_checked};
use std::{fs, io::Read};

const MAX: u64 = 16 * 1024 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Cue {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Transcript {
    version: u8,
    pub digest: String,
    pub title: String,
    #[serde(deserialize_with = "read_cues")]
    pub cues: Vec<Cue>,
}

// Serde also accepts positional arrays for derived structs. Require named
// fields so an unsupported file cannot be silently rewritten on import.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: serde::Deserializer<'de>>(reader: D) -> Result<Self, D::Error> {
        struct Visitor<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Visitor<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                map: M,
            ) -> Result<Self::Value, M::Error> {
                T::deserialize(serde::de::value::MapAccessDeserializer::new(map)).map(Object)
            }
        }
        reader.deserialize_map(Visitor(std::marker::PhantomData))
    }
}

fn read_cues<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<Vec<Cue>, D::Error> {
    Ok(Vec::<Object<Cue>>::deserialize(reader)?
        .into_iter()
        .map(|cue| cue.0)
        .collect())
}

fn invalid() -> Error {
    Error::Invalid("Check the transcript version, title, times and file size.".into())
}
fn stamp(value: &str, vtt: bool, limit: u64) -> Option<u64> {
    let (clock, frac) = value.split_once(if vtt { '.' } else { ',' })?;
    let fields = clock.split(':').collect::<Vec<_>>();
    if !(fields.len() == 3 || vtt && fields.len() == 2)
        || frac.len() != 3
        || fields.iter().any(|s| s.len() != 2)
        || fields.len() == 2 && fields.first()?.parse::<u64>().ok()? > 59
    {
        return None;
    }
    parse_time(&format!("{clock}.{frac}"), limit)
}

impl Transcript {
    pub fn import(path: &Path, hash: &str, duration: u64) -> Result<Self> {
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(invalid)?;
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "srt" | "vtt")
            || !fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
        {
            return Err(Error::Invalid("Choose an SRT or WebVTT file.".into()));
        }
        let mut text = String::new();
        fs::File::open(path)
            .and_then(|f| f.take(2097153).read_to_string(&mut text))
            .map_err(|e| Error::io(path, e))?;
        Self::parse(&text, ext == "vtt", title, hash, duration)
    }
    pub fn parse(input: &str, vtt: bool, title: &str, hash: &str, duration: u64) -> Result<Self> {
        if input.len() > 2097152 {
            return Err(Error::Invalid("Choose a transcript up to 2 MiB.".into()));
        }
        let mut lines = input
            .trim_start_matches('\u{feff}')
            .lines()
            .enumerate()
            .peekable();
        let error = |n: usize| {
            Error::Invalid(format!(
                "Check transcript line {}. Use plain text and times within the recording.",
                n + 1
            ))
        };
        if vtt
            && (lines.next().is_none_or(|(_, h)| h.trim_end() != "WEBVTT")
                || lines.next().is_none_or(|(_, s)| !s.is_empty()))
        {
            return Err(error(0));
        }
        let mut cues = Vec::new();
        while let Some((mut n, mut timing)) = lines.next() {
            if timing.trim().is_empty() {
                continue;
            }
            if !timing.contains("-->") {
                if timing.contains('\0')
                    || matches!(
                        timing.split_whitespace().next(),
                        Some("NOTE" | "STYLE" | "REGION")
                    )
                {
                    return Err(error(n));
                }
                (n, timing) = lines.next().ok_or_else(|| error(n))?;
            }
            let (start, end) = timing.split_once(" --> ").ok_or_else(|| error(n))?;
            let start_ms = stamp(start, vtt, duration).ok_or_else(|| error(n))?;
            let end_ms = stamp(end, vtt, duration)
                .filter(|end| *end > start_ms)
                .ok_or_else(|| error(n))?;
            let mut text = String::new();
            for (row, line) in lines.by_ref() {
                if line.trim().is_empty() {
                    break;
                }
                if line.contains(['<', '>', '\0', '\r']) {
                    return Err(error(row));
                }
                if !text.is_empty() {
                    text.push('\n')
                }
                text.push_str(line);
                if text.len() > 16384 {
                    return Err(error(row));
                }
            }
            if !text_ok(&text) || cues.len() >= 10000 {
                return Err(error(n));
            }
            cues.push(Cue {
                start_ms,
                end_ms,
                text,
            });
        }
        cues.sort_by_key(|c| c.start_ms);
        let result = Self {
            version: 1,
            digest: hash.into(),
            title: title.into(),
            cues,
        };
        result.check(hash, duration)?;
        Ok(result)
    }
    pub fn check(&self, hash: &str, duration: u64) -> Result<()> {
        if self.version != 1
            || self.digest != hash
            || !digest(hash)
            || !text_ok(&self.title)
            || self.title.len() > 1024
            || !(1..=10000).contains(&self.cues.len())
            || !self.cues.is_sorted_by_key(|c| c.start_ms)
            || self.cues.iter().any(|c| {
                !text_ok(&c.text)
                    || c.text.contains(['<', '>', '\r'])
                    || c.end_ms <= c.start_ms
                    || c.end_ms > duration
                    || i64::try_from(c.end_ms).is_err()
            })
        {
            return Err(invalid());
        }
        Ok(())
    }
    pub fn subtitle(&self, at: u64) -> String {
        let mut lines = Vec::new();
        let mut more = false;
        for (i, c) in self
            .cues
            .iter()
            .take_while(|c| c.start_ms <= at)
            .filter(|c| c.end_ms > at)
            .enumerate()
        {
            if i == 3 {
                more = true;
                break;
            }
            lines.extend(c.text.lines().take(7));
        }
        more |= lines.len() > 6;
        lines.truncate(6);
        let mut text = lines.join("\n");
        if more {
            text.push('…')
        }
        text
    }
}

fn folder(root: &Path, id: Uuid) -> Result<Option<std::path::PathBuf>> {
    match checked_path(root, &format!("transcripts/{id}")) {
        Ok(dir) => Ok(Some(dir)),
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub fn editions(root: &Path, id: Uuid) -> Result<Vec<String>> {
    let Some(dir) = folder(root, id)? else {
        return Ok(vec![]);
    };
    let mut hashes = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| Error::io(&dir, e))? {
        let entry = entry.map_err(|e| Error::io(&dir, e))?;
        let name = entry.file_name();
        if let Some(hash) = name
            .to_str()
            .and_then(|s| s.strip_suffix(".json"))
            .filter(|s| digest(s))
        {
            hashes.push(hash.to_owned());
        }
    }
    hashes.sort();
    Ok(hashes)
}
pub struct Saved {
    pub transcript: Transcript,
    original: String,
}
pub fn read(root: &Path, id: Uuid, hash: &str) -> Result<Option<Saved>> {
    if !digest(hash) {
        return Err(invalid());
    }
    let rel = format!("transcripts/{id}/{hash}.json");
    let file = match checked_path(root, &rel) {
        Ok(file) => file,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(e) => return Err(e),
    };
    let mut original = String::new();
    fs::File::open(&file)
        .and_then(|f| f.take(MAX + 1).read_to_string(&mut original))
        .map_err(|e| Error::io(&file, e))?;
    if original.len() > 16777216 {
        return Err(invalid());
    }
    let Object(transcript): Object<Transcript> =
        serde_json::from_str(&original).map_err(|e| Error::Invalid(format!("{rel} {e}")))?;
    transcript.check(hash, u64::MAX)?;
    Ok(Some(Saved {
        transcript,
        original,
    }))
}
pub fn change(
    root: &Path,
    id: Uuid,
    hash: &str,
    before: Option<&Saved>,
    next: Option<&Transcript>,
) -> Result<()> {
    let index = Index::read(root)?;
    index.check()?;
    if !digest(hash)
        || index
            .record(id)
            .is_none_or(|r| r.storage.is_none() || r.missing)
    {
        return Err(invalid());
    }
    let file = root.join(format!("transcripts/{id}/{hash}.json"));
    let previous = before.map(|s| s.original.as_str());
    if read(root, id, hash)?.as_ref().map(|s| s.original.as_str()) != previous {
        return Err(Error::ChangedOnDisk(file));
    }
    if let Some(next) = next {
        next.check(hash, u64::MAX)?;
        let text = serde_json::to_string_pretty(next).map_err(|_| invalid())?;
        if text.len() > 16777216 {
            return Err(invalid());
        }
        for relative in ["transcripts".to_owned(), format!("transcripts/{id}")] {
            let path = root.join(&relative);
            if let Err(e) = fs::create_dir(&path)
                && e.kind() != std::io::ErrorKind::AlreadyExists
            {
                return Err(Error::io(path, e));
            }
            checked_path(root, &relative)?;
        }
        write_checked(&file, previous, &text)
    } else if before.is_some() {
        fs::remove_file(&file).map_err(|e| Error::io(file, e))
    } else {
        Err(invalid())
    }
}
