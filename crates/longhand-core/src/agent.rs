//! Writes made by agents, with the rules the MCP server enforces
//! (`docs/design/agents/README.md`): manuscript prose is read-only, writes
//! are checked against the type templates, records that aren't `agent`
//! get proposals instead of being overwritten, and everything is stamped
//! with the agent.
//!
//! The MCP server (`crates/longhand-mcp`) is a thin layer over these.

use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::annotation::{AUTHOR_HUMAN, Annotation, Kind, Status, now_rfc3339};
use crate::entity::{EntityFile, EntityMeta, EntityType, FieldDef, FieldKind, Provenance, RESERVED_KEYS};
use crate::fsutil::write_atomic;
use crate::proposal::{Proposal, Target};
use crate::{Error, Project, Result, Slug};

/// The agent making a write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    /// A slug made from the MCP client's name, e.g. `claude-code`.
    pub name: String,
    /// The title of the task in progress (`begin_task`), if any; recorded
    /// on proposals.
    pub task: Option<String>,
}

impl Agent {
    /// An agent named after an MCP client's `clientInfo.name`, made into a
    /// slug (`"Claude Code"` → `claude-code`; `agent` if nothing is left).
    pub fn from_client_name(client: &str) -> Self {
        let name = Slug::from_title(client).map_or_else(|| "agent".to_owned(), |s| s.to_string());
        Self { name, task: None }
    }

    /// The `author` of the agent's annotations and proposals.
    pub fn author(&self) -> String {
        format!("agent:{}", self.name)
    }
}

/// `upsert_entity`'s input.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityInput {
    /// The entity type.
    pub kind: Slug,
    /// `None` when creating: made from the name, unique.
    pub id: Option<Slug>,
    /// Required when creating.
    pub name: Option<String>,
    /// Merged into the entity's fields: a key replaces that field, `null`
    /// removes it, keys not given stay. `aliases` is a field here.
    pub fields: BTreeMap<String, serde_json::Value>,
    /// Replaces the body if given.
    pub prose: Option<String>,
    /// Scenes the write is based on: each is stamped in `source_hashes`
    /// with its current hash; a scene that doesn't exist is removed.
    pub sources: Vec<Slug>,
    /// Why; kept on a proposal.
    pub note: String,
}

/// `upsert_event`, `upsert_fact` and `upsert_thread`'s input.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordInput {
    pub kind: crate::story::RecordKind,
    /// `None` when creating: made from the title (a fact's statement),
    /// unique.
    pub id: Option<Slug>,
    /// Merged into the record: a key given replaces that value, `null`
    /// removes it, keys not given stay. The keys of the kind's file
    /// (`docs/design/agents/milestone-6.md`), except `id`,
    /// `provenance` and `source_hashes`; a fact's `states` maps `who` to
    /// that character's complete list of changes (`null` removes them).
    pub fields: serde_json::Map<String, serde_json::Value>,
    /// As for [`EntityInput::sources`].
    pub sources: Vec<Slug>,
    /// Why; kept on a proposal.
    pub note: String,
}

/// `add_annotation`'s input.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationInput {
    pub scene: Slug,
    /// `Comment`, `Suggestion`, `Link` or `NoLink`.
    pub kind: Kind,
    /// Exact text from the scene's prose. Empty for a reply.
    pub quote: String,
    /// 1-based paragraph ([`crate::text::paragraphs`]) the quote is in.
    pub paragraph: Option<usize>,
    /// 1-based occurrence of the quote (within `paragraph`, if given).
    pub occurrence: Option<usize>,
    pub body: String,
    /// For a suggestion.
    pub replacement: Option<String>,
    /// For a link.
    pub target: Option<Slug>,
    /// For a reply: the id of the comment that starts the thread.
    pub reply_to: Option<String>,
}

/// What an agent's write did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteOutcome {
    Created { id: Slug, path: PathBuf },
    Updated { id: Slug, path: PathBuf },
    /// The record isn't the agent's to overwrite: a proposal was written.
    Proposed { id: Slug, proposal: String, path: PathBuf },
    /// The write changed nothing.
    Unchanged { id: Slug },
}

impl WriteOutcome {
    /// The files written, relative to the project root, for the agent's
    /// commit.
    pub fn paths(&self) -> Vec<PathBuf> {
        match self {
            Self::Created { path, .. } | Self::Updated { path, .. } | Self::Proposed { path, .. } => vec![path.clone()],
            Self::Unchanged { .. } => Vec::new(),
        }
    }
}


