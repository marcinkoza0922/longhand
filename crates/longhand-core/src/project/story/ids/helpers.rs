//! Pure per-record retarget helpers for [`super::Project::plan_retarget`].

use super::super::StoryTarget;
use crate::entity::{EntityMeta, EntityType, FieldKind};
use crate::issue::Issue;
use crate::scene::DocumentMeta;
use crate::story::records::{Change, CharacterStates, Fact, RecordRef, SourceHashes, Thread};
use crate::story::structured::{FactObject, SpanAnchor};
use crate::story::time::TimeSpec;
use crate::Slug;

/// Point `slot` at `new` if it is `old`.
pub(super) fn retarget_slug(slot: &mut Slug, old: &Slug, new: &Slug) -> bool {
    let hit = slot == old;
    if hit {
        *slot = new.clone();
    }
    hit
}

pub(super) fn retarget_slugs(list: &mut [Slug], old: &Slug, new: &Slug) -> bool {
    list.iter_mut().fold(false, |hit, slot| retarget_slug(slot, old, new) | hit)
}

pub(super) fn retarget_option(slot: &mut Option<Slug>, old: &Slug, new: &Slug) -> bool {
    slot.as_mut().is_some_and(|slot| retarget_slug(slot, old, new))
}

/// Move a document's hash to its new id.
fn retarget_hashes(hashes: &mut SourceHashes, old: &Slug, new: &Slug) -> bool {
    match hashes.remove(old) {
        Some(hash) => {
            hashes.insert(new.clone(), hash);
            true
        }
        None => false,
    }
}

/// A time's `calendar`, or the event or document of its `after`/`before`.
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

pub(super) fn retarget_fact(fact: &mut Fact, target: &StoryTarget, new: &Slug) -> Vec<&'static str> {
    let mut fields = Fields(Vec::new());
    fn changes(states: &mut [CharacterStates]) -> impl Iterator<Item = &mut Change> {
        states.iter_mut().flat_map(|s| s.changes.iter_mut())
    }
    fn retarget_span_anchor(anchor: &mut Option<SpanAnchor>, target: &StoryTarget, new: &Slug) -> bool {
        let Some(anchor) = anchor else { return false };
        match anchor {
            SpanAnchor::Start => false,
            SpanAnchor::Scene(id) => match target {
                StoryTarget::Scene(old) => retarget_slug(id, old, new),
                StoryTarget::Entity(_)
                | StoryTarget::Event(_)
                | StoryTarget::Fact(_)
                | StoryTarget::Thread(_)
                | StoryTarget::Calendar(_) => false,
            },
            SpanAnchor::Event(id) => match target {
                StoryTarget::Event(old) => retarget_slug(id, old, new),
                StoryTarget::Scene(_)
                | StoryTarget::Entity(_)
                | StoryTarget::Fact(_)
                | StoryTarget::Thread(_)
                | StoryTarget::Calendar(_) => false,
            },
            SpanAnchor::Date { calendar, .. } => match target {
                StoryTarget::Calendar(old) => retarget_option(calendar, old, new),
                StoryTarget::Scene(_)
                | StoryTarget::Entity(_)
                | StoryTarget::Event(_)
                | StoryTarget::Fact(_)
                | StoryTarget::Thread(_) => false,
            },
        }
    }
    match target {
        StoryTarget::Scene(old) => {
            let hit = changes(&mut fact.states).fold(false, |hit, c| retarget_option(&mut c.at_scene, old, new) | hit);
            fields.hit("at_scene", hit);
            if let Some(valid) = &mut fact.valid {
                let vh = retarget_span_anchor(&mut valid.from, target, new)
                    | retarget_span_anchor(&mut valid.until, target, new);
                fields.hit("valid", vh);
            }
            if let Some(src) = &mut fact.field {
                fields.hit("field", retarget_span_anchor(&mut src.change_from, target, new));
            }
            fields.hit("source_hashes", retarget_hashes(&mut fact.source_hashes, old, new));
        }
        StoryTarget::Entity(old) => {
            fields.hit("subjects", retarget_slugs(&mut fact.subjects, old, new));
            if let Some(structure) = &mut fact.structure {
                let mut sh = retarget_slug(&mut structure.subject, old, new);
                if let FactObject::Entity(obj) = &mut structure.object {
                    sh |= retarget_slug(obj, old, new);
                }
                fields.hit("structure", sh);
            }
            if let Some(src) = &mut fact.field {
                fields.hit("field", retarget_slug(&mut src.entity, old, new));
            }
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
            if let Some(valid) = &mut fact.valid {
                let vh = retarget_span_anchor(&mut valid.from, target, new)
                    | retarget_span_anchor(&mut valid.until, target, new);
                fields.hit("valid", vh);
            }
            if let Some(src) = &mut fact.field {
                fields.hit("field", retarget_span_anchor(&mut src.change_from, target, new));
            }
        }
        StoryTarget::Calendar(old) => {
            let hit = changes(&mut fact.states).fold(false, |hit, c| retarget_option(&mut c.calendar, old, new) | hit);
            fields.hit("calendar", hit);
            if let Some(valid) = &mut fact.valid {
                let vh = retarget_span_anchor(&mut valid.from, target, new)
                    | retarget_span_anchor(&mut valid.until, target, new);
                fields.hit("valid", vh);
            }
            if let Some(src) = &mut fact.field {
                fields.hit("field", retarget_span_anchor(&mut src.change_from, target, new));
            }
        }
        StoryTarget::Fact(_) | StoryTarget::Thread(_) => {}
    }
    fields.0
}

