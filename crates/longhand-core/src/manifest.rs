//! `longhand.toml`, the file that marks a folder as a Longhand project.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MANIFEST_FILE: &str = "longhand.toml";

/// Version of the on-disk format this build writes.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    /// On-disk format version, for future migrations.
    pub format: u32,
    /// Stable identity of the project. Caches and UI state are keyed by it,
    /// so moving the folder loses nothing.
    pub id: Uuid,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// Keys this version doesn't know, kept so they survive a save.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Manifest {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            format: FORMAT_VERSION,
            id: Uuid::new_v4(),
            title: title.into(),
            author: String::new(),
            extra: toml::Table::new(),
        }
    }
}
