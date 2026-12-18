//! Changing ids: every reference to a scene, entity, event, thread or
//! calendar from story records, scenes, sheets, calendars, findings and the
//! manifest
//! (`docs/design/file-formats/story-records.md`, "Ids").
//!
//! A change is planned first ([`Project::plan_retarget`]: what every
//! referring record becomes), checked against the disk, and only then
//! written, so a conflict in one file leaves all of them alone.

use std::collections::BTreeSet;

use super::{StoryReference, StoryTarget, Stored};
use crate::entity::{EntityMeta, EntityType, FieldKind};
use crate::fields::Values;
use crate::project::fields::retarget;
use crate::finding::{Finding, PlacedFinding};
use crate::manifest::{MANIFEST_FILE, TimelineSettings};
use crate::note::NotePath;
use crate::project::{no_entity, no_scene};
use crate::scene::SceneMeta;
use crate::story::records::{
    Change, CharacterStates, Event, Fact, RecordKind, RecordRef, SourceHashes, Thread,
};
use crate::story::time::TimeSpec;
use crate::fsutil::write_atomic;
use crate::{Project, Result, Slug};

/// What changing an id does to everything that refers to it.
#[derive(Debug, Default)]
pub(crate) struct Retarget {
    notes: Option<(Vec<NotePath>, FieldKind, Slug, Slug)>,
    views: Option<Result<Vec<crate::views::references::Change>>>,
    pub events: Vec<Event>,
    pub facts: Vec<Fact>,
    pub threads: Vec<Thread>,
    /// Scenes' new frontmatter.
    pub scenes: Vec<SceneMeta>,
    pub sections: Vec<(Slug, Values)>,
    /// Entities' new frontmatter.
    pub entities: Vec<EntityMeta>,
    /// Calendars' new text.
    pub calendars: Vec<(Slug, String)>,
    pub timeline: Option<TimelineSettings>,
    pub findings: Vec<PlacedFinding>,
    /// The references found, one per field of each thing.
    pub refs: BTreeSet<StoryReference>,
}

impl Retarget {
    /// The new version of the record being renamed, if it refers to
    /// itself; it's written under its new id rather than its old one.
    pub fn take_own<R: Stored>(&mut self, id: &Slug) -> Option<R> {
        fn take<T: serde::Serialize>(list: &mut Vec<T>, id: impl Fn(&T) -> &Slug, own: &Slug) -> Option<toml::Value> {
            let at = list.iter().position(|r| id(r) == own)?;
            toml::Value::try_from(list.remove(at)).ok()
        }
        let value = match R::KIND {
            RecordKind::Event => take(&mut self.events, |e| &e.id, id),
            RecordKind::Fact => take(&mut self.facts, |f| &f.id, id),
            RecordKind::Thread => take(&mut self.threads, |t| &t.id, id),
        }?;
        value.try_into().ok()
    }

    /// The new frontmatter of the scene being renamed, if it refers to
    /// itself.
    pub fn take_scene(&mut self, id: &Slug) -> Option<SceneMeta> {
        let at = self.scenes.iter().position(|m| &m.id == id)?;
        Some(self.scenes.remove(at))
    }
}

impl Project {
    /// A section has its own namespace, represented here by no story target.
    pub(in crate::project) fn sheet_links(&self, target: Option<&StoryTarget>, old: &Slug, new: &Slug) -> Retarget {
        let mut plan = Retarget::default();
        let kind = match target {
            None => Some(FieldKind::Section),
            Some(StoryTarget::Scene(_)) => Some(FieldKind::Scene),
            Some(StoryTarget::Entity(_) | StoryTarget::Calendar(_) | StoryTarget::Event(_) | StoryTarget::Fact(_) | StoryTarget::Thread(_)) => None,
        };
        if let Some(kind) = kind {
            plan.notes = Some((self.notes_naming(kind, old), kind, old.clone(), new.clone()));
        }
        for (id, entity) in &self.entities {
            let mut meta = entity.meta().clone();
            let ty = self.resolved_entity_type(&meta.kind);
            let mut fields = target.map(|t| retarget_entity(&mut meta, ty.as_ref(), t, new)).unwrap_or_default();
            for f in ty.as_ref().into_iter().flat_map(|t| &t.fields).filter(|f| Some(f.kind) == kind) {
                if let Some(value) = meta.extra.get_mut(&f.key) && crate::entity::changes::value_mentions_id(value, old) {
                    *value = crate::project::entities::retarget_value(value.take(), old, new);
                    fields.push(f.key.clone());
                }
            }
            if let Some(k) = kind {
                fields.extend(crate::entity::changes::retarget_changes(&mut meta.changes, ty.as_ref(), None, None, None, Some((k, old)), new));
            }
            if !fields.is_empty() {
                plan.refs.extend(fields.into_iter().map(|field| StoryReference::Entity { entity: id.clone(), field }));
                plan.entities.push(meta);
            }
        }
        plan
    }

