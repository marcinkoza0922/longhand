//! Source records in manuscript order. Calculate offsets before applying filters.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use crate::{Project, Slug, draft::projection::Projection, stats};
use super::{Input, Link, Query, Scope, Source, story};

pub(super) struct Place<'a> {
    pub scene: &'a Slug,
    pub book: Option<&'a Slug>,
    pub chapter: Option<&'a Slug>,
    pub position: Option<usize>,
    pub start: Option<usize>,
    pub words: usize,
}

impl Place<'_> {
    pub fn end(&self) -> Option<usize> {
        self.start.map(|n| n + self.words)
    }
}

fn places<'a>(p: &'a Project, q: &Query) -> Result<Vec<Place<'a>>, String> {
    if q.scope == Scope::CurrentBook {
        p.check_book_boundaries().and_then(|()| p.book_section(q.book.as_ref())).map_err(|e| e.to_string())?;
    } else if q.book.is_some() {
        return Err("Use current-book scope with a book ID.".into());
    }
    let mut out = Vec::new();
    if q.scope == Scope::Unplaced {
        if matches!(q.source, Source::Sections | Source::LocalChecks) {
            return Err("Choose a placed book or the project for this dataset.".into());
        }
        let placed = p.structure.scenes().collect::<BTreeSet<_>>();
        for (scene, _) in p.scenes().filter(|(id, _)| !placed.contains(id)) {
            out.push(Place {
                scene, book: None, chapter: None, position: None, start: None, words: p.scene_word_count(scene),
            });
        }
        return Ok(out);
    }
    let mut offsets = BTreeMap::<_, (usize, usize)>::new();
    for chapter in &p.structure.sections {
        let book = p.manuscript_of(&chapter.id).map(|s| &s.id);
        if q.scope == Scope::CurrentBook && book != q.book.as_ref() {
            continue;
        }
        let (position, start) = offsets.entry(book).or_default();
        for scene in &chapter.scenes {
            let words = p.scene_word_count(scene);
            let chapter_id = p.chapter_place(scene).map(|c| &c.section.id).unwrap_or(&chapter.id);
            out.push(Place {
                scene, book, chapter: Some(chapter_id), position: Some(*position), start: Some(*start), words,
            });
            *position += 1;
            *start += words;
        }
    }
    Ok(out)
}

