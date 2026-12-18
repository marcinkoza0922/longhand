//! The story's records besides the Codex: calendars, times, events, facts
//! (who knows what, when) and threads, and what's derived from them: the
//! timeline, knowledge at a point in the story, and staleness
//! (`docs/design/file-formats/story-records.md`).
//!
//! - [`calendar`]: calendar files and the tick line they map to.
//! - [`time`]: dates, times as written in records, and resolved spans.
//! - [`records`]: events, facts and threads as files.
//! - [`timeline`]: story order and reading order of events and scenes.
//! - [`knowledge`]: each character's state of each fact at a position.
//! - [`continuity`]: the POV and the reader in a scene and across a move.
//! - [`stale`]: source hashes and which records are stale.

pub mod calendar;
pub mod continuity;
pub mod fact_groups;
pub mod knowledge;
pub mod records;
pub mod stale;
pub mod time;
pub mod timeline;

pub use calendar::{Calendar, CalendarSystem, Calendars, Holiday, ResolvedHoliday};
pub use fact_groups::{FactGroup, GroupKnowledgeStatus, GroupKnowledgeSummary, compound_fact_hint};
pub use records::{Event, Fact, RecordKind, RecordRef, StoryRecord, Thread};
pub use time::{Date, Span, TimeSpec};

#[cfg(test)]
mod tests;