    /// Work out what every story record, scene, sheet, calendar and the
    /// manifest become when `target`'s id becomes `new`.
    pub(crate) fn plan_retarget(&self, target: &StoryTarget, new: &Slug) -> Retarget {
        let mut plan = self.sheet_links(Some(target), target.id(), new);
        plan.views = Some(self.view_changes(Some(target), target.id(), new));
        for (id, event) in &self.story.events {
            let mut event = event.clone();
            let fields = retarget_event(&mut event, target, new);
            if !fields.is_empty() {
                plan.refs.extend(fields.into_iter().map(|field| StoryReference::Event { event: id.clone(), field }));
                plan.events.push(event);
            }
        }
        for (id, fact) in &self.story.facts {
            let mut fact = fact.clone();
            let fields = retarget_fact(&mut fact, target, new);
            if !fields.is_empty() {
                plan.refs.extend(fields.into_iter().map(|field| StoryReference::Fact { fact: id.clone(), field }));
                plan.facts.push(fact);
            }
        }
        for (id, thread) in &self.story.threads {
            let mut thread = thread.clone();
            let fields = retarget_thread(&mut thread, target, new);
            if !fields.is_empty() {
                plan.refs.extend(fields.into_iter().map(|field| StoryReference::Thread { thread: id.clone(), field }));
                plan.threads.push(thread);
            }
        }
        let custom = &self.manifest.manuscript.fields;
        let kind = match target {
            StoryTarget::Entity(_) => Some(FieldKind::Ref),
            StoryTarget::Scene(_) => Some(FieldKind::Scene),
            StoryTarget::Calendar(_) => Some(FieldKind::Date),
            StoryTarget::Event(_) | StoryTarget::Thread(_) | StoryTarget::Fact(_) => None,
        };
        if let Some(kind) = kind {
            for section in &self.structure.sections {
                let mut values = section.custom.clone();
                if retarget(custom, Some(&section.level), &mut values, kind, target.id(), new) {
                    plan.refs.insert(StoryReference::Section(section.id.clone()));
                    plan.sections.push((section.id.clone(), values));
                }
            }
        }
        for (id, scene) in &self.scenes {
            let mut meta = scene.meta().clone();
            let mut fields = retarget_scene(&mut meta, target, new);
            if kind.is_some_and(|k| retarget(custom, None, &mut meta.custom, k, target.id(), new)) {
                // The Codex also updates POV separately. Don't restore the old id.
                if let StoryTarget::Entity(old) = target {
                    retarget_option(&mut meta.pov, old, new);
                }
                fields.push("custom");
            }
            if !fields.is_empty() {
                plan.refs.extend(fields.into_iter().map(|field| StoryReference::Scene { scene: id.clone(), field }));
                plan.scenes.push(meta);
            }
        }
        for (id, placed) in self.placed_findings() {
            let mut placed = placed.clone();
            let mut fields = Vec::new();
            placed.edit(|finding| fields = retarget_finding(finding, target, new));
            if !fields.is_empty() {
                plan.refs.extend(fields.into_iter().map(|field| StoryReference::Finding { finding: id.clone(), field }));
                plan.findings.push(placed);
            }
        }
        if let StoryTarget::Calendar(old) = target {
            for (id, text) in &self.story.calendar_texts {
                if let Some(text) = retarget_epoch(text, old, new) {
                    plan.refs.insert(StoryReference::Calendar { calendar: id.clone(), field: "epoch" });
                    plan.calendars.push((id.clone(), text));
                }
            }
            if self.manifest.timeline.calendar.as_ref() == Some(old) {
                let mut timeline = self.manifest.timeline.clone();
                timeline.calendar = Some(new.clone());
                plan.refs.insert(StoryReference::Manifest);
                plan.timeline = Some(timeline);
            }
        }
        plan
    }