impl Project {
    /// Create or change an entity as `agent`. A new entity, or one whose
    /// provenance is `agent`, is written with provenance `agent`; a `human`
    /// or `confirmed` one gets a proposal (replacing the agent's earlier
    /// open proposal for it). Fails, writing nothing, if the input doesn't
    /// fit the type; the message lists what's allowed.
    ///
    /// A proposal builds on the agent's earlier open proposal for the same
    /// record, if that was made against the file as it is now, so several
    /// writes in a row add up to one proposal.
    pub fn agent_upsert_entity(&mut self, agent: &Agent, input: EntityInput) -> Result<WriteOutcome> {
        let ty = self.entity_type(&input.kind).ok_or_else(|| self.no_type_error(&input.kind))?.clone();
        let Some(current) = input.id.as_ref().and_then(|id| self.entity(id)).cloned() else {
            return self.agent_create_entity(&ty, &input);
        };
        let id = current.meta().id.clone();
        if current.meta().kind != input.kind {
            return Err(invalid(format!(
                "{id} is a {}, not a {}; an entity's type can't be changed (to make a new {}, leave out the id or \
                 pick an unused one)",
                current.meta().kind,
                input.kind,
                input.kind
            )));
        }
        if current.meta().provenance != Provenance::Agent {
            return self.propose_entity(agent, &ty, &current, &input);
        }
        let updated = self.merge_entity_input(&ty, &current, &input)?;
        if same_entity(&updated, &current) {
            return Ok(WriteOutcome::Unchanged { id });
        }
        let path = self.put_entity(updated)?;
        Ok(WriteOutcome::Updated { id, path: self.relative(&path) })
    }

    /// Create an entity type, or propose a change to an existing one.
    pub fn agent_upsert_entity_type(
        &mut self,
        agent: &Agent,
        id: &Slug,
        mut ty: EntityType,
        note: &str,
    ) -> Result<WriteOutcome> {
        ty.name = ty.name.trim().to_owned();
        ty.id = Some(id.clone());
        self.check_entity_type(id, &ty)?;
        for field in &ty.fields {
            if let Some(to) = &field.to
                && to != id
                && self.entity_type(to).is_none()
            {
                return Err(invalid(format!(
                    "the field \"{}\" refers to the type {to}, which doesn't exist; the types are {}",
                    field.key,
                    self.type_list()
                )));
            }
        }
        let proposed = toml::to_string_pretty(&ty).map_err(|e| Error::serialize("entity type", e))?;
        let Some(current) = self.entity_type(id) else {
            let path = self.add_entity_type(id, ty)?;
            return Ok(WriteOutcome::Created { id: id.clone(), path: self.relative(&path) });
        };
        let unchanged = WriteOutcome::Unchanged { id: id.clone() };
        if toml::to_string_pretty(current).ok().as_deref() == Some(proposed.as_str()) {
            return Ok(unchanged);
        }
        let abs = self.entity_type_path(id);
        let base = fs::read_to_string(&abs).map_err(|e| Error::io(&abs, e))?;
        if base == proposed {
            return Ok(unchanged);
        }
        let target = Target::EntityType(id.clone());
        let earlier = self.own_proposals(agent, &target);
        if earlier.iter().any(|p| p.base == base && p.proposed == proposed) {
            return Ok(unchanged);
        }
        let draft = Draft { target, path: rel_string(&self.relative(&abs)), base, proposed, note };
        let (proposal, path) = self.write_proposal(agent, draft, &earlier)?;
        Ok(WriteOutcome::Proposed { id: id.clone(), proposal, path })
    }

