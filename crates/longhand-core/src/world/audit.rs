//! Character travel-continuity audit (`audit_travel`): checks consecutive
//! dated events/scenes for each character against travel-time floors using
//! fuzzy `[start, end)` tick intervals.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::geography::entity_display_name;
use super::solver::{DistanceSource, estimate_travel_with};
use super::units::format_number;
use crate::entity::StoryPoint;
use crate::num::LossyFrom as _;
use crate::story::records::Event;
use crate::story::time::TimeRef;
use crate::{Project, Slug};

/// Verdict for one character transition between two dated appearances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TravelVerdict {
    /// `floor > max_elapsed` (impossible even at opposite edges of fuzzy date spans).
    Impossible,
    /// `min_elapsed < floor <= max_elapsed` (possible only with tight timing inside the date spans).
    Tight,
    /// `floor <= min_elapsed` (plausible with the fastest available mode).
    Plausible,
}

impl TravelVerdict {
    pub fn label(self) -> &'static str {
        match self {
            Self::Impossible => "Impossible",
            Self::Tight => "Tight",
            Self::Plausible => "Plausible",
        }
    }
}

/// One audited character movement from one dated event/scene to the next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TravelAuditEntry {
    pub character: Slug,
    pub character_name: String,
    pub from_ref: String,
    pub to_ref: String,
    pub from_location: Slug,
    pub from_location_name: String,
    pub to_location: Slug,
    pub to_location_name: String,
    pub min_elapsed_secs: f64,
    pub max_elapsed_secs: f64,
    pub fastest_mode: Option<Slug>,
    pub fastest_mode_name: Option<String>,
    pub floor_secs: Option<f64>,
    pub distance_source: DistanceSource,
    pub distance_display: Option<String>,
    pub verdict: TravelVerdict,
    pub summary: String,
}

/// Aggregate result of [`audit_travel`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TravelAudit {
    pub entries: Vec<TravelAuditEntry>,
    pub checked_transitions: usize,
    pub unmapped_transitions: usize,
}

struct Appearance {
    start: i64,
    end: i64,
    location: Slug,
    ref_label: String,
    story_point: StoryPoint,
}