pub(super) fn collect(p: &Project, q: &Query) -> Result<Input, String> {
    let places = places(p, q)?;
    let mut input = Input::default();
    let selected = places.iter().map(|place| place.scene).collect::<BTreeSet<_>>();
    let shared = q.scope == Scope::Project || (q.scope == Scope::CurrentBook && q.book.is_none());
    match q.source {
        Source::Scenes => {
            for place in places {
                let Some(scene) = p.scene(place.scene) else {
                    input.warnings.push(format!("Missing scene {}.", place.scene));
                    continue;
                };
                let meta = scene.meta();
                let mut values = json!({
                    "scene": place.scene, "book": place.book, "chapter": place.chapter, "pov": meta.pov,
                    "chapter_title": place.chapter.and_then(|id| p.structure.section(id)).map(|s| &s.title),
                    "title": meta.title, "status": meta.status, "position": place.position,
                    "start_words": place.start, "end_words": place.end(), "words": place.words,
                });
                for (key, value) in &meta.custom {
                    custom(&mut values, key, Some(value));
                }
                input.add(Link::scene(place.scene, place.scene, None), values)?;
            }
        }
        Source::Sections => {
            let mut order = BTreeMap::<_, usize>::new();
            for section in &p.structure.sections {
                let book = p.manuscript_of(&section.id).map(|s| &s.id);
                if q.scope == Scope::CurrentBook && q.book.as_ref() != book {
                    continue;
                }
                let position = order.entry(book).or_default();
                let index = *position;
                *position += 1;
                if q.level.as_ref().is_some_and(|id| id != &section.level) {
                    continue;
                }
                let mut values = json!({
                    "section": section.id, "book": book, "level": section.level, "parent": section.parent,
                    "title": section.title, "position": index, "scene_count": p.structure.scenes_in(&section.id).count(),
                    "words": p.section_word_count(&section.id),
                });
                let answers = if section.uses_scene_fields(p.levels())
                    && let [scene_id] = section.scenes.as_slice()
                    && let Some(scene) = p.scene(scene_id)
                {
                    &scene.meta().custom
                } else {
                    &section.custom
                };
                for (key, value) in answers {
                    custom(&mut values, key, Some(value));
                }
                input.add(Link::record(&section.id), values)?;
            }
        }
        Source::Mentions => mentions(p, &places, &mut input)?,
        Source::Codex => {
            let mut ids = BTreeSet::new();
            if !shared {
                for place in places {
                    ids.extend(p.mentions().entities_in(place.scene).into_iter().map(|(id, _)| id));
                    ids.extend(p.scene(place.scene).and_then(|s| s.meta().pov.clone()));
                }
            }
            for (id, entity) in p.entities() {
                let meta = entity.meta();
                if (!shared && !ids.contains(id))
                    || q.entry_type.as_ref().is_some_and(|ty| !p.entity_type_is_or_subtype_of(&meta.kind, ty))
                {
                    continue;
                }
                let parent_type = p.entity_type(&meta.kind).and_then(|t| t.parent.as_ref());
                let mut values = json!({
                    "entry": id, "entry_type": meta.kind, "parent_type": parent_type, "name": meta.name,
                    "aliases": meta.aliases,
                });
                if let Some(ty) = q.entry_type.as_ref().and_then(|id| p.resolved_entity_type(id)) {
                    for field in &ty.fields {
                        custom(&mut values, &field.key, meta.extra.get(&field.key));
                    }
                }
                input.add(Link::record(id), values)?;
            }
        }
        Source::Events => story::events(p, &selected, shared, &mut input)?,
        Source::Threads => story::threads(p, &places, &mut input)?,
        Source::Knowledge => story::knowledge(p, &selected, q.scope, &mut input)?,
        Source::Findings => {
            for placed in p.findings() {
                let f = placed.finding();
                let mut seen = BTreeSet::new();
                let scenes = f.passages.iter().map(|s| &s.scene).filter(|s| seen.insert(*s)).collect::<Vec<_>>();
                if !shared && !scenes.iter().any(|scene| selected.contains(scene)) {
                    continue;
                }
                input.add(Link::record(&f.id), json!({
                    "finding": f.id, "check": f.check.as_ref().map(|check| &check.id), "scenes": scenes, "kind": f.kind.key(),
                    "author": f.author, "status": f.status.key(), "summary": f.summary,
                }))?;
            }
        }
        Source::Sessions => sessions(p, &selected, shared, &mut input)?,
        Source::Reviews => {
            for place in places {
                for (pass, at, hash) in p.latest_reviews(place.scene) {
                    let changed = hash.and_then(|hash| p.scene(place.scene).map(|s| crate::story::stale::prose_hash(s.prose()) != hash));
                    input.add(Link::scene(format!("{}/{pass}", place.scene), place.scene, None), json!({
                        "scene": place.scene, "pass": pass, "date": at.to_string(), "finished": hash.is_some(), "changed": changed,
                    }))?;
                }
            }
        }
        Source::LocalChecks => {
            use crate::rules::{self, Rules};
            let text = rules::read(p.root()).map_err(|e| e.to_string())?.unwrap_or_default();
            let rules = Rules::parse(&text).map_err(|e| e.to_string())?;
            let scope = q.book.clone().map_or(rules::Scope::Project, rules::Scope::Section);
            let drafts = scope.drafts(p).map_err(|e| e.to_string())?;
            let report = rules::matches(&rules, &drafts);
            input.warnings.extend(report.problems);
            // Rule windows use Unicode words. Dataset positions always use
            // the outline's count so a check and a mention agree.
            let mut hits = report.hits.into_iter().peekable();
            for place in places {
                if !hits.peek().is_some_and(|hit| &hit.location.scene == place.scene) {
                    continue;
                }
                let Some(scene) = p.scene(place.scene) else { continue };
                let projection = Projection::new(scene.prose());
                let starts = word_starts(&projection.text);
                while let Some(hit) = hits.next_if(|hit| &hit.location.scene == place.scene) {
                    let loc = hit.location;
                    let visible = projection.visible(loc.range.start);
                    let offset = place.start.map(|start| start + starts.partition_point(|i| *i < visible));
                    let id = format!("{}/{}/{}-{}", hit.rule, loc.scene, loc.range.start, loc.range.end);
                    let link = Link::scene(id, &loc.scene, Some((loc.range, loc.revision)));
                    input.add(link, json!({
                        "scene": loc.scene, "book": place.book, "rule": hit.rule,
                        "word_offset": offset, "passage": hit.matched,
                    }))?;
                }
            }
        }
    }
    Ok(input)
}