    /// Add an annotation to a scene, anchored to the quote as the scene is
    /// on disk now, and write the scene's annotations file (merging with
    /// any change made since it was read). Returns the annotation's id and
    /// the file written. An ambiguous or missing quote fails, saying which
    /// paragraphs it occurs in.
    pub fn agent_add_annotation(&mut self, agent: &Agent, input: AnnotationInput) -> Result<(String, PathBuf)> {
        let scene_id = &input.scene;
        if !matches!(input.kind, Kind::Comment | Kind::Suggestion | Kind::Link | Kind::NoLink) {
            return Err(invalid(
                "agents can add comment, suggestion, link and no-link annotations; other kinds are the writer's",
            ));
        }
        let prose = self.scene(scene_id).ok_or_else(|| no_scene(scene_id))?.prose().to_owned();
        let mut set = self.annotations(scene_id);
        let mut annotation = Annotation::new(input.kind.clone(), agent.author());
        annotation.body = input.body.trim().to_owned();

        if input.replacement.is_some() && input.kind != Kind::Suggestion {
            return Err(invalid("replacement is only for suggestions; leave it out, or make the kind suggestion"));
        }
        if input.target.is_some() && input.kind != Kind::Link {
            return Err(invalid("target is only for links; leave it out, or make the kind link"));
        }
        let range = match &input.reply_to {
            Some(parent) => {
                let parent = parent.trim();
                if input.kind != Kind::Comment {
                    return Err(invalid("a reply is a comment: use kind comment with reply_to"));
                }
                if !input.quote.is_empty() {
                    return Err(invalid("a reply has no quote of its own (it shares its thread's); leave quote out"));
                }
                let Some(first) = set.get(parent) else {
                    return Err(invalid(format!(
                        "scene {scene_id} has no annotation {parent}; list_annotations shows the ids"
                    )));
                };
                if let Some(root) = &first.reply_to {
                    return Err(invalid(format!(
                        "{parent} is itself a reply; reply to the comment that starts the thread, {root}"
                    )));
                }
                if first.kind != Kind::Comment {
                    return Err(invalid(format!(
                        "{parent} is a {}; only comments take replies",
                        kind_name(&first.kind)
                    )));
                }
                annotation.reply_to = Some(parent.to_owned());
                None
            }
            None => {
                if input.quote.is_empty() {
                    return Err(invalid(
                        "give quote: the exact text to annotate, copied from read_scene (or reply_to, to reply to \
                         a comment)",
                    ));
                }
                let range = locate_quote(&prose, &input.quote, input.paragraph, input.occurrence)
                    .map_err(|e| invalid(format!("in scene {scene_id}: {e}")))?;
                Some(range)
            }
        };

        match input.kind {
            Kind::Comment if annotation.body.is_empty() => {
                return Err(invalid("a comment needs a body: what you want to say"));
            }
            Kind::Suggestion => {
                let Some(replacement) = &input.replacement else {
                    return Err(invalid(
                        "a suggestion needs a replacement: the text to put in place of the quote (empty to \
                         delete it)",
                    ));
                };
                if replacement == &input.quote {
                    return Err(invalid("the replacement is the same as the quote, so it would change nothing"));
                }
                annotation.replacement = Some(replacement.clone());
            }
            Kind::Link => {
                let Some(target) = &input.target else {
                    return Err(invalid("a link needs a target: the id of the entity the quote refers to"));
                };
                if self.entity(target).is_none() {
                    return Err(invalid(format!(
                        "there's no entity {target} to link to; list_entities shows the ids (create it first with \
                         upsert_entity)"
                    )));
                }
                annotation.target = Some(target.clone());
            }
            _ => {}
        }

        let id = set.add(annotation, range, &prose);
        self.set_annotations(scene_id, set)?;
        Ok((id, self.relative(&self.annotations_path(scene_id))))
    }

    /// Resolve one of the agent's own annotations: a comment (and its
    /// thread) becomes `resolved`, a suggestion `rejected`. Fails for
    /// annotations by anyone else. Returns the file written.
    pub fn agent_resolve_annotation(&mut self, agent: &Agent, scene: &Slug, id: &str) -> Result<PathBuf> {
        self.scene(scene).ok_or_else(|| no_scene(scene))?;
        let mut set = self.annotations(scene);
        let id = id.trim();
        let Some(annotation) = set.get(id).cloned() else {
            return Err(invalid(format!("scene {scene} has no annotation {id}; list_annotations shows the ids")));
        };
        if annotation.author != agent.author() {
            let by = match annotation.author.as_str() {
                AUTHOR_HUMAN | "" => "the writer".to_owned(),
                other => other.to_owned(),
            };
            return Err(invalid(format!(
                "{id} is by {by}; you can only resolve your own annotations (yours are by {}). To respond, \
                 add a comment instead",
                agent.author()
            )));
        }
        if let Some(root) = &annotation.reply_to {
            return Err(invalid(format!("{id} is a reply; resolve the thread by resolving its first comment, {root}")));
        }
        let path = self.relative(&self.annotations_path(scene));
        if !annotation.status.is_open() {
            return Ok(path);
        }
        match annotation.kind {
            Kind::Comment => set.set_status(id, Status::Resolved),
            Kind::Suggestion => {
                set.update(id, |a| a.status = Status::Rejected);
            }
            other => {
                return Err(invalid(format!(
                    "{id} is a {}; only comments and suggestions can be resolved",
                    kind_name(&other)
                )));
            }
        }
        self.set_annotations(scene, set)?;
        Ok(path)
    }

