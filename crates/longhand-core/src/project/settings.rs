//! The writer's settings in `longhand.toml` that the app changes: language
//! (the checker and the project dictionary), goals and versioning; and the
//! whole file as Novel settings write it, one key at a time.

use super::{MANIFEST_FILE, Manifest, check_file_unchanged, read_to_string, write_atomic};
use crate::manifest::edit;
use crate::{Error, Project, Result};

impl Project {
    /// A spelling and grammar checker for this project: its `[language]`
    /// settings plus every entity name and alias. Rebuild it when those
    /// change.
    pub fn language_checker(&self) -> crate::language::Checker {
        self.language_checker_builder()()
    }

    /// Collect all canonical terms and alternate forms from every entity's
    /// `FieldKind::Lexicon` fields across the Codex.
    pub fn lexicon_terms(&self) -> Vec<String> {
        let mut terms = Vec::new();
        for entity in self.entities.values() {
            let meta = entity.meta();
            let Some(ty) = self.resolved_entity_type(&meta.kind) else {
                continue;
            };
            for def in &ty.fields {
                if def.kind != crate::entity::FieldKind::Lexicon {
                    continue;
                }
                if let Some(val) = meta.extra.get(&def.key)
                    && let Ok(entries) = crate::entity::parse_lexicon(val)
                {
                    terms.extend(crate::entity::lexicon_spell_terms(&entries).map(str::to_owned));
                }
            }
        }
        terms
    }

