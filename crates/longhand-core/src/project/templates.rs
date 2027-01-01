//! Template edits, assignment, and the defaults applied once at creation.

use crate::manifest::{TEMPLATE_FORMAT, MANIFEST_FILE, edit};
use crate::structure::STRUCTURE_FILE;
use crate::templates::{Kind, Offers, Template, Templates};
use crate::{Error, Problem, Project, Result, Slug};

use super::{check_file_unchanged, no_document};

const UNKNOWN: &str = "Unknown template ";

impl Problem {
    /// A missing reference doesn't prevent editing the file to repair it.
    pub fn is_template_warning(&self) -> bool {
        self.message.starts_with(UNKNOWN)
    }
}

fn definitions(templates: &Templates) -> Result<toml::Table> {
    let mut table = toml::Table::try_from(templates).map_err(|e| Error::serialize("templates", e))?;
    table.remove("offer");
    Ok(table)
}

impl Project {
    /// Keep an explicit choice even when the chapter moves to a book
    /// where that template isn't offered for new chapters.
    pub fn assign_template(&mut self, kind: Kind, id: &Slug, choice: Option<Slug>) -> Result<()> {
        if let Some(key) = &choice
            && self.manifest.templates.find(kind, key).is_none()
        {
            return Err(Error::Invalid(format!("Unknown {} template “{key}”", kind.label())));
        }
        match kind {
            Kind::Chapter => {
                let mut next = self.structure.clone();
                let section = next
                    .section_mut(id)
                    .filter(|s| s.is_chapter(self.levels()))
                    .ok_or_else(|| Error::Invalid(format!("No chapter “{id}”")))?;
                section.template = choice;
                self.apply_move(&self.structure.clone(), next)
            }
            Kind::Scene => {
                let mut meta = self.document(id).ok_or_else(|| no_document(id))?.meta().clone();
                meta.template = choice;
                self.set_document_meta(meta)?;
                self.check_templates();
                Ok(())
            }
        }
    }

    /// New chapter and New scene each ask once. Only New chapter uses
    /// the extra first-scene choice of the chapter template.
    pub fn create_chapter_with_scene(
        &mut self,
        title: &str,
        near: Option<&Slug>,
        requested: Kind,
        choice: Option<Slug>,
    ) -> Result<Slug> {
        let level = self.levels().chapter_level().id.clone();
        let is_leaf = self.levels().is_leaf(&level);
        let mut structure = self.structure.clone();
        let id = structure.add_section(&level, title, near, self.levels())?;
        let first = match requested {
            Kind::Chapter => {
                let book = structure.manuscript_of(&id, self.levels()).map(|s| &s.id);
                let first = self.template(Kind::Chapter, book, choice.as_ref()).first_scene.clone();
                structure.section_mut(&id).expect("just added").template = choice;
                first
            }
            Kind::Scene => choice,
        };
        if is_leaf {
            let parent = structure.section(&id).and_then(|s| s.parent.clone());
            let pov = parent.as_ref().and_then(|p| self.initial_pov(p, first.as_ref()));
            let document_id = self.create_unplaced_document(title, "", |meta| {
                meta.template = first;
                meta.pov = pov;
            })?;
            if let Some(section) = structure.section_mut(&id) {
                section.scenes.push(document_id.clone());
            }
            self.set_structure(structure)?;
            return Ok(document_id);
        }
        self.set_structure(structure)?;
        self.create_scene_from_template(&id, 0, first)
    }

    pub fn create_scene_from_template(&mut self, chapter: &Slug, index: usize, choice: Option<Slug>) -> Result<Slug> {
        self.create_scene_from_template_titled(chapter, index, crate::scene::UNTITLED, choice)
    }

    pub fn create_scene_from_template_titled(
        &mut self,
        chapter: &Slug,
        index: usize,
        title: &str,
        choice: Option<Slug>,
    ) -> Result<Slug> {
        let pov = self.initial_pov(chapter, choice.as_ref());
        self.insert_document_with(chapter, index, title, "", |meta| {
            meta.template = choice;
            meta.pov = pov;
        })
    }

