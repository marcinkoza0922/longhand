//! Replacing text in a document that isn't open in the app
//! (`docs/design/editor/find-replace.md#replace`): a scene's prose, with
//! its annotations and findings' passages moved exactly as the edits move
//! them (and the edits marked in an active revision pass); an entity sheet's fields and prose;
//! a story record's text; a note.

use super::{no_entity, no_scene};
use crate::entity::EntityMeta;
use crate::note::NotePath;
use crate::search::{self, DocRef, Field, Replacement};
use crate::story::{Event, Fact, Thread};
use crate::{Error, Project, Result, Slug};

impl Project {
    /// Make replacements planned by [`search::plan_doc`] in one document,
    /// and save it. `pass` is the active revision pass, if any: a scene's
    /// replacements are marked like any edit then. Every replacement's
    /// `found` must still be where it was, or nothing is changed. Returns
    /// how many were made.
    ///
    /// A scene's annotations move with each edit (as
    /// [`crate::annotation::SceneAnnotations::apply_edit`] moves them for an
    /// edit in the app), not by re-attaching them to the new prose.
    pub fn replace_text(&mut self, doc: &DocRef, edits: &[Replacement], pass: Option<&str>) -> Result<usize> {
        if edits.is_empty() {
            return Ok(0);
        }
        match doc {
            DocRef::Scene(id) => self.replace_in_scene(id, edits, pass)?,
            DocRef::Section(id) => self.replace_in_section(id, edits)?,
            DocRef::Entity(id) => self.replace_in_entity(id, edits)?,
            DocRef::Event(id) => {
                let mut event = self.record::<Event>(id).cloned().ok_or_else(|| no_record("event", id))?;
                replace_fields(&mut event, edits, |e, field| match field {
                    Field::Title => Some(&mut e.title),
                    Field::Summary => Some(&mut e.summary),
                    Field::Prose
                    | Field::Name
                    | Field::Alias(_)
                    | Field::Value(_)
                    | Field::Item(..)
                    | Field::Statement
                    | Field::Belief(..)
                    | Field::ChangeNote(..) => None,
                })?;
                self.save_record(event)?;
            }
            DocRef::Fact(id) => {
                let mut fact = self.record::<Fact>(id).cloned().ok_or_else(|| no_record("fact", id))?;
                replace_fields(&mut fact, edits, |f, field| match field {
                    Field::Statement => Some(&mut f.statement),
                    Field::Belief(s, c) => change(f, *s, *c)?.belief.as_mut(),
                    Field::ChangeNote(s, c) => change(f, *s, *c)?.note.as_mut(),
                    Field::Prose
                    | Field::Name
                    | Field::Alias(_)
                    | Field::Value(_)
                    | Field::Item(..)
                    | Field::Title
                    | Field::Summary => None,
                })?;
                self.save_record(fact)?;
            }
            DocRef::Thread(id) => {
                let mut thread = self.record::<Thread>(id).cloned().ok_or_else(|| no_record("thread", id))?;
                replace_fields(&mut thread, edits, |t, field| match field {
                    Field::Title => Some(&mut t.title),
                    Field::Summary => Some(&mut t.summary),
                    Field::Prose
                    | Field::Name
                    | Field::Alias(_)
                    | Field::Value(_)
                    | Field::Item(..)
                    | Field::Statement
                    | Field::Belief(..)
                    | Field::ChangeNote(..) => None,
                })?;
                self.save_record(thread)?;
            }
            DocRef::Note(path) => self.replace_in_note(path, edits)?,
            DocRef::NoteFolder(path) => self.replace_in_note_folder(path, edits)?,
            DocRef::Guide(_) => return Err(Error::Invalid("Open the editorial document to edit it.".into())),
        }
        Ok(edits.len())
    }

    fn replace_in_scene(&mut self, id: &Slug, edits: &[Replacement], pass: Option<&str>) -> Result<()> {
        let (title_edits, prose_edits): (Vec<&Replacement>, Vec<&Replacement>) =
            edits.iter().partition(|e| e.field == Field::Title);
        if let Some(other) = prose_edits.iter().find(|e| e.field != Field::Prose) {
            return Err(Error::Invalid(format!("a scene has no field {:?}", other.field)));
        }
        if !prose_edits.is_empty() {
            let mut text = self.scene(id).ok_or_else(|| no_scene(id))?.prose().to_owned();
            let before = text.clone();
            let done = search::apply(&mut text, &prose_edits).map_err(Error::Invalid)?;
            // Replay the edits (last first) on the annotations, as the editor
            // follows edits.
            let mut annotations = self.annotations(id);
            let mut passages = self.scene_passages(id);
            let mut current = before;
            for (range, with) in done {
                for passage in &mut passages {
                    passage.apply_edit(&range, with.len());
                }
                match pass {
                    Some(pass) => {
                        annotations.mark_edit(&current, range.clone(), &with, pass);
                    }
                    None => {
                        annotations.apply_edit(range.clone(), with.len());
                    }
                }
                current.replace_range(range, &with);
            }
            self.save_scene_prose(id, &text)?;
            if !annotations.is_empty() || !self.annotations(id).is_empty() {
                self.set_annotations(id, annotations)?;
            }
            self.save_passages(id, &passages)?;
        }
        if !title_edits.is_empty() {
            let mut title = self.scene(id).ok_or_else(|| no_scene(id))?.meta().title.clone();
            search::apply(&mut title, &title_edits).map_err(Error::Invalid)?;
            self.rename_scene(id, &title)?;
        }
        Ok(())
    }

