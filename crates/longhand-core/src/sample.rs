//! The sample novel, "Harbour": eight scenes of a novel under way, with a
//! Codex, a timeline in a calendar of its own, threads, facts, findings,
//! comments and writing sessions, for a new writer to look around in and for
//! the development tools to shoot (`docs/design/sample-novel.md`).
//!
//! Its files are in `crates/longhand-core/sample` and built into the app.
//! They have two problems on purpose, for the tools: an orphaned comment, and
//! two records that don't match their scenes. [`create`] leaves those out;
//! [`create_with_problems`] has them.

use std::fs;
use std::path::Path;

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Span, Timestamp};

use crate::error::{Error, Result};
use crate::fsutil::write_atomic;
use crate::manifest::MANIFEST_FILE;
use crate::{Project, stats};

/// What it is called, and its folder.
pub const TITLE: &str = "Harbour";

macro_rules! sample {
    ($path:literal) => {
        ($path, include_str!(concat!("../sample/", $path)))
    };
}

macro_rules! sample_bytes {
    ($path:literal) => {
        ($path, include_bytes!(concat!("../sample/", $path)).as_slice())
    };
}

/// Every file, by its path in the project.
const FILES: &[(&str, &str)] = &[
    sample!("annotations/untitled-scene.jsonl"),
    sample!("related.toml"),
    sample!("item-links/0849262d-7f8f-407f-9f35-da74b59aaea8.toml"),
    sample!("item-links/30a06871-70fe-4892-aac1-b8ff38cbca96.toml"),
    sample!("item-links/70148491-5765-4abb-855f-97ad245acd32.toml"),
    sample!("item-links/a0cee5f9-d90a-457c-b50c-7d7d0474a5f5.toml"),
    sample!("item-links/b78c17f1-62db-4ba7-b4d8-aaa1211f16ec.toml"),
    sample!("codex/calendars/calder.toml"),
    sample!("codex/main-characters/admiral-hale.md"),
    sample!("codex/main-characters/mara-voss.md"),
    sample!("codex/supporting-characters/tobin-hale.md"),
    sample!("codex/factions/the-tide-guild.md"),
    sample!("codex/locations/dockside.md"),
    sample!("issues/how-tobin-knew-her.toml"),
    sample!("issues/maras-bag.toml"),
    sample!("issues/the-red-ink.toml"),
    sample!("issues/whose-letter-it-is.toml"),
    sample!("codex/facts/admiral-is-maras-father.toml"),
    sample!("codex/facts/tobin-owes-the-guild.toml"),
    sample!("manuscript/longhand.css"),
    sample!("manuscript/scenes/the-audience.html"),
    sample!("manuscript/scenes/the-counterfoil.html"),
    sample!("manuscript/scenes/the-crossing.html"),
    sample!("manuscript/scenes/the-lantern.html"),
    sample!("manuscript/scenes/the-letter.html"),
    sample!("manuscript/scenes/the-passenger-list.html"),
    sample!("manuscript/scenes/the-summer-house.html"),
    sample!("manuscript/scenes/untitled-scene.html"),
    sample!("manuscript/structure.toml"),
    sample!("notes/Act two/The flood.md"),
    sample!("notes/Ideas.md"),
    sample!("notes/The ferryman.md"),
    sample!("suggestions/p-7c1e.toml"),
    sample!("suggestions/p-9d04.toml"),
    sample!("stats/sessions.jsonl"),
    sample!("threads/smuggling-ring.toml"),
    sample!("threads/the-inheritance.toml"),
    sample!("codex/events/mara-arrives.md"),
    sample!("codex/events/mara-is-born.md"),
    sample!("codex/events/mara-reads-the-letter.md"),
    sample!("codex/events/supper-at-the-lantern.md"),
    sample!("codex/events/the-affair.md"),
    sample!("codex/events/the-audience-held.md"),
    sample!("codex/events/the-run-to-the-teeth.md"),
    sample!("codex/events/tobin-borrows.md"),
];