    // ---- Helpers --------------------------------------------------------

    fn agent_create_entity(&mut self, ty: &EntityType, input: &EntityInput) -> Result<WriteOutcome> {
        let type_name = ty.name.to_lowercase();
        let name = input.name.as_deref().map(str::trim).unwrap_or_default();
        if name.is_empty() {
            return Err(invalid(match &input.id {
                Some(id) => format!("there's no entity {id}; to create a {type_name} with that id, give its name too"),
                None => format!("a new {type_name} needs a name"),
            }));
        }
        let id = match &input.id {
            Some(id) if !self.entity_id_free(id) => {
                return Err(invalid(format!(
                    "the id {id} is taken by a sheet that didn't load (see the project's problems); pick another \
                     id, or leave it out to make one from the name"
                )));
            }
            Some(id) => id.clone(),
            None => {
                let lower = name.to_lowercase();
                let entities = self.entities_of(&input.kind);
                if let Some(same) = entities.into_iter().find(|e| e.meta().name.trim().to_lowercase() == lower) {
                    let same = &same.meta().id;
                    return Err(invalid(format!(
                        "a {type_name} named {name} already exists ({same}); pass id \"{same}\" to change it, or \
                         give the new one a different name"
                    )));
                }
                let base = Slug::from_title(name).unwrap_or_else(|| Slug::new("entity").expect("valid"));
                Slug::unique(base, |s| !self.entity_id_free(s))
            }
        };
        let mut meta = EntityMeta::new(id.clone(), input.kind.clone(), name);
        meta.provenance = Provenance::Agent;
        let blank = EntityFile::new(meta, "")?;
        let entity = self.merge_entity_input(ty, &blank, input)?;
        let path = self.put_entity(entity)?;
        Ok(WriteOutcome::Created { id, path: self.relative(&path) })
    }

    /// Propose `input` as a change to `current`, a `human` or `confirmed`
    /// entity.
    fn propose_entity(
        &mut self,
        agent: &Agent,
        ty: &EntityType,
        current: &EntityFile,
        input: &EntityInput,
    ) -> Result<WriteOutcome> {
        let id = current.meta().id.clone();
        self.check_entity_on_disk(&id)?;
        let abs = self.entity_path(&id).ok_or_else(|| invalid(format!("no entity {id}")))?;
        let base = current.to_text();
        let target = Target::Entity(id.clone());
        let earlier = self.own_proposals(agent, &target);
        // Build on the agent's open proposal, if it was made against the
        // file as it is now and still parses as this entity.
        let start = earlier.iter().filter(|p| p.base == base).find_map(|p| {
            let doc = EntityFile::parse(&abs, &p.proposed, || current.meta().clone()).ok()?;
            (doc.meta().id == id && doc.meta().kind == current.meta().kind).then_some(doc)
        });
        let builds_on_earlier = start.is_some();
        let start = start.unwrap_or_else(|| current.clone());
        let mut updated = self.merge_entity_input(ty, &start, input)?;
        if updated.meta().provenance != current.meta().provenance {
            let mut meta = updated.meta().clone();
            meta.provenance = current.meta().provenance;
            updated.set_meta(meta)?;
        }
        let unchanged = WriteOutcome::Unchanged { id: id.clone() };
        if same_entity_but_hashes(&updated, current) {
            // Nothing the writer wrote changes. Back to the file as it is:
            // the earlier proposal is withdrawn.
            if builds_on_earlier {
                for p in &earlier {
                    self.reject_proposal(&p.id)?;
                }
            }
            // New hashes alone are written in place
            // (`docs/design/file-formats/story-records.md`, "Staleness").
            if updated.meta().source_hashes == current.meta().source_hashes {
                return Ok(unchanged);
            }
            let mut stamped = current.clone();
            let mut meta = current.meta().clone();
            meta.source_hashes = updated.meta().source_hashes.clone();
            stamped.set_meta(meta)?;
            let path = self.put_entity(stamped)?;
            return Ok(WriteOutcome::Updated { id, path: self.relative(&path) });
        }
        if same_entity(&updated, &start) {
            return Ok(unchanged);
        }
        let path = rel_string(&self.relative(&abs));
        let draft = Draft { target, path, base, proposed: updated.to_text(), note: &input.note };
        let (proposal, path) = self.write_proposal(agent, draft, &earlier)?;
        Ok(WriteOutcome::Proposed { id, proposal, path })
    }

