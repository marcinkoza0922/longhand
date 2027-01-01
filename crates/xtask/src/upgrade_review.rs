//! One-time conversion of a closed development project, staged beside its destination.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use longhand_core::annotation::{Kind, DocumentAnnotations};
use longhand_core::export::archive::{self, ArchiveOptions};
use longhand_core::issue::Issue;
use longhand_core::manifest::{self, MANIFEST_FILE, Manifest};
use longhand_core::record_suggestion::RecordSuggestion;
use longhand_core::{Project, Slug};
use toml_edit::{DocumentMut, Item, value};

use crate::Result;

pub fn run(args: &[String]) -> Result<()> {
    run_with(args, convert)
}

pub(crate) fn run_with(args: &[String], convert_copy: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let [source, dest] = args else {
        return Err("Usage: cargo xtask upgrade-review <source.longhand> <new.longhand>".into());
    };
    let source = fs::canonicalize(source)?;
    let dest = Path::new(dest);
    let parent = dest.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let parent = fs::canonicalize(parent)?;
    let dest = parent.join(dest.file_name().ok_or("Expected a destination folder")?);
    if parent.starts_with(&source) || source.starts_with(&dest) {
        return Err("Source and destination must be separate folders".into());
    }
    check_destination(&dest)?;
    let temp = tempfile::tempdir_in(parent)?;
    let zip = temp.path().join("project.longhand.zip");
    let summary = archive::write(&source, &zip, ArchiveOptions { include_history: true, include_linked: false })?;
    if !summary.skipped.is_empty() {
        return Err(format!("Archive skipped project data: {}", summary.skipped.join(", ")).into());
    }
    println!("The copy excludes exports/, generated folder icons and local Git configuration, including remotes.");
    let copy = archive::unpack(&zip, &temp.path().join("copy"))?;
    if content(&source)? != content(&copy)? {
        return Err("Archive changed or omitted project data".into());
    }
    convert_copy(&copy)?;
    check_destination(&dest)?;
    fs::rename(&copy, &dest)?;
    println!("Converted project at {}", dest.display());
    Ok(())
}

fn check_destination(dest: &Path) -> Result<()> {
    match fs::symlink_metadata(dest) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
        Ok(meta) if meta.is_dir() && fs::read_dir(dest)?.next().is_none() => Ok(()),
        Ok(_) => Err(format!("Expected an empty destination at {}", dest.display()).into()),
    }
}