/// Manuscript illustrations and research files, by their path in the project.
pub(crate) const BINARY_FILES: &[(&str, &[u8])] = &[
    sample_bytes!("media/admiralty-plate.webp"),
    sample_bytes!("media/dockside-quay.webp"),
    sample_bytes!("media/port-calder-map.webp"),
    sample_bytes!("media/sealed-letter.webp"),
    sample_bytes!("research/Bells.mp3"),
    sample_bytes!("research/Pilot.epub"),
    sample_bytes!("research/Quayside.mp4"),
    sample_bytes!("research/Register.pdf"),
];

/// What its `longhand.toml` has besides what every novel's has. The prose is
/// British ("harbourmaster", "quarrelled"); dates are in its own calendar.
const SETTINGS: &str = r#"
format = 16

[language]
dialect = "british"

[timeline]
calendar = "calder"

[goals]
words = 60000
daily = 600
session = 500
"#;

/// Make the sample novel in `dir`, which must not exist or be empty. Its
/// writing sessions end today, and its deadline is half a year away.
pub fn create(dir: &Path) -> Result<Project> {
    let mut project = create_with_problems(dir)?;
    for stale in project.stale_records() {
        project.mark_up_to_date(&stale.record)?;
    }
    let scenes: Vec<_> = project.structure.documents().cloned().collect();
    for scene in scenes {
        let mut notes = project.annotations(&scene);
        let orphans: Vec<String> = notes.orphans().map(|note| note.id.clone()).collect();
        for id in &orphans {
            notes.remove(id);
        }
        if !orphans.is_empty() {
            project.set_annotations(&scene, notes)?;
        }
    }
    Ok(project)
}

/// Like [`create`], with the problems the development tools need to show.
pub fn create_with_problems(dir: &Path) -> Result<Project> {
    create_with_problems_at(dir, Timestamp::now(), &TimeZone::system())
}

/// Reproduce the sample's goals and writing sessions on a specified day.
pub fn create_with_problems_at(dir: &Path, now: Timestamp, tz: &TimeZone) -> Result<Project> {
    let root = Project::create(dir, TITLE)?.root().to_path_buf();
    for (path, text) in FILES {
        let path = root.join(path);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|e| Error::io(folder, e))?;
        }
        write_atomic(&path, text.as_bytes())?;
    }
    for (path, bytes) in BINARY_FILES {
        let path = root.join(path);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|e| Error::io(folder, e))?;
        }
        write_atomic(&path, bytes)?;
    }
    write_settings(&root.join(MANIFEST_FILE), now, tz)?;
    move_sessions(&root, now, tz)?;
    Project::open(&root)
}

fn write_settings(manifest: &Path, now: Timestamp, tz: &TimeZone) -> Result<()> {
    let text = fs::read_to_string(manifest).map_err(|e| Error::io(manifest, e))?;
    let mut table: toml::Table = text.parse().map_err(|e| Error::parse(manifest, e))?;
    let mut settings: toml::Table = SETTINGS.parse().map_err(|e| Error::parse(manifest, e))?;
    let today = now.to_zoned_datetime(tz.clone()).date();
    if let (Ok(deadline), Some(goals)) =
        (today.checked_add(Span::new().months(6)), settings.get_mut("goals").and_then(toml::Value::as_table_mut))
    {
        goals.insert("deadline".into(), deadline.to_string().into());
    }
    table.extend(settings);
    write_atomic(manifest, table.to_string().as_bytes())
}

/// Move the writing sessions by whole days, so the last one is today and
/// Progress has a current month to show.
fn move_sessions(root: &Path, now: Timestamp, tz: &TimeZone) -> Result<()> {
    let today = stats::local_date(now, tz);
    let (mut sessions, _) = stats::read(root)?;
    let Some(last) = sessions.iter().map(|s| stats::local_date(s.start, tz)).max() else { return Ok(()) };
    let shift = SignedDuration::from_hours(24 * stats::days_between(last, today));
    let path = stats::sessions_path(root);
    let mut text = String::new();
    for session in &mut sessions {
        session.start = session.start.checked_add(shift).map_err(|e| Error::parse(&path, e))?;
        session.end = session.end.checked_add(shift).map_err(|e| Error::parse(&path, e))?;
        text.push_str(&session.to_line());
        text.push('\n');
    }
    write_atomic(&path, text.as_bytes())
}

#[cfg(test)]
mod tests;