    /// `base` with `input`'s name, fields and prose merged in, checked
    /// against the type, and its sources stamped. Every problem is reported
    /// at once.
    fn merge_entity_input(&self, ty: &EntityType, base: &EntityFile, input: &EntityInput) -> Result<EntityFile> {
        let mut meta = base.meta().clone();
        let mut errors = Vec::new();
        let mut unknown = false;
        if let Some(name) = &input.name {
            match name.trim() {
                "" => errors.push("the name can't be blank".to_owned()),
                name => meta.name = name.to_owned(),
            }
        }
        for (key, value) in &input.fields {
            match self.check_field(ty, &meta, key, value) {
                Ok(value) => meta.set_field(key, value),
                Err(FieldError::Unknown) => {
                    unknown = true;
                    errors.push(format!("{} has no field \"{key}\"", ty.name));
                }
                Err(FieldError::Invalid(message)) => errors.push(message),
            }
        }
        if unknown {
            errors.push(format!(
                "The fields of {} are: {}. (To add a field, change the type with upsert_entity_type.)",
                ty.name,
                field_list(ty)
            ));
        }
        if !errors.is_empty() {
            return Err(invalid(errors.join("\n")));
        }
        self.stamp_sources(&mut meta.source_hashes, &input.sources);
        let mut doc = base.clone();
        if &meta != base.meta() {
            doc.set_meta(meta)?;
        }
        if let Some(prose) = &input.prose {
            let prose = normalize_prose(prose);
            if base.prose().trim_end() != prose.trim_end() {
                doc.set_prose(prose);
            }
        }
        Ok(doc)
    }

    /// The value to store for `key` (`None` removes the field), or why
    /// `value` doesn't fit the type.
    fn check_field(
        &self,
        ty: &EntityType,
        meta: &EntityMeta,
        key: &str,
        value: &Value,
    ) -> Result<Option<Value>, FieldError> {
        if RESERVED_KEYS.contains(&key) {
            return Err(FieldError::Invalid(match key {
                "name" => "set the name with name, not in fields".to_owned(),
                _ => format!("\"{key}\" is built in and can't be set in fields"),
            }));
        }
        let def = ty.fields.iter().find(|f| f.key == key).cloned().or_else(|| {
            (key == ALIASES).then(|| FieldDef::new(ALIASES, FieldKind::List))
        });
        if value.is_null() {
            // Removing a field the type doesn't define (left over on the
            // sheet) is fine too.
            return match def.is_some() || meta.extra.contains_key(key) {
                true => Ok(None),
                false => Err(FieldError::Unknown),
            };
        }
        let def = def.ok_or(FieldError::Unknown)?;
        let wrong = |expected: &str| {
            FieldError::Invalid(format!("{key} takes {expected}, not {} ({value})", value_kind(value)))
        };
        let value = match def.kind {
            FieldKind::Text | FieldKind::Longtext => Value::String(scalar_string(value).ok_or_else(|| wrong("text"))?),
            FieldKind::Number => match value {
                Value::Number(_) => value.clone(),
                Value::String(s) => parse_number(s).ok_or_else(|| wrong("a number"))?,
                _ => return Err(wrong("a number")),
            },
            FieldKind::Enum => {
                let text = scalar_string(value).ok_or_else(|| wrong("one of its options"))?;
                let text = text.trim();
                let option = def.options.iter().find(|o| o.as_str() == text).or_else(|| {
                    def.options.iter().find(|o| o.to_lowercase() == text.to_lowercase())
                });
                match option {
                    Some(option) => Value::String(option.clone()),
                    None if text.is_empty() => return Ok(None),
                    None => {
                        return Err(FieldError::Invalid(format!(
                            "{key} can't be \"{text}\"; its options are {}",
                            def.options.join(", ")
                        )));
                    }
                }
            }
            FieldKind::List => {
                let Value::Array(items) = value else {
                    return Err(wrong("a list of strings, e.g. [\"Mara\", \"Miss Voss\"]"));
                };
                let mut out = Vec::new();
                for item in items {
                    let text = scalar_string(item).ok_or_else(|| wrong("a list of strings"))?;
                    let text = text.trim();
                    if !text.is_empty() && !out.iter().any(|v: &Value| v.as_str() == Some(text)) {
                        out.push(Value::String(text.to_owned()));
                    }
                }
                Value::Array(out)
            }
            FieldKind::Ref if def.multiple => {
                let Value::Array(items) = value else {
                    return Err(wrong("a list of entity ids, e.g. [\"mara-voss\"]"));
                };
                let mut out: Vec<Value> = Vec::new();
                for item in items {
                    let id = self.check_ref(&def, meta, item)?;
                    if !out.iter().any(|v| v.as_str() == Some(id.as_str())) {
                        out.push(Value::String(id));
                    }
                }
                Value::Array(out)
            }
            FieldKind::Ref => {
                if value.is_array() {
                    return Err(wrong("one entity id"));
                }
                Value::String(self.check_ref(&def, meta, value)?)
            }
            FieldKind::Date => check_date(key, value, meta.extra.get(key))?,
        };
        Ok(Some(value))
    }

