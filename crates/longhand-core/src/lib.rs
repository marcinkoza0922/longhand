//! Project model and file formats for Longhand.
//!
//! This crate has no GUI dependencies. The desktop app and the
//! `longhand mcp` server (`crates/longhand-mcp`) both build on it. See
//! `docs/design/file-formats/README.md` for the formats it implements.

// Tests may slice strings, cast with `as` and match with `_`: a panic or a
// wrong value there is a failed test. Non-test code is still checked, in the
// build without `cfg(test)`. (clippy.toml exempts tests from the rest.)
#![cfg_attr(
    test,
    allow(
        clippy::string_slice,
        clippy::as_conversions,
        clippy::wildcard_enum_match_arm,
        reason = "a panic or a wrong value in a test is a failed test"
    )
)]

pub mod agent;
pub mod annotation;
pub mod autocorrect;
pub mod collation;
pub mod color_palette;
pub mod dataset;
pub mod diff;
pub mod document;
pub mod draft;
pub mod cells;
pub mod entity;
pub mod error;
pub mod export;
pub mod fields;
pub mod filename;
pub mod folder_icon;
pub mod format;
pub mod frontmatter;
mod fsutil;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod generated;
pub mod id;
pub mod import;
pub mod issue;
pub mod items;
pub mod language;
pub mod levels;
pub mod manifest;
pub mod manuscript;
pub mod markdown;
pub mod media;
pub mod mentions;
pub mod motion;
pub mod note;
pub mod num;
pub mod project;
pub mod record_suggestion;
pub mod related;
pub mod research;
pub mod review;
pub mod sample;
pub mod scene;
pub mod search;
pub mod stats;
pub mod story;
pub mod structure;
pub mod templates;
pub mod text;
pub mod vcs;
pub mod views;
pub mod web;
pub mod world;

pub use error::{Error, Result};
pub use id::Slug;
pub use project::{neighbours, ExternalChanges, Problem, Project};
