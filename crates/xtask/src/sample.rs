//! The sample project that `shot` and `export` start from: a fresh project
//! with the sample Codex, scenes and story records of `crates/xtask/sample`,
//! its writing sessions moved up to today.

use std::path::{Path, PathBuf};
use std::fs;

use longhand_core::Project;

use crate::{Result, copy_dir};

/// A fresh project with the current default types, plus the sample Codex,
/// scenes and story records from `crates/xtask/sample`.
pub(crate) fn sample_project(dir: &Path) -> Result<PathBuf> {
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    let project = Project::create(dir, "Harbour")?;
    copy_dir(&crate::manifest_dir().join("sample"), project.root())?;
    // The sample's prose is British ("harbourmaster", "quarrelled").
    let manifest = project.root().join(longhand_core::manifest::MANIFEST_FILE);
    let mut table: toml::Table = fs::read_to_string(&manifest)?.parse()?;
    table.insert("language".into(), toml::Table::from_iter([("dialect".to_owned(), "british".into())]).into());
    // Dates are in the sample's own calendar (codex/calendars/calder.toml).
    table.insert("timeline".into(), toml::Table::from_iter([("calendar".to_owned(), "calder".into())]).into());
    // Goals, with the deadline half a year from today.
    let today = jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::system()).date();
    let deadline = today.checked_add(jiff::Span::new().months(6))?;
    let goals = toml::Table::from_iter([
        ("words".to_owned(), toml::Value::Integer(60_000)),
        ("deadline".to_owned(), deadline.to_string().into()),
        ("daily".to_owned(), toml::Value::Integer(600)),
        ("session".to_owned(), toml::Value::Integer(500)),
    ]);
    table.insert("goals".into(), goals.into());
    // Two revision passes; Arrival has marks of both.
    let pass = |id: &str, name: &str, color: &str| {
        toml::Value::from(toml::Table::from_iter([
            ("id".to_owned(), id.into()),
            ("name".to_owned(), name.into()),
            ("color".to_owned(), color.into()),
        ]))
    };
    let passes = vec![pass("trim", "Pass 1 – trim", "thread-1"), pass("dialogue", "Pass 2 – dialogue", "thread-3")];
    table.insert("revision".into(), toml::Table::from_iter([("passes".to_owned(), passes.into())]).into());
    fs::write(&manifest, toml::to_string(&table)?)?;
    shift_sessions(project.root(), today)?;
    Ok(project.root().canonicalize()?)
}

/// A new novel, as New project makes it: one empty scene and the default types.
pub(crate) fn new_project(dir: &Path) -> Result<PathBuf> {
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(Project::create(dir, "New Novel")?.root().canonicalize()?)
}

/// Move the sample's writing sessions by whole days, so the last one is
/// today and Progress has a current month to show.
fn shift_sessions(root: &Path, today: jiff::civil::Date) -> Result<()> {
    use longhand_core::stats;
    let tz = jiff::tz::TimeZone::system();
    let (mut sessions, problems) = stats::read(root)?;
    if let Some(problem) = problems.first() {
        return Err(format!("{}: {}", problem.path.display(), problem.message).into());
    }
    let Some(last) = sessions.iter().map(|s| stats::local_date(s.start, &tz)).max() else { return Ok(()) };
    let shift = jiff::SignedDuration::from_hours(24 * stats::days_between(last, today));
    let mut text = String::new();
    for session in &mut sessions {
        session.start = session.start.checked_add(shift)?;
        session.end = session.end.checked_add(shift)?;
        text.push_str(&session.to_line());
        text.push('\n');
    }
    fs::write(stats::sessions_path(root), text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_project_opens_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let root = sample_project(&dir.path().join("Harbour")).unwrap();
        let project = Project::open(&root).unwrap();
        assert!(project.problems.is_empty(), "{:?}", project.problems);
        let mara = longhand_core::Slug::new("mara-voss").unwrap();
        assert!(project.entity(&mara).is_some());
        let scene = longhand_core::Slug::new("untitled-scene").unwrap();
        assert!(!project.mentions().entities_in(&scene).is_empty(), "the scene mentions the Codex");
        assert_eq!(project.linker().ambiguous().len(), 1, "“Hale” is ambiguous");
        // Annotations: all placed but one orphan; the no-link is on the
        // second “Hale”, not Tobin's.
        let notes = project.annotations(&scene);
        let orphans: Vec<_> = notes.orphans().map(|a| a.id.as_str()).collect();
        assert_eq!(orphans, vec!["o5f312"]);
        let prose = project.scene(&scene).unwrap().prose();
        let no_link = notes.range("n4e877").unwrap();
        assert!(prose[no_link.start..].starts_with("Hale said"), "{no_link:?}");
        // Revision marks of two passes, one of them where text was deleted.
        let marks: Vec<_> = notes.iter().filter(|(a, _)| a.is_revision()).map(|(_, r)| r.cloned().unwrap()).collect();
        assert_eq!(marks.len(), 4);
        let empty = notes.range("v1a003").unwrap();
        assert!(empty.is_empty() && prose[empty.start..].starts_with(". She let him."), "{empty:?}");
        assert_eq!(project.revision_passes().len(), 2);
        // Proposals: an entity and a type, both still current.
        let (proposals, problems) = project.proposals();
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(proposals.len(), 2);
        for proposal in &proposals {
            assert_eq!(project.proposal_state(proposal), longhand_core::proposal::ProposalState::Current, "{}", proposal.id);
        }
        // Findings: every passage has its place, and one changed since.
        let findings = project.findings();
        assert_eq!((findings.len(), project.open_findings()), (4, 3));
        assert!(findings.iter().all(|f| f.passages().all(|(_, range)| range.is_some())), "{findings:?}");
        let changed: Vec<_> = findings.iter().filter(|f| f.changed()).map(|f| f.finding().id.as_str()).collect();
        assert_eq!(changed, ["the-red-ink"]);
        // Story records: all loaded, in the sample's calendar, and only the
        // two whose hashes are deliberately wrong are stale.
        use longhand_core::story::{Event, Fact, RecordRef, Thread};
        assert_eq!(project.records::<Event>().len(), 8);
        assert_eq!(project.records::<Fact>().len(), 2);
        assert_eq!(project.records::<Thread>().len(), 2);
        assert_eq!(project.calendars().default_id().as_str(), "calder");
        let timeline = project.timeline();
        assert!(timeline.unresolved.is_empty(), "{:?}", timeline.unresolved);
        let stale: Vec<RecordRef> = project.stale_records().into_iter().map(|s| s.record).collect();
        let slug = |s: &str| longhand_core::Slug::new(s).unwrap();
        assert_eq!(stale, [RecordRef::Event(slug("mara-arrives")), RecordRef::Fact(slug("tobin-owes-the-guild"))]);
        // Goals, and sessions up to today.
        assert_eq!(project.manifest.goals.words, Some(60_000));
        assert!(project.manifest.goals.deadline.is_some());
        let (sessions, problems) = longhand_core::stats::read(&root).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        let tz = jiff::tz::TimeZone::system();
        let today = jiff::Timestamp::now().to_zoned_datetime(tz.clone()).date();
        let last = sessions.iter().map(|s| longhand_core::stats::local_date(s.start, &tz)).max();
        assert_eq!(last, Some(today));
    }
}