    /// The id in `value`, if it names an entity `def` may refer to.
    fn check_ref(&self, def: &FieldDef, own: &EntityMeta, value: &Value) -> Result<String, FieldError> {
        let key = &def.key;
        let Some(text) = value.as_str().map(str::trim) else {
            return Err(FieldError::Invalid(format!(
                "{key} takes entity ids (strings), not {} ({value})",
                value_kind(value)
            )));
        };
        let Ok(id) = Slug::new(text) else {
            return Err(FieldError::Invalid(format!(
                "{key}: \"{text}\" isn't an entity id; ids look like mara-voss (list_entities shows them)"
            )));
        };
        let kind = if id == own.id { Some(own.kind.clone()) } else { self.entity(&id).map(|e| e.meta().kind.clone()) };
        let Some(kind) = kind else {
            return Err(FieldError::Invalid(format!(
                "{key}: there's no entity {id}; use the id of an existing one (list_entities shows them), or \
                 create it first"
            )));
        };
        if let Some(to) = &def.to
            && to != &kind
        {
            return Err(FieldError::Invalid(format!("{key} takes {to} ids, but {id} is a {kind}")));
        }
        Ok(id.to_string())
    }

    /// The agent's proposals for `target`, oldest first.
    fn own_proposals(&self, agent: &Agent, target: &Target) -> Vec<Proposal> {
        let author = agent.author();
        self.proposals().0.into_iter().filter(|p| p.author == author && &p.target == target).collect()
    }

    /// Write a proposal, in place of the agent's `earlier` ones for the
    /// same target: the first keeps its id, any others are deleted.
    /// Returns the proposal's id and file, relative to the root.
    fn write_proposal(&mut self, agent: &Agent, draft: Draft, earlier: &[Proposal]) -> Result<(String, PathBuf)> {
        let id = match earlier.first() {
            Some(p) => p.id.clone(),
            None => self.new_proposal_id(),
        };
        let proposal = Proposal {
            id: id.clone(),
            author: agent.author(),
            created: now_rfc3339(),
            task: agent.task.clone(),
            note: draft.note.trim().to_owned(),
            target: draft.target,
            path: draft.path,
            base: draft.base,
            proposed: draft.proposed,
            extra: toml::Table::new(),
        };
        let path = Proposal::file_path(&id);
        write_atomic(&self.root().join(&path), proposal.to_toml()?.as_bytes())?;
        for p in earlier.iter().skip(1) {
            self.reject_proposal(&p.id)?;
        }
        Ok((id, path))
    }

    /// `p-` and six hex digits, not used by a proposal file.
    fn new_proposal_id(&self) -> String {
        loop {
            let id = format!("p-{}", &uuid::Uuid::new_v4().simple().to_string()[..6]);
            if !self.root().join(Proposal::file_path(&id)).exists() {
                return id;
            }
        }
    }

    fn relative(&self, path: &Path) -> PathBuf {
        path.strip_prefix(self.root()).map_or_else(|_| path.to_path_buf(), Path::to_path_buf)
    }

    fn type_list(&self) -> String {
        self.entity_types().map(|(id, _)| id.to_string()).collect::<Vec<_>>().join(", ")
    }

    fn no_type_error(&self, kind: &Slug) -> Error {
        invalid(format!(
            "there's no entity type {kind}; the types are {} (create one with upsert_entity_type)",
            self.type_list()
        ))
    }
}

/// A proposal to write.
struct Draft<'a> {
    target: Target,
    path: String,
    base: String,
    proposed: String,
    note: &'a str,
}

