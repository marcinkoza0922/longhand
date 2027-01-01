//! A submission is a named snapshot with its own file. The name, revision,
//! export settings and paragraph map are published in a single write.
//! Listing snapshots only decodes the header, even for a whole novel.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Author, CommitOutcome, Snapshot, Vcs, Versioning, history, vcs};
use crate::manuscript::sample::IncludedChapter;
use crate::scene::DocumentStatus;
use crate::{Error, Result, Slug};

const DIR: &str = "submissions";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub manuscript: Option<Slug>,
    pub title: String,
    pub byline: String,
    pub language: String,
    pub preset: String,
    pub format: String,
    pub layout: String,
    pub paper: Option<String>,
    pub font: Option<String>,
    pub contact_included: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_images: Option<bool>,
    pub highlights: bool,
    pub cover_blake3: Option<String>,
    pub min_status: Option<DocumentStatus>,
    pub selection: String,
    pub limit: Option<usize>,
    pub words: usize,
    pub chapters: Vec<String>,
    pub partial: bool,
    pub output_blake3: String,
    pub sent_at: Option<i64>,
}

pub fn fingerprint(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    #[serde(flatten)]
    pub draft: Snapshot,
    pub paragraphs: Vec<IncludedChapter>,
}

fn file(id: Uuid) -> String {
    format!("{DIR}/{id}.json")
}

pub(super) fn is_record(path: &str) -> bool {
    path.strip_prefix("submissions/")
        .and_then(|p| p.strip_suffix(".json"))
        .is_some_and(|id| Uuid::try_parse(id).is_ok())
}

fn check_dir(root: &Path) -> Result<bool> {
    let path = root.join(DIR);
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_dir() => Ok(true),
        Ok(_) => Err(Error::Invalid("The submissions folder cannot be a link or a file.".into())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(Error::io(&path, e)),
    }
}

fn read<T: serde::de::DeserializeOwned>(root: &Path, id: Uuid) -> Result<(String, T)> {
    check_dir(root)?;
    let path = root.join(file(id));
    if !fs::symlink_metadata(&path).map_err(|e| Error::io(&path, e))?.is_file() {
        return Err(Error::Invalid("A submission must be an ordinary file.".into()));
    }
    let text = crate::fsutil::read_to_string(&path)?;
    let data = serde_json::from_str(&text).map_err(|e| Error::parse(&path, e))?;
    Ok((text, data))
}

pub fn load(root: &Path, id: Uuid) -> Result<Record> {
    let (_, record) = read::<Record>(root, id)?;
    if record.draft.id != id || record.draft.submission.is_none() {
        return Err(Error::Invalid(format!("Invalid submission {id}.")));
    }
    Ok(record)
}

/// The sent words come from the export map. Check its source ranges against
/// the pinned scenes, even if the export code has changed since then.
pub(crate) fn baseline(root: &Path, draft: &Snapshot) -> Result<Record> {
    use crate::scene::{SCENES_DIR, DocumentFile, DocumentMeta, UNTITLED};

    let record = load(root, draft.id)?;
    if record.draft != *draft || record.paragraphs.is_empty() {
        return Err(Error::Invalid("The submission changed or has no paragraph map. Choose another export.".into()));
    }
    let unavailable = || Error::Invalid(
        "The source draft is unavailable. Recover the project with history or choose a different export.".into(),
    );
    let repo = gix::open(root).map_err(|_| unavailable())?;
    let commit = history::resolve(&repo, &draft.commit).map_err(|_| unavailable())?;
    for scene in record.paragraphs.iter().flat_map(|c| &c.scenes) {
        let path = format!("{SCENES_DIR}/{}.html", scene.id);
        let data = history::blob_at(&repo, commit, &path)?.ok_or_else(unavailable)?;
        let source = DocumentFile::parse(Path::new(&path), std::str::from_utf8(&data).map_err(vcs)?, || {
            DocumentMeta::new(scene.id.clone(), UNTITLED)
        })?;
        if scene.paragraphs.iter().any(|p| source.prose().get(p.source.clone()).is_none()) {
            return Err(unavailable());
        }
    }
    Ok(record)
}

pub(super) fn list(root: &Path) -> Result<Vec<Snapshot>> {
    let mut drafts = Vec::new();
    if !check_dir(root)? {
        return Ok(drafts);
    }
    let path = root.join(DIR);
    for entry in fs::read_dir(&path).map_err(|e| Error::io(&path, e))? {
        let entry = entry.map_err(|e| Error::io(&path, e))?;
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|s| s.strip_suffix(".json")).and_then(|id| Uuid::try_parse(id).ok())
        else {
            continue;
        };
        let (_, draft) = read::<Snapshot>(root, id)?;
        if draft.id != id || draft.submission.is_none() {
            return Err(Error::Invalid(format!("Invalid submission {id}.")));
        }
        drafts.push(draft);
    }
    drafts.sort_by_key(|draft| draft.id);
    Ok(drafts)
}

impl Vcs {
    pub fn record_submission(
        &mut self,
        record: &Record,
        author: &Author,
        limits: &Versioning,
    ) -> Result<CommitOutcome> {
        let draft = &record.draft;
        let repo = gix::open(&self.root).map_err(vcs)?;
        history::resolve(&repo, &draft.commit)?;
        if draft.submission.is_none() {
            return Err(Error::Invalid("Missing export settings.".into()));
        }
        if !check_dir(&self.root)? {
            let path = self.root.join(DIR);
            fs::create_dir(&path).map_err(|e| Error::io(&path, e))?;
        }
        let file = file(draft.id);
        if self.root.join(&file).try_exists().map_err(|e| Error::io(self.root.join(&file), e))? {
            if load(&self.root, draft.id)? == *record {
                return Ok(CommitOutcome::default());
            }
            return Err(Error::Invalid("A different submission already uses that ID.".into()));
        }
        let text = serde_json::to_string_pretty(record).map_err(|e| Error::serialize("submission", e))?;
        let message = format!("Recorded export “{}”", draft.name);
        self.publish(&file, None, text, &message, author, limits)
    }

    pub fn confirm_sent(&mut self, draft: &Snapshot, author: &Author, limits: &Versioning) -> Result<CommitOutcome> {
        let (before, mut record) = read::<Record>(&self.root, draft.id)?;
        if &record.draft != draft {
            return Err(Error::Invalid("This export changed. Reopen Snapshots and backups.".into()));
        }
        let summary =
            record.draft.submission.as_mut().ok_or_else(|| Error::Invalid("Missing export settings.".into()))?;
        if summary.sent_at.is_some() {
            return Err(Error::Invalid("Already marked as sent.".into()));
        }
        summary.sent_at = Some(jiff::Timestamp::now().as_second());
        let text = serde_json::to_string_pretty(&record).map_err(|e| Error::serialize("submission", e))?;
        let message = format!("Confirmed “{}” was sent", draft.name);
        self.publish(&file(draft.id), Some(before), text, &message, author, limits)
    }
}
