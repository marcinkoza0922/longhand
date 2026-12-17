//! Book boundaries come from the schema and section ancestry, never from
//! names. The project and all story data remain shared.

use uuid::Uuid;

#[cfg(test)]
mod tests;

use crate::levels::BookSettings;
use crate::manifest::{Goals, MANIFEST_FILE};
use crate::structure::{Section, Structure};
use crate::{Error, Project, Result, Slug};

impl Project {
    pub fn manuscripts(&self) -> impl Iterator<Item = &Section> {
        let levels = self.levels();
        self.structure.sections.iter().filter(|s| levels.is_manuscript(&s.level))
    }

    pub fn manuscript(&self, id: &Slug) -> Option<&Section> {
        self.manuscripts().find(|s| &s.id == id)
    }

    /// The book containing a section, including the book itself.
    pub fn manuscript_of(&self, section: &Slug) -> Option<&Section> {
        self.structure.manuscript_of(section, self.levels())
    }

    pub fn scene_manuscript(&self, scene: &Slug) -> Option<&Section> {
        if !self.levels().has_manuscripts() {
            return None;
        }
        self.manuscript_of(&self.structure.section_of(scene)?.id)
    }

    /// An explicit destination for a series, never an implicit whole-series export.
    pub fn book_section(&self, id: Option<&Slug>) -> Result<Option<&Section>> {
        match id {
            Some(id) => self
                .manuscript(id)
                .map(Some)
                .ok_or_else(|| Error::Invalid(format!("there is no manuscript “{id}” in this project"))),
            None if !self.levels().has_manuscripts() => Ok(None),
            None => Err(Error::Invalid("choose a manuscript in this series first".into())),
        }
    }

    pub fn check_book_boundaries(&self) -> Result<()> {
        if !self.levels().has_manuscripts() {
            return Ok(());
        }
        if let Some(mistake) = self.structure.mistakes(self.levels()).first() {
            let title = self.structure.section(&mistake.section).map_or("", |s| s.title.as_str());
            return Err(Error::Invalid(format!("Check “{title}” in Project before exporting. {}", mistake.message)));
        }
        if self.manuscripts().next().is_none() {
            return Err(Error::Invalid("add a manuscript to the project before exporting".into()));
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
        if !levels.has_manuscripts() {
            return None;
        }
        let section = self.section(id)?;
        if levels.is_manuscript(&section.level) {
            return Some(section);
        }
        self.ancestors(id).into_iter().find(|s| levels.is_manuscript(&s.level))
    }
}
