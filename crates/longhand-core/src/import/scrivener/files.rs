//! Where a Scrivener project keeps each binder item's files: its text,
//! synopsis, notes, comments and media, in Scrivener 3's `Files/Data/` or
//! Scrivener 2's `Files/Docs/` layout, with only safe ids and extensions.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::binder::{Binder, Item, Kind};

/// Where the project keeps its documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// Scrivener 3: `Files/Data/<UUID>/content.rtf`, `synopsis.txt`,
    /// `notes.rtf`, `content.comments`, `content.<ext>`.
    Data,
    /// Scrivener 2 and earlier: `Files/Docs/<ID>.rtf`, `<ID>_synopsis.txt`,
    /// `<ID>_notes.rtf`, `<ID>.links` or `<ID>.comments`, `<ID>.<ext>`.
    Docs,
}

/// The files of one binder item. Missing ones are `None`: an empty
/// document has no file.
#[derive(Debug, Default)]
pub(super) struct ItemFiles {
    pub(super) content: Option<PathBuf>,
    pub(super) synopsis: Option<PathBuf>,
    pub(super) notes: Option<PathBuf>,
    /// The comments and linked footnotes beside the text.
    pub(super) comments: Option<PathBuf>,
    /// A media file: an image, a PDF.
    pub(super) media: Option<PathBuf>,
}

/// Finds each item's files.
pub(super) struct Files {
    layout: Layout,
    data: PathBuf,
    docs: PathBuf,
    /// `Files/Docs` listed once: file names by the ID they start with.
    docs_listing: HashMap<String, Vec<String>>,
}

impl Files {
    /// Pick the layout from the ids the binder has and the files that
    /// exist: Scrivener 2.x projects have UUIDs too, but keep their files
    /// under their numbers.
    pub(super) fn new(root: &Path, binder: &Binder) -> Self {
        let data = root.join("Files").join("Data");
        let docs = root.join("Files").join("Docs");
        let mut docs_listing: HashMap<String, Vec<String>> = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(&docs) {
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry.file_name().to_string_lossy().into_owned();
                let id: String = name.chars().take_while(|c| c.is_ascii_digit()).collect();
                if !id.is_empty() {
                    docs_listing.entry(id).or_default().push(name);
                }
            }
        }
        #[expect(clippy::iter_over_hash_type, reason = "sorts each list in place; the order of lists doesn't matter")]
        for names in docs_listing.values_mut() {
            names.sort();
        }
        let (mut data_hits, mut docs_hits, mut uuids, mut ids) = (0, 0, 0, 0);
        let mut stack: Vec<&Item> = binder.items.iter().collect();
        while let Some(item) = stack.pop() {
            if let Some(uuid) = item.uuid.as_deref().filter(|u| is_safe_id(u)) {
                uuids += 1;
                data_hits += usize::from(data.join(uuid).is_dir());
            }
            if let Some(id) = item.id.as_deref().filter(|i| is_safe_id(i)) {
                ids += 1;
                docs_hits += usize::from(docs_listing.contains_key(id));
            }
            stack.extend(&item.children);
        }
        let layout = if data_hits != docs_hits {
            if data_hits > docs_hits { Layout::Data } else { Layout::Docs }
        } else if data.is_dir() || ids == 0 || (uuids > 0 && !docs.is_dir()) {
            // No document has a file: go by the folders and ids there are.
            Layout::Data
        } else {
            Layout::Docs
        };
        Self { layout, data, docs, docs_listing }
    }

    pub(super) fn of(&self, item: &Item) -> ItemFiles {
        // The extension the binder records, for a media item's file.
        let ext = item.file_extension.as_deref().filter(|e| is_safe_extension(e) && !e.eq_ignore_ascii_case("rtf"));
        let is_media = item.kind == Kind::Other;
        match self.layout {
            Layout::Data => {
                let Some(uuid) = item.uuid.as_deref().filter(|u| is_safe_id(u)) else { return ItemFiles::default() };
                let dir = self.data.join(uuid);
                let existing = |name: &str| Some(dir.join(name)).filter(|p| p.is_file());
                // `content.<ext>`; if the binder doesn't say which, the one
                // there is.
                let media = || {
                    ext.and_then(|e| existing(&format!("content.{e}"))).or_else(|| {
                        let mut names: Vec<String> = std::fs::read_dir(&dir)
                            .into_iter()
                            .flatten()
                            .filter_map(|e| e.ok())
                            .map(|e| e.file_name().to_string_lossy().into_owned())
                            .filter(|n| n.strip_prefix("content.").is_some_and(is_media_extension))
                            .collect();
                        names.sort();
                        names.first().and_then(|n| existing(n))
                    })
                };
                ItemFiles {
                    content: existing("content.rtf").or_else(|| existing("content.rtfd/TXT.rtf")),
                    synopsis: existing("synopsis.txt"),
                    notes: existing("notes.rtf").or_else(|| existing("notes.rtfd/TXT.rtf")),
                    comments: existing("content.comments"),
                    media: if is_media { media() } else { None },
                }
            }
            Layout::Docs => {
                let Some(id) = item.id.as_deref().filter(|i| is_safe_id(i)) else { return ItemFiles::default() };
                let Some(names) = self.docs_listing.get(id) else { return ItemFiles::default() };
                let existing = |name: &str| Some(self.docs.join(name)).filter(|p| p.is_file());
                let media = || {
                    ext.and_then(|e| existing(&format!("{id}.{e}"))).or_else(|| {
                        names
                            .iter()
                            .filter(|n| {
                                n.strip_prefix(id).and_then(|r| r.strip_prefix('.')).is_some_and(is_media_extension)
                            })
                            .find_map(|n| existing(n))
                    })
                };
                ItemFiles {
                    content: existing(&format!("{id}.rtf")).or_else(|| existing(&format!("{id}.rtfd/TXT.rtf"))),
                    synopsis: existing(&format!("{id}_synopsis.txt")),
                    notes: existing(&format!("{id}_notes.rtf")),
                    comments: existing(&format!("{id}.comments")).or_else(|| existing(&format!("{id}.links"))),
                    media: if is_media { media() } else { None },
                }
            }
        }
    }
}

/// A UUID or numeric ID that is safe to use in a path.
fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn is_safe_extension(ext: &str) -> bool {
    !ext.is_empty() && ext.len() <= 16 && ext.chars().all(|c| c.is_ascii_alphanumeric())
}

/// An extension of a media file, not of one of Scrivener's own files.
fn is_media_extension(ext: &str) -> bool {
    is_safe_extension(ext)
        && !["rtf", "rtfd", "comments", "links", "styles", "txt", "checksum"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
}