    /// Fail with [`crate::Error::ChangedOnDisk`] if any file the plan
    /// changes changed on disk since it was read.
    pub(crate) fn check_retarget(&self, plan: &Retarget) -> Result<()> {
        if let Some((notes, ..)) = &plan.notes {
            self.check_notes_on_disk(notes)?;
        }
        if let Some(Err(e)) = &plan.views { return Err(crate::Error::Invalid(e.to_string())); }
        if !plan.sections.is_empty() {
            self.check_field_structure()?;
        }
        if plan.timeline.is_some() && self.read_current_manifest()?.1.timeline.calendar != self.manifest.timeline.calendar {
            return Err(crate::Error::ChangedOnDisk(self.root.join(MANIFEST_FILE)));
        }
        for event in &plan.events {
            self.check_record_on_disk::<Event>(&event.id)?;
        }
        for fact in &plan.facts {
            self.check_record_on_disk::<Fact>(&fact.id)?;
        }
        for thread in &plan.threads {
            self.check_record_on_disk::<Thread>(&thread.id)?;
        }
        for meta in &plan.scenes {
            self.check_unchanged_on_disk(&meta.id)?;
        }
        for meta in &plan.entities {
            self.check_entity_unchanged_on_disk(&meta.id)?;
        }
        for (id, _) in &plan.calendars {
            self.check_calendar_on_disk(id)?;
        }
        for placed in &plan.findings {
            self.check_finding_on_disk(&placed.finding().id)?;
        }
        Ok(())
    }

    /// Write what the plan changes. Returns how many files were written.
    pub(crate) fn apply_retarget(&mut self, plan: Retarget) -> Result<usize> {
        let changes = plan.views.transpose()?.unwrap_or_default();
        self.write_view_changes(&changes)?;
        let mut written = changes.len();
        if let Some((notes, kind, old, new)) = plan.notes {
            self.retarget_notes(&notes, kind, &old, &new)?;
            written += notes.len();
        }
        if !plan.sections.is_empty() {
            let mut structure = self.structure.clone();
            for (id, custom) in plan.sections {
                if let Some(section) = structure.section_mut(&id) {
                    section.custom = custom;
                }
            }
            self.apply_move(&self.structure.clone(), structure)?;
            written += 1;
        }
        for event in plan.events {
            self.put_record(event)?;
            written += 1;
        }
        for fact in plan.facts {
            self.put_record(fact)?;
            written += 1;
        }
        for thread in plan.threads {
            self.put_record(thread)?;
            written += 1;
        }
        for meta in plan.scenes {
            let id = meta.id.clone();
            let path = self.scene_path(&id);
            let scene = self.scenes.get_mut(&id).ok_or_else(|| no_scene(&id))?;
            scene.set_meta(meta)?;
            write_atomic(&path, scene.to_text().as_bytes())?;
            written += 1;
        }
        for meta in plan.entities {
            let id = meta.id.clone();
            let path = self.entity_path(&id).ok_or_else(|| no_entity(&id))?;
            let entity = self.entities.get_mut(&id).expect("entity_path checked");
            entity.set_meta(meta)?;
            write_atomic(&path, entity.to_text().as_bytes())?;
            written += 1;
        }
        for placed in plan.findings {
            self.write_finding(placed)?;
            written += 1;
        }
        let calendars_changed = !plan.calendars.is_empty();
        for (id, text) in plan.calendars {
            write_atomic(&self.calendar_path(&id), text.as_bytes())?;
            self.story.calendar_texts.insert(id, text);
            written += 1;
        }
        if let Some(timeline) = plan.timeline {
            self.change_section("timeline", |m| &m.timeline, &timeline)?;
            written += 1;
        } else if calendars_changed {
            self.rebuild_calendars();
        }
        Ok(written)
    }
}

/// Point `slot` at `new` if it is `old`.
fn retarget_slug(slot: &mut Slug, old: &Slug, new: &Slug) -> bool {
    let hit = slot == old;
    if hit {
        *slot = new.clone();
    }
    hit
}

fn retarget_slugs(list: &mut [Slug], old: &Slug, new: &Slug) -> bool {
    list.iter_mut().fold(false, |hit, slot| retarget_slug(slot, old, new) | hit)
}