enum FieldError {
    /// The type has no such field.
    Unknown,
    Invalid(String),
}

const ALIASES: &str = "aliases";

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

fn no_scene(id: &Slug) -> Error {
    invalid(format!("there's no scene {id}; list_structure shows the scene ids"))
}

fn same_entity(a: &EntityFile, b: &EntityFile) -> bool {
    a.meta() == b.meta() && a.prose() == b.prose()
}

/// The same but for `source_hashes`: the same as far as the writer is
/// concerned.
fn same_entity_but_hashes(a: &EntityFile, b: &EntityFile) -> bool {
    let (mut x, mut y) = (a.meta().clone(), b.meta().clone());
    x.source_hashes.clear();
    y.source_hashes.clear();
    x == y && a.prose() == b.prose()
}

/// Prose for a sheet's body: no blank lines before it, one newline after.
fn normalize_prose(prose: &str) -> String {
    let prose = prose.trim_start_matches(['\n', '\r']).trim_end();
    if prose.is_empty() { String::new() } else { format!("{prose}\n") }
}

/// A path relative to the root as a proposal stores it: `/`-separated.
fn rel_string(path: &Path) -> String {
    path.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

/// A string, number or boolean as text.
fn scalar_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn parse_number(text: &str) -> Option<Value> {
    let text = text.trim();
    if let Ok(n) = text.parse::<i64>() {
        return Some(Value::Number(n.into()));
    }
    text.parse::<f64>().ok().and_then(serde_json::Number::from_f64).map(Value::Number)
}

fn value_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "true or false",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

/// A date as the app stores it (`crates/longhand/src/sheet/fields.rs`): a
/// plain string, or `{ at, calendar }`. A plain string given for a date
/// stored as a map sets its `at` and keeps the rest, as the sheet does.
fn check_date(key: &str, value: &Value, current: Option<&Value>) -> Result<Value, FieldError> {
    let wrong = || {
        FieldError::Invalid(format!(
            "{key} takes a date: a string such as \"1158-11-02\", or {{\"at\": \"1158-11-02\", \"calendar\": \
             \"calder\"}}; not {value}"
        ))
    };
    match value {
        Value::String(_) | Value::Number(_) => {
            let at = scalar_string(value).ok_or_else(wrong)?.trim().to_owned();
            Ok(match current {
                Some(Value::Object(map)) => {
                    let mut map = map.clone();
                    map.insert("at".into(), Value::String(at));
                    Value::Object(map)
                }
                _ => Value::String(at),
            })
        }
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                if k != "at" && k != "calendar" {
                    return Err(FieldError::Invalid(format!(
                        "{key}: a date takes \"at\" and, optionally, \"calendar\"; not \"{k}\""
                    )));
                }
                let text = scalar_string(v).ok_or_else(wrong)?.trim().to_owned();
                if !text.is_empty() {
                    out.insert(k.clone(), Value::String(text));
                }
            }
            if !out.contains_key("at") {
                return Err(wrong());
            }
            Ok(Value::Object(out))
        }
        _ => Err(wrong()),
    }
}

/// The type's fields for a message: `role (enum: protagonist, …)`.
fn field_list(ty: &EntityType) -> String {
    let mut fields: Vec<String> = Vec::new();
    if !ty.fields.iter().any(|f| f.key == ALIASES) {
        fields.push(format!("{ALIASES} (list)"));
    }
    for f in &ty.fields {
        fields.push(match f.kind {
            FieldKind::Enum => format!("{} (enum: {})", f.key, f.options.join(", ")),
            FieldKind::Ref => {
                let to = f.to.as_ref().map_or_else(|| "any entity".to_owned(), |t| format!("{t}"));
                if f.multiple {
                    format!("{} (list of ids of {to})", f.key)
                } else {
                    format!("{} (id of {to})", f.key)
                }
            }
            FieldKind::Date => format!("{} (date)", f.key),
            kind => format!("{} ({})", f.key, kind.key()),
        });
    }
    fields.join(", ")
}

fn kind_name(kind: &Kind) -> &str {
    match kind {
        Kind::Comment => "comment",
        Kind::Suggestion => "suggestion",
        Kind::Link => "link",
        Kind::NoLink => "no-link",
        Kind::Revision => "revision mark",
        Kind::Other(other) => other,
    }
}

