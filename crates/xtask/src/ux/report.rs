//! Independent observations, project file changes and per-task checks.
//! A tester saying "done" alone never passes a check.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::goals::{ARRIVAL, Check, Edit};
use super::{Result, Run};

type Files = BTreeMap<String, String>;

fn collect(root: &Path, folder: &Path, files: &mut Files) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if entry.file_name() != ".git" {
                collect(root, &path, files)?;
            }
        } else if kind.is_file() {
            let key = path.strip_prefix(root)?.to_string_lossy().into_owned();
            files.insert(key, blake3::hash(&fs::read(path)?).to_hex().to_string());
        }
    }
    Ok(())
}

fn snapshot(dir: &Path) -> Result<Files> {
    let mut files = Files::new();
    for name in ["book", "home/Documents", "data/longhand", "config/longhand"] {
        let folder = dir.join(name);
        if folder.try_exists()? {
            collect(dir, &folder, &mut files)?;
        }
    }
    Ok(files)
}

pub(super) fn baseline(dir: &Path) -> Result<()> {
    fs::write(dir.join("before.json"), serde_json::to_vec_pretty(&snapshot(dir)?)?)?;
    Ok(())
}

pub(super) fn finish(dir: &Path) -> Result<()> {
    let before: Files = serde_json::from_slice(&fs::read(dir.join("before.json"))?)?;
    let after = snapshot(dir)?;
    let keys: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    let changes: Vec<_> = keys.into_iter().filter(|k| before.get(*k) != after.get(*k)).collect();
    fs::write(dir.join("changes.json"), serde_json::to_vec_pretty(&changes)?)?;
    Ok(())
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct State {
    pub active: Option<String>,
    pub other: Option<String>,
    pub project: Option<String>,
    pub both: bool,
    pub scene_table: Option<bool>,
    pub project_issues: Option<bool>,
    pub covered: bool,
    pub writing: bool,
    pub cursor: Option<usize>,
    pub focus_mode: bool,
    pub manual: bool,
    pub saved: bool,
}

#[derive(Deserialize)]
pub(super) struct Record {
    pub line: String,
    pub frame: Option<String>,
    pub inputs: usize,
    pub state: State,
    pub preset: String,
}

impl Record {
    fn verb(&self) -> &str {
        self.line.split_whitespace().next().unwrap_or("")
    }
}

fn records(dir: &Path) -> Result<Vec<Record>> {
    let mut records = Vec::new();
    for line in fs::read_to_string(dir.join("trace.jsonl"))?.lines() {
        records.push(serde_json::from_str(line)?);
    }
    Ok(records)
}

pub(super) fn script(dir: &Path) -> Result<String> {
    Ok(records(dir)?
        .into_iter()
        .filter(|r| r.verb() != "incomplete")
        .map(|r| r.line)
        .collect::<Vec<_>>()
        .join("\n"))
}

const OPENING: &str = "book/manuscript/scenes/untitled-scene.html";

/// Read the actual HTML without opening a writable project during reporting.
fn saved_edit(dir: &Path, edit: Edit) -> Result<bool> {
    use longhand_core::scene::{DocumentFile, DocumentMeta, UNTITLED};
    let path = dir.join(OPENING);
    if !path.try_exists()? {
        return Ok(false);
    }
    let original = DocumentMeta::new(longhand_core::Slug::new("untitled-scene")?, UNTITLED);
    let document = DocumentFile::parse(&path, &fs::read_to_string(&path)?, || original.clone())?;
    let mut expected = original;
    let prose = match edit {
        Edit::FirstLine => "It was raining.",
        Edit::Title => {
            expected.title = "Rain".into();
            ""
        }
        Edit::Synopsis => {
            if document.meta().synopsis.trim().is_empty() {
                return Ok(false);
            }
            expected.synopsis.clone_from(&document.meta().synopsis);
            ""
        }
    };
    Ok(document.meta() == &expected && document.prose().trim_end_matches('\n') == prose)
}

pub(super) fn evaluate(
    dir: &Path,
    run: &Run,
    records: &[Record],
    changed: &[String],
) -> Result<(&'static str, String)> {
    let goal = run.validate()?;
    let start = &records.first().ok_or("missing initial frame")?.state;
    let last = records.last().ok_or("missing final frame")?;
    let end = &last.state;
    if last.verb() != "done" {
        return Ok(("INCOMPLETE", last.line.clone()));
    }
    if records.iter().any(|r| r.state.manual || r.preset != run.preset()) {
        return Ok((
            "REVIEW",
            "Manual opened or preset changed. Check the input rules.".into(),
        ));
    }
    let mut problems = Vec::new();
    if let Check::Review(rubric) = goal.check {
        return Ok(("REVIEW", rubric.into()));
    }
    if start.project.is_none()
        || start.active.as_deref() != Some(ARRIVAL)
        || records.iter().any(|r| r.state.project != start.project)
    {
        problems.push("wrong starting scene or left the project");
    }
    // Longhand's initial checkpoint registers sample research in .gitignore.
    // Keep these paths in the report, even when they don't fail a navigation task.
    if !end.saved
        || changed.iter().any(|p| {
            let expected = match goal.check {
                Check::Write(Edit::Title) => p == OPENING || p == "book/manuscript/structure.toml",
                Check::Write(Edit::FirstLine | Edit::Synopsis) => p == OPENING,
                Check::Open(_) | Check::Return(_) | Check::Compare(_) | Check::Focus | Check::Review(_) => false,
            };
            !expected && p != "book/.gitignore" && !p.starts_with("book/stats/")
        })
    {
        problems.push("unsaved edits or unexpected file changes");
    }
    if end.covered {
        problems.push("another view or dialog still covers the destination");
    }
    let visited = |target| {
        records
            .iter()
            .any(|r| !r.state.covered && r.state.active.as_deref() == Some(target))
    };
    match goal.check {
        Check::Write(edit) => {
            if !saved_edit(dir, edit)? {
                problems.push("the opening scene on disk does not contain the expected edit");
            }
        }
        Check::Open(target) => {
            if end.active.as_deref() != Some(target) {
                problems.push("wrong final document");
            } else if problems.is_empty() {
                // Older traces recorded only the document, so check their screenshots.
                let detail = match target {
                    "manuscript:outline" => Some((end.scene_table, "expected Table with a row for every scene")),
                    "view:issues" => Some((end.project_issues, "expected all open issues across the project")),
                    _ => None,
                };
                match detail {
                    Some((Some(false), reason)) => problems.push(reason),
                    Some((None, reason)) => return Ok(("REVIEW", format!("Check the final frame, {reason}."))),
                    Some((Some(true), _)) | None => {}
                }
            }
        }
        Check::Return(target) => {
            if !visited(target) {
                problems.push("destination never observed");
            }
        }
        Check::Compare(target) => {
            if !records.iter().any(|r| {
                let s = &r.state;
                let pair = (s.active.as_deref(), s.other.as_deref());
                s.both && !s.covered && (pair == (Some(ARRIVAL), Some(target)) || pair == (Some(target), Some(ARRIVAL)))
            }) {
                problems.push("required documents never visible together");
            }
        }
        Check::Focus => {
            if !records.iter().any(|r| r.state.focus_mode) || end.focus_mode {
                problems.push("focus mode was not entered and left");
            }
        }
        Check::Review(_) => unreachable!("review goals returned above"),
    }
    if matches!(goal.check, Check::Compare(_) | Check::Return(_) | Check::Focus) {
        if end.active != start.active || end.other.is_some() {
            problems.push("did not restore the original document alone");
        }
        if !end.writing || end.cursor.is_none() || end.cursor != start.cursor {
            problems.push("writing focus or caret not restored");
        }
    }
    if problems.is_empty() {
        Ok(("PASS", "Recorded state and file checks passed.".into()))
    } else {
        Ok(("FAIL", problems.join(", ")))
    }
}

pub(super) fn show(dir: &Path, summary: bool) -> Result<bool> {
    let run = Run::load(dir)?;
    let records = records(dir)?;
    let changed: Vec<String> = serde_json::from_slice(&fs::read(dir.join("changes.json"))?)?;
    let (status, explanation) = evaluate(dir, &run, &records, &changed)?;
    let count = |verb: &str| records.iter().filter(|r| r.verb() == verb).count();
    let steps = records.iter().filter(|r| r.inputs > 0).count();
    let inputs: usize = records.iter().map(|r| r.inputs).sum();
    let (w, h) = run.size;
    let stats = format!(
        "actions {steps}, input steps {inputs}, detours {}, misses {}, recoveries {}",
        count("detour"),
        count("miss"),
        count("recover")
    );
    let label = format!("{} / {} ({w}x{h})", run.profile, run.goal);
    if summary {
        println!("{label:38} {status:10} {stats}   {}", dir.display());
        return Ok(status == "PASS");
    }
    println!("{label}   {status}   {explanation}");
    println!("  {stats}");
    println!("  {}", dir.display());
    for r in &records {
        println!("  {:10} {}", r.frame.as_deref().unwrap_or(""), r.line);
    }
    if !changed.is_empty() {
        println!("  Changed files: {}", changed.join(", "));
    }
    Ok(status == "PASS")
}