fn retarget_option(slot: &mut Option<Slug>, old: &Slug, new: &Slug) -> bool {
    slot.as_mut().is_some_and(|slot| retarget_slug(slot, old, new))
}

/// Move a scene's hash to its new id.
fn retarget_hashes(hashes: &mut SourceHashes, old: &Slug, new: &Slug) -> bool {
    match hashes.remove(old) {
        Some(hash) => {
            hashes.insert(new.clone(), hash);
            true
        }
        None => false,
    }
}

/// A time's `calendar`, or the event or scene of its `after`/`before`.
fn retarget_time(spec: &mut Option<TimeSpec>, target: &StoryTarget, new: &Slug) -> bool {
    let Some(spec) = spec else { return false };
    let relatives = [spec.after.as_mut(), spec.before.as_mut()].into_iter().flatten();
    match target {
        StoryTarget::Calendar(old) => retarget_option(&mut spec.calendar, old, new),
        StoryTarget::Event(old) => relatives.fold(false, |hit, r| retarget_option(&mut r.event, old, new) | hit),
        StoryTarget::Scene(old) => relatives.fold(false, |hit, r| retarget_option(&mut r.scene, old, new) | hit),
        StoryTarget::Entity(_) | StoryTarget::Fact(_) | StoryTarget::Thread(_) => false,
    }
}

/// Collects the fields that referred to the target.
struct Fields<T>(Vec<T>);

impl<T> Fields<T> {
    fn hit(&mut self, field: impl Into<T>, yes: bool) {
        if yes {
            self.0.push(field.into());
        }
    }
}

fn retarget_event(event: &mut Event, target: &StoryTarget, new: &Slug) -> Vec<&'static str> {
    let mut fields = Fields(Vec::new());
    match target {
        StoryTarget::Scene(old) => {
            fields.hit("depicted_in", retarget_slugs(&mut event.depicted_in, old, new));
            fields.hit("time", retarget_time(&mut event.time, target, new));
            fields.hit("source_hashes", retarget_hashes(&mut event.source_hashes, old, new));
        }
        StoryTarget::Entity(old) => {
            fields.hit("participants", retarget_slugs(&mut event.participants, old, new));
            fields.hit("location", retarget_option(&mut event.location, old, new));
        }
        StoryTarget::Event(old) => {
            fields.hit("leads_to", retarget_slugs(&mut event.leads_to, old, new));
            fields.hit("time", retarget_time(&mut event.time, target, new));
        }
        StoryTarget::Thread(old) => fields.hit("threads", retarget_slugs(&mut event.threads, old, new)),
        StoryTarget::Calendar(_) => fields.hit("time", retarget_time(&mut event.time, target, new)),
        StoryTarget::Fact(_) => {}
    }
    fields.0
}

fn retarget_fact(fact: &mut Fact, target: &StoryTarget, new: &Slug) -> Vec<&'static str> {
    let mut fields = Fields(Vec::new());
    fn changes(states: &mut [CharacterStates]) -> impl Iterator<Item = &mut Change> {
        states.iter_mut().flat_map(|s| s.changes.iter_mut())
    }
    match target {
        StoryTarget::Scene(old) => {
            let hit = changes(&mut fact.states).fold(false, |hit, c| retarget_option(&mut c.at_scene, old, new) | hit);
            fields.hit("at_scene", hit);
            fields.hit("source_hashes", retarget_hashes(&mut fact.source_hashes, old, new));
        }
        StoryTarget::Entity(old) => {
            let mut who = false;
            for states in &mut fact.states {
                if states.who == old.as_str() {
                    states.who = new.to_string();
                    who = true;
                }
            }
            fields.hit("who", who);
            let mut source = false;
            for change in changes(&mut fact.states) {
                if let Some(s) = &mut change.source
                    && s == old.as_str()
                {
                    *s = new.to_string();
                    source = true;
                }
            }
            fields.hit("source", source);
        }
        StoryTarget::Event(old) => {
            let hit = changes(&mut fact.states).fold(false, |hit, c| retarget_option(&mut c.at_event, old, new) | hit);
            fields.hit("at_event", hit);
        }
        StoryTarget::Fact(_) | StoryTarget::Thread(_) | StoryTarget::Calendar(_) => {}
    }
    fields.0
}