    pub fn initial_pov(&self, chapter: &Slug, choice: Option<&Slug>) -> Option<Slug> {
        let book = self.manuscript_of(chapter).map(|s| &s.id);
        self.template(Kind::Scene, book, choice).pov.clone()
    }

    /// A shared definition and the list offered in the selected scope
    /// change together, including on the first upgrade to format 7.
    pub fn save_template(
        &mut self,
        kind: Kind,
        definition: Option<Template>,
        book: Option<&Slug>,
        offered: Vec<Slug>,
    ) -> Result<()> {
        let mut next = self.manifest.clone();
        if let Some(t) = definition {
            let list = next.templates.list_mut(kind);
            if list.iter().any(|other| other.id != t.id && other.name.eq_ignore_ascii_case(&t.name)) {
                return Err(Error::Invalid("Choose a distinct template name".into()));
            }
            if let Some(old) = list.iter_mut().find(|other| other.id == t.id) {
                *old = t;
            } else {
                list.push(t);
            }
        }
        let offer = if let Some(book) = book {
            self.book_section(Some(book))?;
            &mut next.manuscript.books.entry(book.clone()).or_default().templates
        } else {
            &mut next.templates.offer
        };
        *offer.ids_mut(kind) = offered;
        self.write_templates(&next, None)
    }

    /// Include inherited uses of a default and the first scene of future
    /// chapters in the preview. Unplaced scenes can have a choice too.
    pub fn template_uses(&self, kind: Kind, id: &Slug) -> Vec<String> {
        match kind {
            Kind::Chapter => {
                self.chapters().filter(|s| self.chapter_template(s).id == *id).map(|s| s.title.clone()).collect()
            }
            Kind::Scene => self
                .documents()
                .filter(|(key, scene)| {
                    let book = self.document_manuscript(key).map(|s| &s.id);
                    self.template(kind, book, scene.meta().template.as_ref()).id == *id
                })
                .map(|(_, scene)| scene.meta().title.clone())
                .chain(
                    self.manifest
                        .templates
                        .chapters
                        .iter()
                        .filter(|t| t.first_scene.as_ref() == Some(id))
                        .map(|t| format!("{} (first scene)", t.name)),
                )
                .collect(),
        }
    }

    pub fn replace_template(&mut self, kind: Kind, old: &Slug, new: &Slug) -> Result<()> {
        let mut next = self.manifest.clone();
        let templates = &mut next.templates;
        let list = templates.list_mut(kind);
        if old == new || !list.iter().any(|t| &t.id == new) {
            return Err(Error::Invalid("Choose a replacement template".into()));
        }
        // If all definitions are offered in order, the replacement also
        // takes the outgoing default's place at the head of the list.
        if list.first().is_some_and(|t| &t.id == old)
            && let Some(pos) = list.iter().position(|t| &t.id == new)
        {
            list.swap(0, pos);
        }
        list.retain(|t| &t.id != old);
        templates.offer.replace(kind, old, new);
        for settings in next.manuscript.books.values_mut() {
            settings.templates.replace(kind, old, new);
        }
        if kind == Kind::Scene {
            for chapter in &mut templates.chapters {
                if chapter.first_scene.as_ref() == Some(old) {
                    chapter.first_scene = Some(new.clone());
                }
            }
        }
        self.write_templates(&next, Some((kind, old, new)))
    }

