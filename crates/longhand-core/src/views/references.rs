//! Retarget typed filter values, book pins and scene constants during ID changes.
//! A matching title or free-text search term stays exactly as entered.

use super::{ScaleType, View};
use crate::dataset::{Query, Source};
use crate::fields::{Field, FieldKind};
use crate::project::StoryTarget;
use crate::{Error, Project, Result, Slug, fsutil::write_checked};

#[derive(Debug)]
pub(crate) struct Change {
    id: Slug,
    before: String,
    after: String,
}

fn field_of(project: &Project, q: &Query, key: &str) -> Option<FieldKind> {
    let key = key.strip_prefix("custom.")?;
    if q.source == Source::Codex {
        let ty = project.resolved_entity_type(q.entry_type.as_ref()?)?;
        let f = ty.fields.iter().find(|f| f.key == key)?;
        return Some(f.kind);
    }
    let target = match q.source {
        Source::Scenes => "scene".into(),
        Source::Sections => format!("level:{}", q.level.as_ref()?),
        Source::LocalChecks
        | Source::Sessions
        | Source::Reviews
        | Source::Knowledge
        | Source::Codex
        | Source::Mentions
        | Source::Threads
        | Source::Events
        | Source::Findings => return None,
    };
    project.planning_field(&target, key).map(|f| f.kind)
}

fn update(project: &Project, query: &mut Query, target: Option<&StoryTarget>, old: &Slug, new: &Slug) {
    if target.is_none() && query.book.as_ref() == Some(old) {
        query.book = Some(new.clone());
    }
    for (i, kind) in
        query.filter.iter().map(|f| field_of(project, query, &f.field)).collect::<Vec<_>>().into_iter().enumerate()
    {
        let Some(f) = query.filter.get_mut(i) else { continue };
        let key = f.field.as_str();
        let typed = match target {
            None => matches!(key, "section" | "chapter" | "parent" | "book") || kind == Some(FieldKind::Section),
            Some(StoryTarget::Scene(_)) => {
                matches!(key, "scene" | "scenes" | "depicted_in") || kind == Some(FieldKind::Scene)
            }
            Some(StoryTarget::Entity(_)) => {
                matches!(key, "entry" | "pov" | "participants" | "location" | "who") || kind == Some(FieldKind::Ref)
            }
            Some(StoryTarget::Event(_)) => key == "event",
            Some(StoryTarget::Thread(_)) => key == "thread",
            Some(StoryTarget::Fact(_)) => key == "fact",
            Some(StoryTarget::FactGroup(_)) => false,
            Some(StoryTarget::Calendar(_)) => {
                if kind == Some(FieldKind::Date)
                    && let Some(id) = f.value.get_mut("calendar")
                    && id.as_str() == Some(old.as_str())
                {
                    *id = new.to_string().into();
                }
                false
            }
        };
        if typed && f.value.as_str() == Some(old.as_str()) {
            f.value = new.to_string().into();
        }
    }
}

impl Project {
    pub(crate) fn view_changes(&self, target: Option<&StoryTarget>, old: &Slug, new: &Slug) -> Result<Vec<Change>> {
        if old == new {
            return Ok(Vec::new());
        }
        let mut changes = Vec::new();
        for saved in self.views()? {
            let Ok(before) = saved.definition else { continue };
            let mut view = before.clone();
            for q in std::iter::once(&mut view.query).chain(view.sources.values_mut()) {
                update(self, q, target, old, new);
            }
            if matches!(target, Some(StoryTarget::Scene(_))) {
                for layer in &mut view.layers {
                    for b in [&mut layer.x, &mut layer.y].into_iter().chain(&mut layer.x2).chain(&mut layer.y2) {
                        if b.scale
                            .as_ref()
                            .and_then(|name| view.scales.get(name))
                            .is_some_and(|s| matches!(s.kind, ScaleType::ManuscriptScenes | ScaleType::ManuscriptWords))
                            && b.value.as_ref().and_then(|v| v.as_str()) == Some(old.as_str())
                        {
                            b.value = Some(new.to_string().into());
                        }
                    }
                }
            }
            if before != view {
                changes.push(Change { id: saved.id, before: saved.text, after: view.text().map_err(Error::Invalid)? });
            }
        }
        Ok(changes)
    }

    pub(crate) fn view_level_changes(&self, old: &Slug, new: &Slug) -> Result<Vec<Change>> {
        self.view_query_changes(|q| {
            if q.level.as_ref() == Some(old) {
                q.level = Some(new.clone());
            }
        }, old, new)
    }

    pub(crate) fn view_entry_type_changes(&self, old: &Slug, new: &Slug) -> Result<Vec<Change>> {
        self.view_query_changes(|q| {
            if q.entry_type.as_ref() == Some(old) {
                q.entry_type = Some(new.clone());
            }
        }, old, new)
    }

    fn view_query_changes(&self, mut edit: impl FnMut(&mut Query), old: &Slug, new: &Slug) -> Result<Vec<Change>> {
        if old == new {
            return Ok(Vec::new());
        }
        let mut changes = Vec::new();
        for saved in self.views()? {
            let Ok(before) = saved.definition else { continue };
            let mut view = before.clone();
            for q in std::iter::once(&mut view.query).chain(view.sources.values_mut()) {
                edit(q);
            }
            if before != view {
                changes.push(Change { id: saved.id, before: saved.text, after: view.text().map_err(Error::Invalid)? });
            }
        }
        Ok(changes)
    }

    pub(crate) fn write_view_changes(&self, changes: &[Change]) -> Result<()> {
        for change in changes {
            let path = self.root().join(format!("views/{}.toml", change.id));
            if self.view_text(&change.id)?.as_deref() != Some(&change.before) {
                return Err(Error::ChangedOnDisk(path));
            }
            write_checked(&path, Some(&change.before), &change.after)?;
        }
        Ok(())
    }

    pub fn views_using_field(&self, field: &Field) -> Vec<String> {
        let key = format!("custom.{}", field.key);
        self.views()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|s| {
                let v: View = s.definition.ok()?;
                let applicable = v.queries(None).values().any(|q| {
                    (q.source == Source::Scenes && field.on_text_files(self.levels()))
                        || (q.source == Source::Codex
                            && q.entry_type
                                .as_ref()
                                .is_some_and(|id| field.target.strip_prefix("codex:") == Some(id.as_str())))
                        || q.level.as_ref().is_some_and(|l| field.on_level(l))
                });
                (applicable && s.text.contains(&key)).then_some(v.name)
            })
            .collect()
    }
}