fn retarget_thread(thread: &mut Thread, target: &StoryTarget, new: &Slug) -> Vec<&'static str> {
    let mut fields = Fields(Vec::new());
    match target {
        StoryTarget::Event(old) => fields.hit("events", retarget_slugs(&mut thread.events, old, new)),
        StoryTarget::Scene(old) => fields.hit("source_hashes", retarget_hashes(&mut thread.source_hashes, old, new)),
        StoryTarget::Entity(_) | StoryTarget::Fact(_) | StoryTarget::Thread(_) | StoryTarget::Calendar(_) => {}
    }
    fields.0
}

fn retarget_scene(meta: &mut SceneMeta, target: &StoryTarget, new: &Slug) -> Vec<&'static str> {
    let mut fields = Fields(Vec::new());
    match target {
        StoryTarget::Thread(old) => fields.hit("threads", retarget_slugs(&mut meta.threads, old, new)),
        StoryTarget::Event(_) | StoryTarget::Scene(_) | StoryTarget::Calendar(_) => {
            fields.hit("time", retarget_time(&mut meta.time, target, new));
        }
        StoryTarget::Entity(_) | StoryTarget::Fact(_) => {}
    }
    fields.0
}

/// A finding's passages in a scene, or the records it names.
fn retarget_finding(finding: &mut Finding, target: &StoryTarget, new: &Slug) -> Vec<&'static str> {
    let mut fields = Fields(Vec::new());
    let (old, record): (&Slug, fn(Slug) -> RecordRef) = match target {
        StoryTarget::Scene(old) => {
            let hit = finding.passages.iter_mut().fold(false, |hit, p| retarget_slug(&mut p.scene, old, new) | hit);
            fields.hit("passages", hit);
            return fields.0;
        }
        StoryTarget::Calendar(_) => return fields.0,
        StoryTarget::Entity(old) => (old, RecordRef::Entity),
        StoryTarget::Event(old) => (old, RecordRef::Event),
        StoryTarget::Fact(old) => (old, RecordRef::Fact),
        StoryTarget::Thread(old) => (old, RecordRef::Thread),
    };
    let (old, new) = (record(old.clone()), record(new.clone()).key());
    let mut hit = false;
    for named in finding.records.iter_mut().filter(|r| RecordRef::parse_key(r).as_ref() == Some(&old)) {
        named.clone_from(&new);
        hit = true;
    }
    fields.hit("records", hit);
    fields.0
}

/// An entity's `source_hashes`, `date` field calendars, and timed `changes`.
fn retarget_entity(meta: &mut EntityMeta, ty: Option<&EntityType>, target: &StoryTarget, new: &Slug) -> Vec<String> {
    let mut fields = Fields(Vec::new());
    let (old_cal, old_ev, old_sc) = match target {
        StoryTarget::Scene(old) => {
            fields.hit("source_hashes", retarget_hashes(&mut meta.source_hashes, old, new));
            (None, None, Some(old))
        }
        StoryTarget::Calendar(old) => {
            for field in ty.into_iter().flat_map(|t| &t.fields).filter(|f| f.kind == FieldKind::Date) {
                let hit = meta
                    .extra
                    .get_mut(&field.key)
                    .and_then(|v| v.as_object_mut()?.get_mut("calendar"))
                    .is_some_and(|c| c.as_str() == Some(old.as_str()) && { *c = serde_json::Value::String(new.to_string()); true });
                fields.hit(field.key.clone(), hit);
            }
            (Some(old), None, None)
        }
        StoryTarget::Event(old) => (None, Some(old), None),
        StoryTarget::Entity(_) | StoryTarget::Fact(_) | StoryTarget::Thread(_) => (None, None, None),
    };
    fields.0.extend(crate::entity::changes::retarget_changes(&mut meta.changes, ty, old_cal, old_ev, old_sc, None, new));
    fields.0
}

/// A calendar's text with its `epoch`'s `calendar` changed, if it names
/// `old`; the rest of the text is kept as typed.
fn retarget_epoch(text: &str, old: &Slug, new: &Slug) -> Option<String> {
    let mut doc: toml_edit::DocumentMut = text.parse().ok()?;
    let value = doc.get_mut("epoch")?.get_mut("calendar")?.as_value_mut()?;
    if value.as_str() != Some(old.as_str()) {
        return None;
    }
    let decor = value.decor().clone();
    *value = new.as_str().into();
    *value.decor_mut() = decor;
    Some(doc.to_string())
}