    fn write_templates(&mut self, next: &super::Manifest, replace: Option<(Kind, &Slug, &Slug)>) -> Result<()> {
        next.templates.validate()?;
        let (text, disk) = self.read_current_manifest()?;
        let path = self.root.join(MANIFEST_FILE);
        if disk.templates != self.manifest.templates || disk.manuscript != self.manifest.manuscript {
            return Err(Error::ChangedOnDisk(path));
        }
        let before = definitions(&disk.templates)?;
        let after = definitions(&next.templates)?;
        let edited = edit::section(&text, "templates", &before, &after).map_err(Error::Invalid)?;
        let mut edited =
            edit::set_key(&edited, "format", Some(&i64::from(disk.format.max(TEMPLATE_FORMAT)).into())).map_err(Error::Invalid)?;
        self.edit_offers(&mut edited, None, &next.templates.offer)?;
        for (book, settings) in &next.manuscript.books {
            self.edit_offers(&mut edited, Some(book), &settings.templates)?;
        }
        let mut structure = self.structure.clone();
        let mut originals = Vec::new();
        match replace {
            Some((Kind::Chapter, old, new)) => {
                for section in &mut structure.sections {
                    if section.template.as_ref() == Some(old) {
                        section.template = Some(new.clone());
                    }
                }
            }
            Some((Kind::Scene, old, new)) => {
                for (key, scene) in self.documents() {
                    if scene.meta().template.as_ref() == Some(old) {
                        self.check_unchanged_on_disk(key)?;
                        originals.push(scene.meta().clone());
                    }
                }
                for (i, original) in originals.iter().enumerate() {
                    let mut updated = original.clone();
                    updated.template = Some(new.clone());
                    if let Err(error) = self.set_document_meta(updated) {
                        for previous in originals.iter().take(i) {
                            self.set_document_meta(previous.clone())?;
                        }
                        return Err(error);
                    }
                }
            }
            None => {}
        }
        let result = if structure != self.structure {
            self.write_structure_and_manifest(&structure, &text, &edited)
        } else {
            check_file_unchanged(&path, &text).and_then(|()| self.write_manifest_text(&edited))
        };
        if result.is_err() {
            for meta in originals {
                self.set_document_meta(meta)?;
            }
        }
        result
    }

    /// Edit only the changed lists so sibling keys and comments survive.
    fn edit_offers(&self, text: &mut String, book: Option<&Slug>, next: &Offers) -> Result<()> {
        for (kind, key) in [(Kind::Chapter, "chapters"), (Kind::Scene, "scenes")] {
            let ids = next.ids(kind);
            if self.template_offer(kind, book) == ids {
                continue;
            }
            let path = match book {
                None => format!("templates.offer.{key}"),
                Some(id) => format!("manuscript.books.{id}.templates.{key}"),
            };
            let value = toml::Value::try_from(ids).map_err(|e| Error::serialize("templates", e))?;
            *text = edit::set_key(text, &path, (!ids.is_empty()).then_some(&value)).map_err(Error::Invalid)?;
        }
        Ok(())
    }

    pub(super) fn check_templates(&mut self) {
        self.problems.retain(|p| !p.is_template_warning());
        let templates = &self.manifest.templates;
        let mut warnings = Vec::new();
        let mut check = |kind, id: &Slug, path, name: &str| {
            if templates.find(kind, id).is_none() {
                let message = format!("{UNKNOWN}“{id}” for {name}. Using the {} default.", kind.label());
                warnings.push(Problem { path, message });
            }
        };
        for section in &self.structure.sections {
            if let Some(id) = &section.template {
                check(Kind::Chapter, id, self.root.join(STRUCTURE_FILE), &section.title);
            }
        }
        for (key, scene) in self.documents() {
            if let Some(id) = &scene.meta().template {
                check(Kind::Scene, id, self.document_path(key), &scene.meta().title);
            }
        }
        for t in &templates.chapters {
            if let Some(id) = &t.first_scene {
                check(Kind::Scene, id, self.root.join(MANIFEST_FILE), &t.name);
            }
        }
        let offers =
            std::iter::once(&templates.offer).chain(self.manifest.manuscript.books.values().map(|b| &b.templates));
        for offer in offers {
            for kind in [Kind::Chapter, Kind::Scene] {
                for id in offer.ids(kind) {
                    check(kind, id, self.root.join(MANIFEST_FILE), "the offered choices");
                }
            }
        }
        self.problems.extend(warnings);
    }
}
