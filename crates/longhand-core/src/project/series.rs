//! A manuscript role on an item or its legacy level establishes a book.
//! Membership follows ancestry. The project and all story data remain shared.

use uuid::Uuid;

#[cfg(test)]
mod tests;

use crate::levels::BookSettings;
use crate::manifest::{Goals, MANIFEST_FILE};
use crate::structure::{Section, SectionRole, Structure};
use crate::{Error, Project, Result, Slug};

impl Project {
    pub fn manuscripts(&self) -> impl Iterator<Item = &Section> {
        let levels = self.levels();
        self.structure.sections.iter().filter(|s| s.is_manuscript(levels))
    }

    /// The implicit single novel is also a boundary when offering children.
    /// Once manuscripts are explicit, plain top-level folders can host them.
    pub fn root_role(&self) -> SectionRole {
        if self.manuscripts().next().is_some() {
            SectionRole::Plain
        } else {
            SectionRole::Manuscript
        }
    }

    pub fn parent_role(&self, parent: Option<&Slug>) -> SectionRole {
        let role = self.structure.enclosing_role(parent, self.levels());
        if role == SectionRole::Plain { self.root_role() } else { role }
    }

    pub fn manuscript(&self, id: &Slug) -> Option<&Section> {
        self.manuscripts().find(|s| &s.id == id)
    }

    /// The book containing a section, including the book itself.
    pub fn manuscript_of(&self, section: &Slug) -> Option<&Section> {
        self.structure.manuscript_of(section, self.levels())
    }

    pub fn document_manuscript(&self, scene: &Slug) -> Option<&Section> {
        self.manuscript_of(&self.structure.section_of(scene)?.id)
    }

    /// Resolve a section scope. Only a project with an implicit manuscript
    /// can omit the section ID.
    pub fn book_section(&self, id: Option<&Slug>) -> Result<Option<&Section>> {
        match id {
            Some(id) => self
                .structure
                .section(id)
                .map(Some)
                .ok_or_else(|| Error::Invalid(format!("there is no section “{id}” in this project"))),
            None if self.manuscripts().next().is_none() => Ok(None),
            None => Err(Error::Invalid("choose a manuscript in this series first".into())),
        }
    }

    pub fn check_book_boundaries(&self) -> Result<()> {
        if let Some(mistake) = self.structure.mistakes(self.levels()).first() {
            let title = self.structure.section(&mistake.section).map_or("", |s| s.title.as_str());
            return Err(Error::Invalid(format!("Check “{title}” in Project before exporting. {}", mistake.message)));
        }
        Ok(())
    }

    pub fn book_settings(&self, id: Option<&Slug>) -> Option<&BookSettings> {
        self.manifest.manuscript.books.get(id?)
    }

    pub fn book_cover(&self, id: Option<&Slug>) -> Option<&str> {
        self.book_settings(id)
            .and_then(|b| b.cover.as_deref())
            .or(self.manifest.export.cover.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn book_goals(&self, id: Option<&Slug>) -> Goals {
        let mut goals = self.manifest.goals.clone();
        if let Some(book) = self.book_settings(id) {
            let own = &book.goals;
            goals.words = own.words.or(goals.words);
            goals.deadline = own.deadline.clone().or(goals.deadline);
            goals.daily = own.daily.or(goals.daily);
            goals.session = own.session.or(goals.session);
        }
        goals
    }

    pub fn effective_stage(&self, book: Option<&Slug>) -> crate::levels::Stage {
        self.explicit_stage(book).unwrap_or_default()
    }

    pub(crate) fn explicit_stage(&self, book: Option<&Slug>) -> Option<crate::levels::Stage> {
        self.book_settings(book).and_then(|b| b.stage).or(self.manifest.manuscript.stage)
    }

    pub fn effective_style(&self, book: Option<&Slug>) -> crate::manifest::StyleSettings {
        let base = &self.manifest.manuscript.style;
        match self.book_settings(book) {
            Some(own) => base.overlay(&own.style),
            None => base.clone(),
        }
    }

    pub fn effective_agent(&self, book: Option<&Slug>) -> crate::manifest::AgentSettings {
        let base = &self.manifest.manuscript.agent;
        match self.book_settings(book) {
            Some(own) => base.overlay(&own.agent),
            None => base.clone(),
        }
    }

    pub fn manuscript_style_for_document(&self, scene: &Slug) -> crate::manifest::StyleSettings {
        let book = self.document_manuscript(scene).map(|s| &s.id);
        self.effective_style(book)
    }

    pub fn manuscript_agent_for_document(&self, scene: &Slug) -> crate::manifest::AgentSettings {
        let book = self.document_manuscript(scene).map(|s| &s.id);
        self.effective_agent(book)
    }

    pub(crate) fn publication_uuid(&self) -> Uuid {
        Uuid::new_v5(&self.manifest.id, b"longhand:publication")
    }

    pub(crate) fn book_uuid(&self, id: &Slug) -> Uuid {
        if let Some(uuid) = self.book_settings(Some(id)).and_then(|b| b.epub_id) {
            return uuid;
        }
        // An old slug can be reused after a refactor. Its previous book
        // retains the first UUID, so give the new work a different one.
        let mut uuid = Uuid::new_v5(&self.manifest.id, id.as_str().as_bytes());
        while self.manifest.manuscript.books.values().any(|b| b.epub_id == Some(uuid)) {
            uuid = Uuid::new_v5(&uuid, id.as_str().as_bytes());
        }
        uuid
    }

    /// Add a manuscript or ordinary folder at the root. If the original
    /// work is implicit, group its existing items under a manuscript
    /// folder first, retaining its EPUB ID (docs/spec/project.md#project-017).
    pub fn add_top_level(&mut self, role: SectionRole, title: &str) -> Result<Slug> {
        if !matches!(role, SectionRole::Manuscript | SectionRole::Plain) {
            return Err(Error::Invalid("Choose a manuscript or folder.".into()));
        }
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("Enter a title.".into()));
        }
        if self.manuscripts().next().is_some() {
            return self.create_folder(role, title, None);
        }

        let (text, disk) = self.read_current_manifest()?;
        if disk.manuscript != self.manifest.manuscript || disk.title != self.manifest.title {
            return Err(Error::ChangedOnDisk(self.root().join(MANIFEST_FILE)));
        }
        let mut next = self.structure.clone();
        let first = next.append_folder(SectionRole::Manuscript, self.title(), None);
        for item in &mut next.sections {
            if item.id != first && item.parent.is_none() {
                item.parent = Some(first.clone());
            }
        }
        // Appending also arranges parents before their children.
        let id = next.append_folder(role, title, None);
        if let Some(mistake) = next.mistakes(self.levels()).first() {
            return Err(Error::Invalid(mistake.message.clone()));
        }
        // The original title keeps its EPUB identity across the change.
        let key = format!("manuscript.books.{first}.epub_id");
        let edited = crate::manifest::edit::set_key(&text, &key, Some(&self.publication_uuid().to_string().into()))
            .map_err(Error::Invalid)?;
        self.write_structure_and_manifest(&next, &text, &edited)?;
        Ok(id)
    }