    fn replace_in_section(&mut self, id: &Slug, edits: &[Replacement]) -> Result<()> {
        if let Some(other) = edits.iter().find(|e| e.field != Field::Title) {
            return Err(Error::Invalid(format!("a section cannot replace field {:?}", other.field)));
        }
        let mut title = self.structure.section(id).ok_or_else(|| Error::Invalid(format!("no section {id}")))?.title.clone();
        let refs: Vec<&Replacement> = edits.iter().collect();
        search::apply(&mut title, &refs).map_err(Error::Invalid)?;
        self.rename_section(id, &title)
    }

    fn replace_in_entity(&mut self, id: &Slug, edits: &[Replacement]) -> Result<()> {
        let entity = self.entity(id).ok_or_else(|| no_entity(id))?;
        let mut sheet = (entity.meta().clone(), entity.prose().to_owned());
        replace_fields(&mut sheet, edits, sheet_text)?;
        let (meta, prose) = sheet;
        self.save_entity(meta, &prose)
    }

    fn replace_in_note(&mut self, path: &str, edits: &[Replacement]) -> Result<()> {
        let found = NotePath::from_project(path).and_then(|path| Some((self.note(&path)?.clone(), path)));
        let (note, path) = found.ok_or_else(|| Error::Invalid(format!("{path} isn't a note")))?;
        let (name_edits, content_edits): (Vec<Replacement>, Vec<Replacement>) =
            edits.iter().cloned().partition(|e| e.field == Field::Name);
        if !content_edits.is_empty() {
            let mut prose = note.prose().to_owned();
            match note.meta() {
                None => {
                    replace_fields(&mut prose, &content_edits, |text, field| (*field == Field::Prose).then_some(text))?;
                    self.save_note(&path, None, &prose)?;
                }
                Some(meta) => {
                    let mut sheet = (meta.as_entity(path.name()), prose);
                    replace_fields(&mut sheet, &content_edits, sheet_text)?;
                    let (fields, prose) = sheet;
                    self.save_note(&path, Some(&meta.with_fields(&fields)), &prose)?;
                }
            }
        }
        if !name_edits.is_empty() {
            let mut name = path.name().to_owned();
            let refs: Vec<&Replacement> = name_edits.iter().collect();
            search::apply(&mut name, &refs).map_err(Error::Invalid)?;
            self.rename_note(&path, &name)?;
        }
        Ok(())
    }

    fn replace_in_note_folder(&mut self, path: &str, edits: &[Replacement]) -> Result<()> {
        let folder = NotePath::from_project(path).ok_or_else(|| Error::Invalid(format!("{path} isn't a folder")))?;
        if !self.has_note_folder(&folder) {
            return Err(Error::Invalid(format!("{path} isn't a note folder")));
        }
        if let Some(other) = edits.iter().find(|e| e.field != Field::Name) {
            return Err(Error::Invalid(format!("a note folder has no field {:?}", other.field)));
        }
        let mut name = folder.file_name().to_owned();
        let refs: Vec<&Replacement> = edits.iter().collect();
        search::apply(&mut name, &refs).map_err(Error::Invalid)?;
        self.rename_note(&folder, &name)?;
        Ok(())
    }
}

/// Apply each field's replacements to the text `slot` finds for it in
/// `target`; a field it has no text for is an error.
fn replace_fields<T>(
    target: &mut T,
    edits: &[Replacement],
    slot: impl for<'t> Fn(&'t mut T, &Field) -> Option<&'t mut String>,
) -> Result<()> {
    let mut fields: Vec<&Field> = edits.iter().map(|e| &e.field).collect();
    fields.sort();
    fields.dedup();
    for field in fields {
        let text = slot(target, field).ok_or_else(|| Error::Invalid(format!("no text at {field:?} to replace in")))?;
        let refs: Vec<&Replacement> = edits.iter().filter(|e| &e.field == field).collect();
        search::apply(text, &refs).map_err(Error::Invalid)?;
    }
    Ok(())
}

/// The text of a sheet's field: an entity's, or a note's that has fields.
fn sheet_text<'t>((meta, prose): &'t mut (EntityMeta, String), field: &Field) -> Option<&'t mut String> {
    match field {
        Field::Prose => Some(prose),
        Field::Name => Some(&mut meta.name),
        Field::Alias(i) => meta.aliases.get_mut(*i),
        Field::Value(key) => meta.extra.get_mut(key).and_then(as_string),
        Field::Item(key, i) => {
            meta.extra.get_mut(key).and_then(|v| v.as_array_mut()).and_then(|a| a.get_mut(*i)).and_then(as_string)
        }
        Field::Title | Field::Summary | Field::Statement | Field::Belief(..) | Field::ChangeNote(..) => None,
    }
}

fn as_string(value: &mut serde_json::Value) -> Option<&mut String> {
    if let serde_json::Value::String(text) = value { Some(text) } else { None }
}

fn change(fact: &mut Fact, state: usize, change: usize) -> Option<&mut crate::story::records::Change> {
    fact.states.get_mut(state)?.changes.get_mut(change)
}

fn no_record(kind: &str, id: &Slug) -> Error {
    Error::Invalid(format!("no {kind} {id}"))
}
