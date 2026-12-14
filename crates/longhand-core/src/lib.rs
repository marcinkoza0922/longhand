//! Project model and file formats for Longhand.
//!
//! This crate has no GUI dependencies. The desktop app and the
//! `longhand mcp` server (`crates/longhand-mcp`) both build on it. See
//! `docs/design/file-formats/README.md` for the formats it implements.

pub mod agent;
pub mod autocorrect;
pub mod annotation;
pub mod diff;
pub mod document;
pub mod entity;
pub mod export;
pub mod format;
pub mod error;
pub mod frontmatter;
mod fsutil;
pub mod generated;
pub mod id;
pub mod import;
pub mod language;
pub mod manifest;
pub mod manuscript;
pub mod markdown;
pub mod mentions;
pub mod motion;
pub mod project;
pub mod proposal;
pub mod scene;
pub mod stats;
pub mod story;
pub mod structure;
pub mod text;
pub mod vcs;

pub use error::{Error, Result};
pub use id::Slug;
pub use project::{ExternalChanges, Problem, Project};