    /// Wrap the current top-level structure in a new Manuscript level named
    /// `"Manuscript"` with one manuscript section titled `title`.
    pub fn convert_to_series(&mut self, title: &str) -> Result<Slug> {
        use crate::structure::schema::LevelChange;
        let roots: Vec<Slug> = self.levels().children(None).into_iter().map(|l| l.id.clone()).collect();
        self.change_levels(&LevelChange::Add { parent: None, name: "Manuscript".into() })?;
        let ms = Slug::new("manuscript").expect("valid slug");
        for root in roots {
            self.change_levels(&LevelChange::Move {
                level: root,
                parent: Some(ms.clone()),
                at: None,
            })?;
        }
        self.change_levels(&LevelChange::Manuscript { level: ms.clone(), on: true })?;
        let first = self.manuscripts().next().map(|s| s.id.clone());
        let book_id = if let Some(first) = first {
            self.rename_section(&first, title)?;
            let desired = Slug::from_title(title).unwrap_or_else(|| first.clone());
            if desired != first && self.structure.section(&desired).is_none() {
                self.change_section_id(&first, &desired)?;
                desired
            } else {
                first
            }
        } else {
            self.create_section(&ms, title, None)?
        };
        Ok(book_id)
    }

    /// Change or remove the book key in the same operation as the section.
    pub(super) fn move_book_settings(&mut self, id: &Slug, new: Option<&Slug>, structure: &Structure) -> Result<()> {
        use toml_edit::{DocumentMut, Item};

        let (text, disk) = self.read_current_manifest()?;
        let path = self.root().join(MANIFEST_FILE);
        if disk.manuscript != self.manifest.manuscript {
            return Err(Error::ChangedOnDisk(path));
        }
        let mut doc: DocumentMut = text.parse().map_err(|e| Error::parse(&path, e))?;
        let books = doc
            .get_mut("manuscript")
            .and_then(Item::as_table_like_mut)
            .and_then(|m| m.entry("books").or_insert(toml_edit::table()).as_table_like_mut())
            .ok_or_else(|| Error::Invalid("manuscript.books must be a table".into()))?;
        let mut book = books.remove(id.as_str()).unwrap_or_else(toml_edit::table);
        let Some(new) = new else {
            return self.write_structure_and_manifest(structure, &text, &doc.to_string());
        };
        if books.contains_key(new.as_str()) {
            return Err(Error::Invalid(format!("manuscript settings already exist for {new}")));
        }
        let table = book.as_table_like_mut().ok_or_else(|| Error::Invalid("expected a manuscript table".into()))?;
        table.entry("epub_id").or_insert(toml_edit::value(self.book_uuid(id).to_string()));
        books.insert(new.as_str(), book);
        self.write_structure_and_manifest(structure, &text, &doc.to_string())
    }
}

impl Structure {
    pub fn manuscript_of(&self, id: &Slug, levels: &crate::levels::Levels) -> Option<&Section> {
        if !levels.has_manuscripts() && !self.has_roles() {
            return None;
        }
        let section = self.section(id)?;
        if section.is_manuscript(levels) {
            return Some(section);
        }
        self.ancestors(id).into_iter().find(|s| s.is_manuscript(levels))
    }
}