pub(super) fn retarget_thread(thread: &mut Thread, target: &StoryTarget, new: &Slug) -> Vec<&'static str> {
    let mut fields = Fields(Vec::new());
    match target {
        StoryTarget::Event(old) => fields.hit("events", retarget_slugs(&mut thread.events, old, new)),
        StoryTarget::Scene(old) => fields.hit("source_hashes", retarget_hashes(&mut thread.source_hashes, old, new)),
        StoryTarget::Entity(_)
        | StoryTarget::Fact(_)
        | StoryTarget::Thread(_)
        | StoryTarget::Calendar(_) => {}
    }
    fields.0
}

pub(super) fn retarget_document(meta: &mut DocumentMeta, target: &StoryTarget, new: &Slug) -> Vec<&'static str> {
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

/// An issue's passages in a document, or the records it names.
pub(super) fn retarget_issue(finding: &mut Issue, target: &StoryTarget, new: &Slug) -> Vec<&'static str> {
    let mut fields = Fields(Vec::new());
    let (old, record): (&Slug, fn(Slug) -> RecordRef) = match target {
        StoryTarget::Scene(old) => {
            let hit = finding.passages.iter_mut().fold(false, |hit, p| retarget_slug(&mut p.scene, old, new) | hit);
            fields.hit("passages", hit);
            return fields.0;
        }
        StoryTarget::Calendar(_) => return fields.0,
        StoryTarget::Entity(old) => {
            let hit = finding.entries.iter_mut().fold(false, |hit, p| retarget_slug(&mut p.entry, old, new) | hit);
            fields.hit("entries", hit);
            (old, RecordRef::Entity)
        }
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

/// An entity's `source_hashes`, `date` field calendars, `time` fields, and timed `changes`.
pub(super) fn retarget_entity(
    meta: &mut EntityMeta,
    ty: Option<&EntityType>,
    target: &StoryTarget,
    new: &Slug,
) -> Vec<String> {
    let mut fields = Fields(Vec::new());
    for field in ty.into_iter().flat_map(|t| &t.fields).filter(|f| f.kind == FieldKind::Time) {
        if let Some(val) = meta.extra.get_mut(&field.key)
            && let Ok(mut spec) = serde_json::from_value::<TimeSpec>(val.clone())
        {
            let mut opt = Some(spec);
            if retarget_time(&mut opt, target, new) {
                spec = opt.expect("was Some");
                if let Ok(updated) = serde_json::to_value(spec) {
                    *val = updated;
                    fields.hit(field.key.clone(), true);
                }
            }
        }
    }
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
                    .is_some_and(|c| {
                        c.as_str() == Some(old.as_str()) && {
                            *c = serde_json::Value::String(new.to_string());
                            true
                        }
                    });
                fields.hit(field.key.clone(), hit);
            }
            (Some(old), None, None)
        }
        StoryTarget::Event(old) => {
            for field in ty.into_iter().flat_map(|t| &t.fields).filter(|f| f.kind == FieldKind::Ref) {
                if let Some(value) = meta.extra.get_mut(&field.key)
                    && crate::entity::changes::value_mentions_id(value, old)
                {
                    *value = crate::project::entities::retarget_value(value.take(), old, new);
                    fields.hit(field.key.clone(), true);
                }
            }
            (None, Some(old), None)
        }
        StoryTarget::Entity(_) | StoryTarget::Fact(_) | StoryTarget::Thread(_) => {
            (None, None, None)
        }
    };
    fields.0.extend(crate::entity::changes::retarget_changes(
        &mut meta.changes,
        ty,
        old_cal,
        old_ev,
        old_sc,
        None,
        new,
    ));
    fields.0
}

/// A calendar's text with its `epoch`'s `calendar` changed, if it names
/// `old`; the rest of the text is kept as typed.
pub(super) fn retarget_epoch(text: &str, old: &Slug, new: &Slug) -> Option<String> {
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