/// Where `quote` is in `prose`, narrowed by `paragraph` and `occurrence`
/// (both 1-based); exactly one place must be left. The error says where
/// it occurs, for a model to try again.
fn locate_quote(
    prose: &str,
    quote: &str,
    paragraph: Option<usize>,
    occurrence: Option<usize>,
) -> std::result::Result<Range<usize>, String> {
    let paras = crate::text::paragraphs(prose);
    let para_of = |at: usize| paras.iter().position(|r| at < r.end).map_or(paras.len().max(1), |i| i + 1);
    let mut hits: Vec<(usize, usize)> = Vec::new();
    let mut from = 0;
    while let Some(i) = prose[from..].find(quote) {
        let at = from + i;
        hits.push((at, para_of(at)));
        from = at + prose[at..].chars().next().map_or(1, char::len_utf8);
    }
    let shown = short(quote);
    if hits.is_empty() {
        let mut message = format!("\"{shown}\" isn't in the scene's prose.");
        let numbered = quote.trim_start().strip_prefix('[').and_then(|r| r.split_once(']')).is_some_and(|(n, _)| {
            !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
        });
        if numbered {
            message.push_str(" Leave out the paragraph number ([3]): it isn't part of the text.");
        } else if prose.to_lowercase().contains(&quote.to_lowercase()) {
            message.push_str(" It occurs with different capitalization; copy it exactly.");
        }
        message.push_str(
            " The quote must be exact text as read_scene shows it (Markdown such as *emphasis* included, \
             paragraph numbers left out); a short phrase from one paragraph is safest.",
        );
        return Err(message);
    }
    if let Some(p) = paragraph {
        if p == 0 || p > paras.len() {
            return Err(format!(
                "there's no paragraph {p}: the scene has {} paragraphs, numbered from 1",
                paras.len()
            ));
        }
        let all: Vec<usize> = hits.iter().map(|h| h.1).collect();
        hits.retain(|h| h.1 == p);
        if hits.is_empty() {
            return Err(format!("\"{shown}\" isn't in paragraph {p}; it occurs in {}", where_(&all)));
        }
    }
    let within = paragraph.map(|p| format!(" in paragraph {p}")).unwrap_or_default();
    if let Some(o) = occurrence {
        if o == 0 || o > hits.len() {
            return Err(format!(
                "there's no occurrence {o}: \"{shown}\" occurs {}{within} (occurrences are numbered from 1)",
                times(hits.len())
            ));
        }
        hits = vec![hits[o - 1]];
    }
    if hits.len() > 1 {
        let paras: Vec<usize> = hits.iter().map(|h| h.1).collect();
        let same_paragraph = paras.windows(2).any(|w| w[0] == w[1]);
        let advice = match (paragraph, same_paragraph) {
            (Some(_), _) => "pass occurrence (1-based, within that paragraph) to pick one".to_owned(),
            (None, false) => "pass paragraph to pick one".to_owned(),
            (None, true) => "pass paragraph to pick one, and occurrence (1-based, within that paragraph) where it \
                             occurs more than once in it"
                .to_owned(),
        };
        let place = if paragraph.is_some() { String::new() } else { format!(", in {}", where_(&paras)) };
        return Err(format!("\"{shown}\" occurs {}{within}{place}; {advice}", times(hits.len())));
    }
    let at = hits[0].0;
    Ok(at..at + quote.len())
}

/// A quote for a message, cut short if long.
fn short(quote: &str) -> String {
    const MAX: usize = 60;
    match quote.char_indices().nth(MAX) {
        Some((at, _)) => format!("{}…", &quote[..at]),
        None => quote.to_owned(),
    }
}

fn times(n: usize) -> String {
    match n {
        1 => "once".to_owned(),
        2 => "twice".to_owned(),
        n => format!("{n} times"),
    }
}

/// Paragraph numbers for a message: `paragraphs 2 and 5 (twice in 5)`.
fn where_(paras: &[usize]) -> String {
    let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
    for p in paras {
        *counts.entry(*p).or_default() += 1;
    }
    let numbers: Vec<String> = counts.keys().map(usize::to_string).collect();
    let list = match numbers.as_slice() {
        [one] => format!("paragraph {one}"),
        [rest @ .., last] => format!("paragraphs {} and {last}", rest.join(", ")),
        [] => "no paragraph".to_owned(),
    };
    let repeats: Vec<String> =
        counts.iter().filter(|(_, n)| **n > 1).map(|(p, n)| format!("{} in {p}", times(*n))).collect();
    if repeats.is_empty() { list } else { format!("{list} ({})", repeats.join(", ")) }
}

mod story;

#[cfg(test)]
mod tests;