/// Audit character travel across dated events (and dated scenes with a custom
/// `location` field) in story order.
///
/// If `character_filter` is `Some`, checks only that character.
/// If `mode_filter` is `Some`, uses only that travel mode (or Vehicle ID);
/// otherwise uses the fastest active mode for each leg.
/// If `only_flagged` is `true`, returns only `Impossible` and `Tight` entries.
pub fn audit_travel(
    project: &Project,
    character_filter: Option<&Slug>,
    mode_filter: Option<&Slug>,
    only_flagged: bool,
) -> TravelAudit {
    let timeline = project.timeline();
    let reading = project.reading_order();
    let hours_per_day = project.default_hours_per_day();

    let mut by_char: BTreeMap<Slug, Vec<Appearance>> = BTreeMap::new();

    // 1. Dated events with a location and participants.
    for (id, event) in project.records::<Event>() {
        let Some(loc) = &event.location else { continue };
        let Some(span) = timeline.span(&TimeRef::Event(id.clone())) else { continue };
        for who in &event.participants {
            if character_filter.is_some_and(|c| c != who) {
                continue;
            }
            by_char.entry(who.clone()).or_default().push(Appearance {
                start: span.start,
                end: span.end,
                location: loc.clone(),
                ref_label: format!("event:{id} ({})", event.title),
                story_point: StoryPoint::Event(id.clone()),
            });
        }
    }

    // 2. Dated scenes with a POV character and a custom `location` field.
    for (id, scene) in project.scenes() {
        let Some(pov) = &scene.meta().pov else { continue };
        if character_filter.is_some_and(|c| c != pov) {
            continue;
        }
        let Some(loc) = scene.meta().custom.get("location").and_then(|v| v.as_str()).and_then(|s| Slug::new(s).ok())
        else {
            continue;
        };
        let Some(span) = timeline.span(&TimeRef::Scene(id.clone())) else { continue };
        by_char.entry(pov.clone()).or_default().push(Appearance {
            start: span.start,
            end: span.end,
            location: loc,
            ref_label: format!("scene:{id} ({})", scene.meta().title),
            story_point: StoryPoint::Scene(id.clone()),
        });
    }

    let mut audit = TravelAudit::default();
    for (char_id, mut appearances) in by_char {
        appearances.sort_by_key(|a| (a.start, a.end));
        let char_name = entity_display_name(project, &timeline, &reading, &char_id, None);
        for pair in appearances.windows(2) {
            let [a, b] = pair else { continue };
            if a.location == b.location {
                continue;
            }
            audit.checked_transitions += 1;
            let max_elapsed = f64::lossy_from((b.end - a.start).max(0));
            let min_elapsed = f64::lossy_from((b.start - a.end).max(0));
            let est = estimate_travel_with(
                project,
                &timeline,
                &reading,
                &a.location,
                &b.location,
                Some(&a.story_point),
                mode_filter,
            );
            let best = est.estimates.iter().find(|e| e.floor_secs.is_some());
            let Some(best) = best else {
                audit.unmapped_transitions += 1;
                continue;
            };
            let floor = best.floor_secs.unwrap_or(0.0);
            let verdict = if floor > max_elapsed + 1.0 {
                TravelVerdict::Impossible
            } else if floor > min_elapsed + 1.0 {
                TravelVerdict::Tight
            } else {
                TravelVerdict::Plausible
            };
            if only_flagged && verdict == TravelVerdict::Plausible {
                continue;
            }
            let summary = format!(
                "{}: {} → {} ({} via {}) requires at least {}, window is {}–{}",
                verdict.label(),
                est.from_name,
                est.to_name,
                best.distance_display.as_deref().unwrap_or("unknown distance"),
                best.mode_name,
                format_duration_secs(floor, hours_per_day),
                format_duration_secs(min_elapsed, hours_per_day),
                format_duration_secs(max_elapsed, hours_per_day),
            );
            audit.entries.push(TravelAuditEntry {
                character: char_id.clone(),
                character_name: char_name.clone(),
                from_ref: a.ref_label.clone(),
                to_ref: b.ref_label.clone(),
                from_location: a.location.clone(),
                from_location_name: est.from_name,
                to_location: b.location.clone(),
                to_location_name: est.to_name,
                min_elapsed_secs: min_elapsed,
                max_elapsed_secs: max_elapsed,
                fastest_mode: Some(best.mode_id.clone()),
                fastest_mode_name: Some(best.mode_name.clone()),
                floor_secs: Some(floor),
                distance_source: best.source.clone(),
                distance_display: best.distance_display.clone(),
                verdict,
                summary,
            });
        }
    }
    audit
}

/// Format a duration in seconds cleanly using calendar `hours_per_day`.
pub fn format_duration_secs(secs: f64, hours_per_day: f64) -> String {
    if !secs.is_finite() || secs <= 0.0 {
        return "0m".into();
    }
    let day = hours_per_day.max(1.0) * 3_600.0;
    let year = 365.25 * 86_400.0;
    if secs >= year * 2.0 {
        return format!("{} yr", format_number(secs / year));
    }
    if secs >= day {
        let days = (secs / day).floor();
        let rem_hours = ((secs - days * day) / 3_600.0).round();
        if rem_hours >= 1.0 && days < 30.0 {
            return format!("{days:.0}d {rem_hours:.0}h");
        }
        return format!("{days:.0}d");
    }
    if secs >= 3_600.0 {
        let hours = (secs / 3_600.0).floor();
        let mins = ((secs - hours * 3_600.0) / 60.0).round();
        if mins >= 1.0 && hours < 12.0 {
            return format!("{hours:.0}h {mins:.0}m");
        }
        return format!("{hours:.0}h");
    }
    if secs >= 60.0 {
        return format!("{:.0}m", (secs / 60.0).round());
    }
    format!("{:.0}s", secs.round())
}