fn custom(values: &mut Value, key: &str, value: Option<&Value>) {
    if let (Some(map), Some(value)) = (values.as_object_mut(), value) {
        map.insert(format!("custom.{key}"), value.clone());
    }
}

fn mentions(p: &Project, places: &[Place], input: &mut Input) -> Result<(), String> {
    for place in places {
        let Some(scene) = p.scene(place.scene) else { continue };
        let prose = scene.prose();
        let revision = blake3::hash(prose.as_bytes());
        let projection = Projection::new(prose);
        let starts = word_starts(&projection.text);
        let overrides = p.annotations(place.scene).link_overrides();
        for hit in p.linker().find_with(prose, &overrides) {
            let id = format!("{}/{}-{}", place.scene, hit.range.start, hit.range.end);
            let visible = projection.visible(hit.range.start);
            let offset = place.start.map(|start| start + starts.partition_point(|i| *i < visible));
            let link = Link::scene(id, place.scene, Some((hit.range.clone(), revision)));
            input.add(link, json!({
                "entry": hit.entity, "entry_type": p.entity(&hit.entity).map(|e| &e.meta().kind),
                "scene": place.scene, "book": place.book, "word_offset": offset, "position": place.position, "passage": prose.get(hit.range),
            }))?;
        }
    }
    Ok(())
}

/// Same token convention as the outline. Index once per scene, even with thousands of matches.
fn word_starts(text: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut word = false;
    for (ix, c) in text.char_indices() {
        if c.is_whitespace() {
            word = false;
        } else if !word && c.is_alphanumeric() {
            word = true;
            out.push(ix);
        }
    }
    out
}

fn sessions(p: &Project, selected: &BTreeSet<&Slug>, shared: bool, input: &mut Input) -> Result<(), String> {
    let (sessions, problems) = stats::read(p.root()).map_err(|e| e.to_string())?;
    input.warnings.extend(problems.into_iter().map(|p| p.message));
    let mut skipped = 0;
    for (index, s) in sessions.iter().enumerate() {
        let (added, removed) = if shared {
            (s.added, s.removed)
        } else {
            if s.changes.is_empty() {
                skipped += 1;
                continue;
            }
            let mut changes = s.changes.iter().filter(|c| Slug::new(&c.scene).is_ok_and(|id| selected.contains(&id))).peekable();
            if changes.peek().is_none() {
                continue;
            }
            changes.fold((0u64, 0u64), |(a, r), c| (a.saturating_add(c.added), r.saturating_add(c.removed)))
        };
        input.add(Link::record(format!("{index}/{}", s.start)), json!({
            "date": s.start.to_string(), "duration": s.duration().as_secs(), "added": added, "removed": removed,
        }))?;
    }
    if skipped > 0 {
        input.warnings.push(format!("{skipped} older sessions have no breakdown by book and were omitted."));
    }
    Ok(())
}
