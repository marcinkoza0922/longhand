//! Validate the combined project, including links across documents that
//! were individually valid on their respective computers.

use std::collections::BTreeSet;
use std::fs;

use super::{Error, Files, Repository, Result, Uuid, vcs};
use crate::manifest::{DRAFT_FORMAT, TEMPLATE_FORMAT};
use crate::story::TimeSpec;
use crate::story::records::{Event, Fact, READER, RecordRef, Thread};
use crate::structure::STRUCTURE_FILE;
use crate::vcs::snapshot;
use crate::{Project, Slug, draft};

pub(super) fn project(repo: &Repository, files: &Files, id: Uuid) -> Result<()> {
    if !files.contains_key(STRUCTURE_FILE) {
        return Err(vcs("Missing manuscript structure"));
    }
    let dir = tempfile::tempdir().map_err(vcs)?;
    let root = dir.path();
    for (path, (_, blob)) in files {
        if !path.split('/').all(crate::fsutil::ordinary_name) || path.contains('\\') {
            return Err(vcs(format!("Unsafe file name {path:?}")));
        }
        let target = root.join(path);
        let parent = target.parent().ok_or_else(|| vcs(path))?;
        fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        let data = repo.find_blob(*blob).map_err(vcs)?;
        fs::write(&target, &data.data).map_err(|e| Error::io(target, e))?;
    }
    let project = Project::open(root)?;
    crate::related::Relations::read(root)?;
    if project.manifest.id != id {
        return Err(vcs("The result would change the project's ID."));
    }
    if project.manifest.format >= crate::manifest::TRANSCRIPT_FORMAT {
        check_transcripts(root, files)?;
    }
    let (_, suggestion_problems) = project.open_record_suggestions();
    if let Some(problem) = project.problems.first().or_else(|| suggestion_problems.first()) {
        return Err(Error::parse(problem.path.strip_prefix(root).unwrap_or(&problem.path), &problem.message));
    }
    snapshot::list(root)?;
    project.check_book_boundaries()?;
    for book in project.manifest.manuscript.books.keys() {
        if project.manuscript(book).is_none() {
            return Err(vcs(format!("Settings refer to missing manuscript {book}")));
        }
    }
    let check = Check(&project);
    check.manuscript()?;
    check.story()
}

/// One branch may have removed the recording while the other added a
/// new edition. Those changes touch different paths and merge cleanly in Git.
fn check_transcripts(root: &std::path::Path, files: &Files) -> Result<()> {
    use crate::items::records::Index;
    use crate::research::media::transcript;
    let index = Index::read(root)?;
    for path in files.keys() {
        let Some(name) = path.strip_prefix("transcripts/") else { continue };
        let Some((owner, hash)) = name.strip_suffix(".json").and_then(|s| s.split_once('/')) else {
            return Err(vcs(format!("Invalid transcript path {path}")));
        };
        let id = Uuid::parse_str(owner).map_err(vcs)?;
        if id.to_string() != owner || index.record(id).is_none_or(|r| r.storage.is_none()) {
            return Err(vcs(format!("The transcript in {path} has no recording record.")));
        }
        if transcript::read(root, id, hash)?.is_none() {
            return Err(vcs(format!("Missing transcript {path}")));
        }
    }
    Ok(())
}

/// An incoming migration can remove a tracked blob while keeping its file
/// record. Never interpret that as permission to delete the working copy.
pub(super) fn protect_references(root: &std::path::Path, repo: &Repository, before: &Files, after: &Files) -> Result<()> {
    use crate::items::records::{Index, Storage};
    let current = Index::read(root)?;
    current.check()?;
    let dir = tempfile::tempdir().map_err(vcs)?;
    let records = dir.path().join("item-links");
    fs::create_dir(&records).map_err(|e| Error::io(&records,e))?;
    for (path, (_, blob)) in after {
        let Some(name) = path.strip_prefix("item-links/") else { continue };
        if !crate::fsutil::ordinary_name(name) {
            return Err(vcs(format!("Invalid item record {path}")));
        }
        let file = records.join(name);
        let data = repo.find_blob(*blob).map_err(vcs)?;
        fs::write(&file, &data.data).map_err(|e| Error::io(file,e))?;
    }
    let incoming = Index::read(dir.path())?;
    incoming.check()?;
    for (id, record) in incoming.iter() {
        if record.storage.is_none() || record.missing { continue; }
        let path = record.path.project_path();
        let old = current.record(id);
        if before.contains_key(&path) && !after.contains_key(&path) {
            return Err(vcs(format!("The update would remove {path} from history. Back up the file and enable reference tracking first.")));
        }
        if let Some(old) = old && old.path != record.path && old.storage == Some(Storage::Local)
            && root.join(old.path.project_path()).exists() {
            return Err(vcs(format!("Move {} to {path} in the binder before updating.", old.path.project_path())));
        }
        if root.join(&path).exists() && old.is_none_or(|old| old.path != record.path || old.storage != record.storage) {
            return Err(vcs(format!("A local file occupies {path}. Move it before updating.")));
        }
    }
    Ok(())
}

struct Check<'a>(&'a Project);