    /// Like [`Self::language_checker`], but returns the work of building it,
    /// to run on another thread: the first checker in a process takes a few
    /// hundred milliseconds while Harper loads its dictionary.
    pub fn language_checker_builder(
        &self,
    ) -> impl FnOnce() -> crate::language::Checker + Send + 'static {
        self.language_profile().builder(self.effective_style(None))
    }

    /// Build a checker using the effective style of the manuscript owning `scene`.
    pub fn language_checker_builder_for_document(
        &self,
        scene: &crate::Slug,
    ) -> impl FnOnce() -> crate::language::Checker + Send + 'static {
        self.language_profile()
            .builder(self.manuscript_style_for_document(scene))
    }

    pub fn language_profile(&self) -> crate::language::Profile {
        let mut names: Vec<_> = self
            .entities
            .values()
            .flat_map(|e| std::iter::once(&e.meta().name).chain(&e.meta().aliases))
            .cloned()
            .collect();
        let mut lexicon = self.lexicon_terms();
        names.sort();
        lexicon.sort();
        crate::language::Profile {
            settings: self.manifest.language.clone(),
            names,
            lexicon,
        }
    }

    /// Accept `word` as correctly spelled in this project: add it to
    /// `[language] dictionary` in `longhand.toml` (once).
    pub fn add_to_dictionary(&mut self, word: &str) -> Result<()> {
        let word = word.trim();
        if word.is_empty() || self.manifest.language.dictionary.iter().any(|w| w == word) {
            return Ok(());
        }
        let mut language = self.manifest.language.clone();
        language.dictionary.push(word.to_owned());
        self.change_section("language", |m| &m.language, &language)
    }

    /// Ignore a specific Harper diagnostic (`rule` on `text`) in this
    /// project: add it to `[language] ignored` in `longhand.toml` (once).
    pub fn ignore_diagnostic(&mut self, rule: &str, text: &str) -> Result<()> {
        let rule = rule.trim();
        if rule.is_empty() || text.is_empty() {
            return Ok(());
        }
        let entry = crate::manifest::IgnoredDiagnostic {
            rule: rule.to_owned(),
            text: text.to_owned(),
        };
        if self.manifest.language.ignored.contains(&entry) {
            return Ok(());
        }
        let mut language = self.manifest.language.clone();
        language.ignored.push(entry);
        self.change_section("language", |m| &m.language, &language)
    }

    /// Replace `[goals]` in `longhand.toml`
    /// (`docs/design/editor/writing-aids.md`) and write the manifest,
    /// if they changed.
    pub fn set_goals(&mut self, goals: crate::manifest::Goals) -> Result<()> {
        self.change_section("goals", |m| &m.goals, &goals)
    }

    /// Save a palette if it has not changed since the editor opened.
    pub fn set_color_palette(
        &mut self,
        snapshot: &crate::color_palette::ColorPalette,
        palette: crate::color_palette::ColorPalette,
    ) -> Result<()> {
        palette.validate()?;
        if &self.manifest.color_palette != snapshot {
            return Err(Error::ChangedOnDisk(self.root.join(MANIFEST_FILE)));
        }
        self.change_section_checked("color_palette", |m| &m.color_palette, &palette, true)
    }

    /// Replace `[versioning]` in `longhand.toml`
    /// (`docs/design/version-control/milestone-9.md#remotes`) and write the
    /// manifest, if it changed.
    pub fn set_versioning(&mut self, versioning: crate::manifest::Versioning) -> Result<()> {
        self.change_section("versioning", |m| &m.versioning, &versioning)
    }

    /// Start with the latest text, even if only a comment changed. Refuse
    /// to overwrite a concurrent edit to the same setting.
    pub(super) fn change_section<T: serde::Serialize + PartialEq>(
        &mut self,
        name: &str,
        section: fn(&Manifest) -> &T,
        updated: &T,
    ) -> Result<()> {
        self.change_section_checked(name, section, updated, false)
    }

    fn change_section_checked<T: serde::Serialize + PartialEq>(
        &mut self,
        name: &str,
        section: fn(&Manifest) -> &T,
        updated: &T,
        require_unchanged_section: bool,
    ) -> Result<()> {
        let current = section(&self.manifest);
        if current == updated && !require_unchanged_section {
            return Ok(());
        }
        let (text, disk) = self.read_current_manifest()?;
        let path = self.root.join(MANIFEST_FILE);
        if require_unchanged_section && section(&disk) != current {
            return Err(Error::ChangedOnDisk(path));
        }
        if current == updated {
            return Ok(());
        }
        let table = |t: &T| toml::Table::try_from(t).map_err(|e| Error::serialize("settings", e));
        let (before, after, latest) = (table(current)?, table(updated)?, table(section(&disk))?);
        for key in before.keys().chain(after.keys()) {
            if before.get(key) != after.get(key) && latest.get(key) != before.get(key) {
                return Err(Error::ChangedOnDisk(path));
            }
        }
        let edited =
            edit::section(&text, name, &before, &after).map_err(|e| Error::parse(&path, e))?;
        check_file_unchanged(&path, &text)?;
        self.write_manifest_text(&edited)
    }

    pub(super) fn read_current_manifest(&self) -> Result<(String, Manifest)> {
        let path = self.root.join(MANIFEST_FILE);
        let text = read_to_string(&path)?;
        let disk: Manifest = toml::from_str(&text).map_err(|e| Error::parse(&path, e))?;
        if disk.id != self.manifest.id || disk.format != self.manifest.format {
            return Err(Error::ChangedOnDisk(path));
        }
        disk.check_format()?;
        Ok((text, disk))
    }

    pub(super) fn ensure_draft_format(&mut self, prose: &str) -> Result<()> {
        if crate::manuscript::prose_has_images(prose) {
            self.ensure_format(crate::manifest::IMAGE_FORMAT)?;
        } else if !crate::draft::spans(prose).is_empty() {
            self.ensure_format(crate::manifest::DRAFT_FORMAT)?;
        }
        Ok(())
    }

    pub(crate) fn ensure_format(&mut self, version: u32) -> Result<()> {
        if self.manifest.format >= version {
            return Ok(());
        }
        let (text, _) = self.read_current_manifest()?;
        let path = self.root.join(MANIFEST_FILE);
        let edited = edit::set_key(&text, "format", Some(&i64::from(version).into()))
            .map_err(|e| Error::parse(&path, e))?;
        check_file_unchanged(&path, &text)?;
        self.write_manifest_text(&edited)
    }

    // Only replace known generated CSS (docs/spec/persistence.md#save-020).
    // A writer may have edited even a file marked as generated.
    pub(super) fn stylesheet_problem(&self, previous: Option<&str>) -> Option<super::Problem> {
        self.sync_stylesheet(previous).err().map(|e| super::Problem {
            path: self.root.join("manuscript/longhand.css"), message: e.to_string(),
        })
    }

    pub(super) fn sync_stylesheet(&self, previous: Option<&str>) -> Result<()> {
        let path = self.root.join("manuscript/longhand.css");
        let css = crate::scene::stylesheet(&self.manifest.styles);
        let old = crate::fsutil::read_optional(&self.root, "manuscript/longhand.css")?;
        if old.as_deref() != Some(&css) {
            if old.is_some() && old.as_deref() != previous {
                return Err(Error::Invalid(
                    "The browser stylesheet was edited outside Longhand. Move manuscript/longhand.css aside to regenerate it from project styles.".into(),
                ));
            }
            crate::fsutil::write_checked(&path, old.as_deref(), &css)?;
        }
        Ok(())
    }

    pub fn set_style(&mut self, id: &str, style: crate::draft::Style) -> Result<()> {
        self.update_style(id, Some(style))
    }

    pub fn update_style(&mut self, id: &str, style: Option<crate::draft::Style>) -> Result<()> {
        let mut styles = self.manifest.styles.clone();
        if let Some(definition) = style {
            styles.insert(id.into(), definition);
        } else {
            styles.remove(id);
        }
        if !crate::draft::validate(&styles) {
            return Err(Error::Invalid("Check the style name and formatting".into()));
        }
        self.ensure_format(crate::manifest::DRAFT_FORMAT)?;
        self.change_section("styles", |m| &m.styles, &styles)
    }

    pub fn style_uses(&self, id: &str) -> usize {
        let prose: usize = self
            .documents()
            .map(|(_, scene)| crate::draft::uses(scene.prose(), id))
            .sum();
        prose
            + self
                .manifest
                .templates
                .chapters
                .iter()
                .filter(|t| t.style.as_deref() == Some(id))
                .count()
    }

    /// Replace `longhand.toml` with `text` (Novel settings change one key
    /// with `toml_edit`, keeping the rest of the file), if it reads as a
    /// manifest of this project: the same id, a format this version knows.
    /// Nothing is written otherwise.
    pub fn write_manifest_text(&mut self, text: &str) -> Result<()> {
        let path = self.root.join(MANIFEST_FILE);
        let manifest: Manifest = toml::from_str(text).map_err(|e| Error::parse(&path, e))?;
        manifest.check_format()?;
        super::review_format::check_version(&self.root, manifest.format)?;
        if self.manifest.format >= crate::manifest::DRAFT_FORMAT
            && manifest.format < self.manifest.format
        {
            return Err(Error::Invalid(
                "Cannot downgrade a draft with styles or templates".into(),
            ));
        }
        if manifest.id != self.manifest.id {
            return Err(Error::Invalid(format!(
                "{}: the project's id can't change",
                path.display()
            )));
        }
        write_atomic(&path, text.as_bytes())?;
        let previous = (manifest.styles != self.manifest.styles)
            .then(|| crate::scene::stylesheet(&self.manifest.styles));
        let calendar = manifest.timeline.calendar != self.manifest.timeline.calendar;
        self.replace_manifest(manifest);
        if let Some(old) = previous {
            // The manifest is already saved. A problem with the browser copy
            // must not make the editor roll back the style definition.
            let path = self.root.join("manuscript/longhand.css");
            let issue = self.stylesheet_problem(Some(&old));
            self.replace_problems(&path, issue);
        }
        if calendar {
            self.rebuild_calendars();
        }
        Ok(())
    }
}
