//! The story's records besides the Codex: calendars, times, events, facts
//! (who knows what, when) and threads, and what's derived from them: the
//! timeline, knowledge at a point in the story, and staleness
//! (`docs/design/file-formats/story-records.md`).
//!
//! - [`calendar`]: calendar files and the tick line they map to.
//! - [`time`]: dates, times as written in records, and resolved spans.
//! - [`records`]: events, facts and threads as files.
//! - [`timeline`]: story order and reading order of events and documents.
//! - [`knowledge`]: each character's state of each fact at a position.
//! - [`continuity`]: what the POV and reader know in a document and across a move.
//! - [`stale`]: source hashes and which records are stale.

pub mod calendar;
pub mod continuity;
pub mod field_facts;
pub mod knowledge;
pub mod predicates;
pub mod records;
pub mod stale;
pub mod structured;
pub mod time;
pub mod timeline;

pub use calendar::{Calendar, CalendarSystem, Calendars, Holiday, ResolvedHoliday};
pub use field_facts::{
    FieldFactCandidate, FieldFactSource, change_anchor_to_span, display_field_value, is_canonical_field,
    render_field_statement,
};
pub use predicates::{
    BUILTIN_CATEGORIES, CAT_AFFILIATIONS, CAT_PLACES, CAT_PREFERENCES, CAT_RELATIONSHIPS, PREDICATES_FILE,
    PredicateCatalog, PredicateDef, PredicateFile, SelfAwareness, TargetMode, category_label,
};
pub use records::{Event, Fact, RecordKind, RecordRef, StoryRecord, Thread};
pub use structured::{
    EntityFactView, FactObject, FactSpan, FactStructure, FactViewSide, SpanAnchor, ValidityStatus, format_anchor,
    format_span_label, is_self_known_for, render_third_person, sync_fact_structure, validity_at_point,
    view_for_entity,
};
pub use time::{Date, Span, TimeSpec};

#[cfg(test)]
mod tests;