impl Check<'_> {
    fn reference(&self, owner: &Slug, target: RecordRef) -> Result<()> {
        let found = match &target {
            RecordRef::Entity(id) => self.0.entity(id).is_some(),
            RecordRef::Event(id) => self.0.record::<Event>(id).is_some(),
            RecordRef::Fact(id) => self.0.record::<Fact>(id).is_some(),
            RecordRef::Thread(id) => self.0.record::<Thread>(id).is_some(),
        };
        if !found {
            return Err(vcs(format!("{owner} refers to missing {}", target.key())));
        }
        Ok(())
    }

    fn document(&self, owner: &Slug, id: &Slug) -> Result<()> {
        if self.0.document(id).is_none() {
            return Err(vcs(format!("{owner} refers to missing scene {id}")));
        }
        Ok(())
    }

    fn time(&self, owner: &Slug, time: &TimeSpec) -> Result<()> {
        if let Some(id) = &time.calendar
            && self.0.calendars().get(id).is_none()
        {
            return Err(vcs(format!("{owner} refers to missing calendar {id}")));
        }
        for relative in time.after.iter().chain(&time.before) {
            if let Some(scene) = &relative.scene {
                self.document(owner, scene)?;
            }
            if let Some(event) = &relative.event {
                self.reference(owner, RecordRef::Event(event.clone()))?;
            }
        }
        Ok(())
    }

    fn style(&self, owner: &Slug, id: &str, paragraph: bool) -> Result<()> {
        let styles = draft::effective_styles(&self.0.manifest.styles);
        if styles.get(id).is_none_or(|s| s.paragraph != paragraph) {
            return Err(vcs(format!("Missing or incompatible style {id} in {owner}")));
        }
        Ok(())
    }

    fn manuscript(&self) -> Result<()> {
        let p = self.0;
        let styles = draft::effective_styles(&p.manifest.styles);
        let templates = &p.manifest.templates;
        for t in templates.chapters.iter().chain(&templates.scenes) {
            // Headings can use either kind of style.
            if let Some(id) = &t.style
                && !styles.contains_key(id)
            {
                return Err(vcs(format!("Missing heading style {id} in {}", t.name)));
            }
            if let Some(id) = &t.pov
                && id.as_str() != crate::scene::NARRATOR_ID
            {
                self.reference(&t.id, RecordRef::Entity(id.clone()))?;
            }
        }
        for (id, document) in p.documents() {
            let meta = document.meta();
            if let Some(pov) = &meta.pov
                && pov.as_str() != crate::scene::NARRATOR_ID
            {
                self.reference(id, RecordRef::Entity(pov.clone()))?;
            }
            if let Some(time) = &meta.time {
                self.time(id, time)?;
            }
            for thread in &meta.threads {
                self.reference(id, RecordRef::Thread(thread.clone()))?;
            }
            if meta.template.is_some() && p.manifest.format < TEMPLATE_FORMAT {
                return Err(vcs(format!("Scene template in {id} needs format 7")));
            }
            for span in draft::spans(document.prose()) {
                if p.manifest.format < DRAFT_FORMAT {
                    return Err(vcs(format!("Formatting in {id} needs format 6")));
                }
                if let Some(style) = span.props.get("style") {
                    self.style(id, style, span.paragraph)?;
                }
            }
            let notes = p.annotations(id);
            let mut seen = BTreeSet::new();
            for (note, _) in notes.iter() {
                if note.id.is_empty() || !seen.insert(&note.id) {
                    return Err(vcs(format!("Missing or duplicate annotation ID in {id}")));
                }
                if let Some(parent) = &note.reply_to
                    && notes.get(parent).is_none()
                {
                    return Err(vcs(format!("Missing comment {parent} in {id}")));
                }
                if let Some(target) = &note.target {
                    self.reference(id, RecordRef::Entity(target.clone()))?;
                }
            }
        }
        Ok(())
    }

    fn story(&self) -> Result<()> {
        let p = self.0;
        for (id, ty) in p.entity_types() {
            p.validate_entity_type(id, ty)?;
        }
        for (id, entry) in p.entities() {
            let meta = entry.meta();
            let ty = p.entity_type(&meta.kind).ok_or_else(|| vcs(format!("Missing type {}", meta.kind)))?;
            for (_, target) in meta.refs(ty) {
                self.reference(id, RecordRef::Entity(target))?;
            }
        }
        for (id, event) in p.records::<Event>() {
            if let Some(time) = &event.time {
                self.time(id, time)?;
            }
            for person in event.participants.iter().chain(&event.location) {
                self.reference(id, RecordRef::Entity(person.clone()))?;
            }
            for thread in &event.threads {
                self.reference(id, RecordRef::Thread(thread.clone()))?;
            }
            for scene in &event.depicted_in {
                self.document(id, scene)?;
            }
            for event in &event.leads_to {
                self.reference(id, RecordRef::Event(event.clone()))?;
            }
        }
        for (id, thread) in p.records::<Thread>() {
            for event in &thread.events {
                self.reference(id, RecordRef::Event(event.clone()))?;
            }
        }
        for (id, fact) in p.records::<Fact>() {
            for state in &fact.states {
                if state.who != READER {
                    self.reference(id, RecordRef::Entity(Slug::new(&state.who)?))?;
                }
                for change in &state.changes {
                    if change.anchor().is_none() {
                        return Err(vcs(format!("Missing or ambiguous time in {id}")));
                    }
                    if let Some(scene) = &change.at_scene {
                        self.document(id, scene)?;
                    }
                    if let Some(event) = &change.at_event {
                        self.reference(id, RecordRef::Event(event.clone()))?;
                    }
                }
            }
        }
        for placed in p.issues() {
            let issue = placed.issue();
            for passage in &issue.passages {
                self.document(&issue.id, &passage.scene)?;
            }
            for record in issue.record_refs() {
                self.reference(&issue.id, record)?;
            }
        }
        Ok(())
    }
}
