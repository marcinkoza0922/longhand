//! Capture typed evidence against the current Codex schema.

use crate::annotation::Anchor;
use crate::entity::{ALIASES_KEY, EntityMeta, FieldKind, NAME_KEY};
use crate::review::{EntryEvidence, EntryLocation, Target, TextSlot};
use crate::{Error, Project, Result, Slug};

impl Project {
    pub(crate) fn field_kind(&self, meta: &EntityMeta, key: &str) -> Result<FieldKind> {
        if key == NAME_KEY {
            return Ok(FieldKind::Text);
        }
        if key == ALIASES_KEY {
            return Ok(FieldKind::List);
        }
        if !crate::entity::RESERVED_KEYS.contains(&key)
            && let Some(field) = self.entity_type_effective_fields(&meta.kind).into_iter().find(|f| f.key == key)
        {
            return Ok(field.kind);
        }
        Err(Error::Invalid(format!("Missing field {key}.")))
    }

    pub fn slot_text(&self, id: &Slug, slot: &TextSlot) -> Result<String> {
        let entry = self.entity(id).ok_or_else(|| Error::Invalid(format!("Missing entry {id}.")))?;
        let meta = entry.meta();
        match slot {
            TextSlot::Notes => Ok(entry.prose().to_owned()),
            TextSlot::Field(key) if key == NAME_KEY => Ok(meta.name.clone()),
            TextSlot::Field(key) => {
                if !matches!(self.field_kind(meta, key)?, FieldKind::Text | FieldKind::Longtext) {
                    return Err(Error::Invalid("Choose a text field.".into()));
                }
                match meta.field(key) {
                    Some(serde_json::Value::String(text)) => Ok(text),
                    None => Ok(String::new()),
                    Some(_) => Err(Error::Invalid("Invalid text field.".into())),
                }
            }
        }
    }

    pub(super) fn entry_evidence(&self, id: &Slug, key: Option<&str>) -> Result<EntryEvidence> {
        let entry = self.entity(id).ok_or_else(|| Error::Invalid(format!("Missing entry {id}.")))?;
        let meta = entry.meta();
        if let Some(key) = key {
            self.field_kind(meta, key)?;
            let value = if key == NAME_KEY { Some(meta.name.clone().into()) } else { meta.field(key) };
            return Ok(EntryEvidence::Field {
                key: key.into(),
                absent: value.is_none(),
                observed: value.map(|v| v.to_string()),
            });
        }
        let fields = self
            .entity_type_effective_fields(&meta.kind)
            .into_iter()
            .filter_map(|f| meta.field(&f.key).map(|value| (f.key, value)))
            .collect::<std::collections::BTreeMap<_, _>>();
        let content = serde_json::to_vec(&(&meta.name, &meta.aliases, fields, &meta.changes, entry.prose()))
            .map_err(|e| Error::serialize("entry", e))?;
        Ok(EntryEvidence::Entry { digest: blake3::hash(&content).to_hex().to_string() })
    }

    /// Capture the value at dismissal separately from the original report.
    pub(crate) fn entry_observation(&self, location: &EntryLocation) -> Option<String> {
        let id = &location.entry;
        if let Some(anchor) = &location.anchor {
            let text = self.slot_text(id, &location.evidence.slot()?).ok()?;
            return text.get(anchor.locate(&text)?).map(str::to_owned);
        }
        let key = match &location.evidence {
            EntryEvidence::Field { key, .. } => Some(key.as_str()),
            EntryEvidence::Entry { .. } | EntryEvidence::Notes => None,
        };
        serde_json::to_string(&self.entry_evidence(id, key).ok()?).ok()
    }

    pub(crate) fn entry_location(&self, target: &Target, note: &str) -> Result<EntryLocation> {
        let (id, evidence, anchor) = match target {
            Target::Entry(id) => (id, self.entry_evidence(id, None)?, None),
            Target::Field(id, key) => (id, self.entry_evidence(id, Some(key))?, None),
            Target::EntryText(id, slot, range) => {
                let source = self.slot_text(id, slot)?;
                if source.get(range.clone()).is_none() {
                    return Err(Error::Invalid("Check the selection.".into()));
                }
                let evidence = match slot {
                    TextSlot::Notes => EntryEvidence::Notes,
                    TextSlot::Field(key) => EntryEvidence::Field { key: key.clone(), observed: None, absent: false },
                };
                (id, evidence, Some(Anchor::new(&source, range.clone())))
            }
            Target::Scene(..) => return Err(Error::Invalid("Choose an entry.".into())),
        };
        self.check_entry_source(id)?;
        Ok(EntryLocation {
            id: Slug::new(format!("loc-{}", uuid::Uuid::new_v4().simple()))?,
            entry: id.clone(),
            evidence,
            anchor,
            note: note.trim().into(),
            extra: toml::Table::new(),
        })
    }

    /// Capture the exact source shown in a feedback form, including absent fields.
    pub fn review_source(&self, target: &Target) -> Result<String> {
        match target {
            Target::Scene(id, _) => {
                self.check_review_target(id)?;
                self.document(id).map(|s| s.prose().to_owned()).ok_or_else(|| Error::Invalid("Missing scene.".into()))
            }
            Target::Entry(id) | Target::Field(id, _) | Target::EntryText(id, ..) => {
                self.check_entry_source(id)?;
                match target {
                    Target::EntryText(_, slot, _) => self.slot_text(id, slot),
                    Target::Field(_, key) => Ok(serde_json::to_string(&self.entry_evidence(id, Some(key))?).map_err(|e| Error::serialize("field", e))?),
                    Target::Entry(_) => self.entity(id).map(|e| e.to_text()).ok_or_else(|| Error::Invalid("Missing entry.".into())),
                    Target::Scene(..) => Err(Error::Invalid("Choose an entry.".into())),
                }
            }
        }
    }

    pub(crate) fn check_entry_source(&self, id: &Slug) -> Result<()> {
        let path = self.entity_path(id).ok_or_else(|| Error::Invalid(format!("Missing entry {id}.")))?;
        let relative = path.strip_prefix(self.root()).map_err(|e| Error::Invalid(e.to_string()))?;
        crate::fsutil::checked_path(self.root(), &relative.to_string_lossy())?;
        self.check_entity_on_disk(id)?;
        let current = self.entity(id).ok_or_else(|| Error::Invalid("Missing entry.".into()))?;
        let kind = &current.meta().kind;
        let saved = Self::saved_snapshot(self.root())?;
        if saved.resolved_entity_type(kind) != self.resolved_entity_type(kind)
            || saved.entity(id).is_none_or(|e| e.to_text() != current.to_text())
        {
            return Err(Error::ChangedOnDisk(path));
        }
        Ok(())
    }
}