fn files(dir: &Path, ext: &str) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    if dir.try_exists()? {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if !path.is_file() || path.extension().is_none_or(|e| e != ext) {
                return Err(format!("Unknown review file {}", path.display()).into());
            }
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn stem(path: &Path) -> Result<Slug> {
    let name = path.file_stem().and_then(|s| s.to_str()).ok_or("Expected a record id")?;
    Slug::new(name).map_err(|e| format!("{}: {e}", path.display()).into())
}

fn move_folder(root: &Path, old: &str, new: &str) -> Result<()> {
    let from = root.join(old);
    let to = root.join(new);
    if from.try_exists()? {
        if to.try_exists()? {
            fs::remove_dir(&to)?;
        }
        fs::rename(from, to)?;
    }
    Ok(())
}

pub(crate) fn convert(root: &Path) -> Result<()> {
    let path = root.join(MANIFEST_FILE);
    let text = fs::read_to_string(&path)?;
    let manifest: Manifest = toml::from_str(&text)?;
    manifest.check_format()?;
    if manifest.format > manifest::IMAGE_FORMAT {
        return Err("Expected a development project in format 4 through 12".into());
    }
    for name in ["issues", "suggestions", "entry-annotations"] {
        let dir = root.join(name);
        if dir.try_exists()? && fs::read_dir(&dir)?.next().is_some() {
            return Err(format!("Mixed or already converted review data in {}", dir.display()).into());
        }
    }
    let mut doc: DocumentMut = text.parse()?;
    if let Some(revision) = doc.get_mut("revision").and_then(Item::as_table_like_mut) {
        revision.remove("passes");
        revision.remove("retired_ids");
    }
    let edited = manifest::set_key(&doc.to_string(), "format", Some(&i64::from(manifest::REVIEW_FORMAT).into()))?;
    fs::write(&path, edited)?;
    move_folder(root, "findings", "issues")?;
    move_folder(root, "proposals", "suggestions")?;
    let mut issues = BTreeMap::new();
    for path in files(&root.join("issues"), "toml")? {
        let issue = convert_issue(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        issues.insert(issue.id.clone(), issue);
    }
    let mut suggestions = BTreeMap::new();
    for path in files(&root.join("suggestions"), "toml")? {
        let suggestion = read_suggestion(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        suggestions.insert(suggestion.id.clone(), suggestion);
    }
    let annotations = check_annotations(root)?;
    let before = content(root)?;
    for attempt in 0..2 {
        let project = Project::open(root)?;
        validate(&project, &issues, &suggestions, &annotations)?;
        if content(root)? != before {
            return Err("Opening the copy changed saved project data".into());
        }
        if attempt == 0 {
            report_views(&project)?;
        }
    }
    Ok(())
}

fn convert_issue(path: &Path) -> Result<Issue> {
    let text = fs::read_to_string(path)?;
    let mut doc: DocumentMut = text.parse()?;
    let passages = doc.get_mut("passages").and_then(Item::as_array_of_tables_mut).ok_or("Missing passages")?;
    for (index, passage) in passages.iter_mut().enumerate() {
        if passage.contains_key("id") {
            return Err("Unexpected passage id in an old record".into());
        }
        passage.insert("id", value(format!("loc-{}", index + 1)));
    }
    let updated = doc.to_string();
    let issue = Issue::parse(&updated, &stem(path)?)?;
    let original: toml::Table = text.parse()?;
    let mut converted: toml::Table = updated.parse()?;
    let passages = converted.get_mut("passages").and_then(toml::Value::as_array_mut).ok_or("Missing passages")?;
    for passage in passages {
        passage.as_table_mut().ok_or("Invalid passage")?.remove("id");
    }
    if original != converted {
        return Err("Issue content changed during conversion".into());
    }
    fs::write(path, updated)?;
    Ok(issue)
}

fn read_suggestion(path: &Path) -> Result<RecordSuggestion> {
    let suggestion: RecordSuggestion = toml::from_str(&fs::read_to_string(path)?)?;
    if suggestion.id != stem(path)?.as_str() {
        return Err("Suggestion id differs from its file name".into());
    }
    if suggestion.path.is_empty() || suggestion.path.contains('\\')
        || Path::new(&suggestion.path).components().any(|c| !matches!(c, Component::Normal(_)))
        || suggestion.path.split('/').any(|part| part.eq_ignore_ascii_case(".git"))
    {
        return Err(format!("Unsafe target {}", suggestion.path).into());
    }
    Ok(suggestion)
}

fn check_annotations(root: &Path) -> Result<BTreeMap<Slug, DocumentAnnotations>> {
    let mut all = BTreeMap::new();
    for path in files(&root.join("annotations"), "jsonl")? {
        let (notes, bad) = DocumentAnnotations::parse(&fs::read_to_string(&path)?);
        if let Some(line) = bad.first() {
            return Err(format!("{}:{}: {}", path.display(), line.line, line.message).into());
        }
        let mut ids = std::collections::HashSet::new();
        for (note, _) in notes.iter() {
            if note.id.is_empty() || !ids.insert(&note.id) || matches!(note.kind, Kind::Other(_))
                || (note.kind == Kind::Suggestion && (note.expected.is_none() || note.replacement.is_none()))
            {
                return Err(format!("{}: unknown, incomplete or duplicate annotation {}", path.display(), note.id).into());
            }
        }
        all.insert(stem(&path)?, notes);
    }
    Ok(all)
}

fn validate(
    project: &Project,
    issues: &BTreeMap<Slug, Issue>,
    suggestions: &BTreeMap<String, RecordSuggestion>,
    annotations: &BTreeMap<Slug, DocumentAnnotations>,
) -> Result<()> {
    let (pending, problems) = project.open_record_suggestions();
    if let Some(problem) = project.problems.first().or_else(|| problems.first()) {
        return Err(format!("{}: {}", problem.path.display(), problem.message).into());
    }
    if project.manifest.format != manifest::REVIEW_FORMAT || project.issues().len() != issues.len()
        || pending.len() != suggestions.len()
    {
        return Err("Review record counts changed".into());
    }
    for (id, issue) in issues {
        if !project.is_issue_as_filed(issue) {
            return Err(format!("Issue {id} changed").into());
        }
    }
    for suggestion in pending {
        if suggestions.get(&suggestion.id) != Some(&suggestion) {
            return Err(format!("Suggestion {} changed", suggestion.id).into());
        }
    }
    for (scene, notes) in annotations {
        let saved = project.saved_annotations(scene);
        if !notes.iter().map(|(a, _)| a).eq(saved.iter().map(|(a, _)| a)) {
            return Err(format!("Annotations for {scene} changed").into());
        }
    }
    Ok(())
}

fn content(root: &Path) -> Result<BTreeMap<PathBuf, blake3::Hash>> {
    let mut files = BTreeMap::new();
    let mut dirs = vec![root.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            let relative = path.strip_prefix(root)?;
            if matches!(relative.to_str(), Some(".git" | "exports" | "AGENTS.md" | "CLAUDE.md" | ".mcp.json"
                | ".directory" | "desktop.ini" | ".longhand-folder.ico" | "Icon\r")) {
                continue;
            }
            if path.is_dir() {
                dirs.push(path);
            } else {
                let mut digest = blake3::Hasher::new();
                digest.update_reader(fs::File::open(&path)?)?;
                files.insert(relative.to_owned(), digest.finalize());
            }
        }
    }
    Ok(files)
}

fn report_views(project: &Project) -> Result<()> {
    for saved in project.views()? {
        if let Err(message) = saved.definition {
            println!("Check views/{}.toml in Custom Views. {message}", saved.id);
        }
    }
    Ok(())
}
