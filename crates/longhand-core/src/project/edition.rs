//! Per-book print editions. Decode only when using the layout editor, so
//! builds without PDF and older readers preserve even future edition formats.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::{MANIFEST_FILE, Manifest, check_file_unchanged};
use crate::manuscript::{FitMode, SpineMode, SpreadSpine};
use crate::{Error, Project, Result, Slug, draft, media};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edition {
    pub version: u32,
    pub name: String,
    /// Paper, margins, binding allowance and chapter sink in inches.
    pub width: f64,
    pub height: f64,
    pub facing: bool,
    pub inside: f64,
    pub outside: f64,
    pub top: f64,
    pub bottom: f64,
    pub gutter: f64,
    #[serde(default)]
    pub bleed: f64,
    #[serde(default)]
    pub spread_spine: SpineMode,
    pub font: String,
    pub points: f64,
    /// Typst's gap between lines, in em.
    pub leading: f64,
    pub recto: bool,
    pub sink: f64,
    pub drop_cap: bool,
    pub indent_first: bool,
    pub prevent_widows: bool,
    pub prevent_orphans: bool,
    /// Empty strings suppress the corresponding running head.
    pub verso_head: String,
    pub recto_head: String,
    pub folios: Folios,
    pub restart: Restart,
    pub front: Vec<Matter>,
    pub back: Vec<Matter>,
    #[serde(default)]
    pub styles: BTreeMap<String, PrintStyle>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Folios {
    Center,
    Outside,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Restart {
    Continuous,
    Body,
    Chapter,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Matter {
    Title,
    Contents,
    Blank,
    Text {
        title: String,
        body: String,
    },
    Plate {
        path: String,
        #[serde(default)]
        alt: String,
        #[serde(default)]
        caption: String,
        #[serde(default)]
        fit: FitMode,
        #[serde(default)]
        bleed: bool,
    },
    Spread {
        path: String,
        #[serde(default)]
        alt: String,
        #[serde(default)]
        caption: String,
        #[serde(default)]
        spine: SpreadSpine,
        #[serde(default)]
        fit: FitMode,
        #[serde(default)]
        bleed: bool,
    },
}

/// The empty mapping follows the draft. A reset starts with the edition
/// typography before applying any overrides. Direct formatting still wins.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintStyle {
    pub reset: bool,
    pub font: String,
    pub size: String,
}

impl Default for Edition {
    fn default() -> Self {
        Self {
            version: 1,
            name: "Paperback".into(),
            width: 5.5,
            height: 8.5,
            facing: true,
            inside: 0.8,
            outside: 0.6,
            top: 0.8,
            bottom: 0.75,
            gutter: 0.,
            bleed: 0.,
            spread_spine: SpineMode::Continuous,
            font: "Libertinus Serif".into(),
            points: 11.,
            leading: 0.62,
            recto: true,
            sink: 1.4,
            drop_cap: false,
            indent_first: false,
            prevent_widows: true,
            prevent_orphans: true,
            verso_head: "{byline}".into(),
            recto_head: "{title}".into(),
            folios: Folios::Center,
            restart: Restart::Continuous,
            front: vec![Matter::Title],
            back: vec![],
            styles: BTreeMap::new(),
        }
    }
}

impl Edition {
    pub fn validate(&self) -> Result<()> {
        if self.version != 1 {
            return Err(Error::Invalid(format!("Unsupported print edition version {}.", self.version)));
        }
        if self.name.trim().is_empty() {
            return Err(Error::Invalid("Name the edition.".into()));
        }
        if !(3.0..=24.).contains(&self.width) || !(4.0..=24.).contains(&self.height) {
            return Err(Error::Invalid("Use a width of 3–24 in and a height of 4–24 in.".into()));
        }
        if [self.inside, self.outside, self.top, self.bottom].iter().any(|n| !(0.25..=24.).contains(n))
            || !(0.0..=24.).contains(&self.gutter)
            || !(0.0..=24.).contains(&self.sink)
            || self.width - self.inside - self.outside - self.gutter < 1.5
            || self.height - self.top - self.bottom - self.sink < 2.
        {
            return Err(Error::Invalid(
                "Use margins of at least ¼ in and nonnegative gutter and title space. Leave at least 1½ × 2 in for text.".into(),
            ));
        }
        if !(0.0..=0.5).contains(&self.bleed) {
            return Err(Error::Invalid("Use a bleed of 0–0.5 in.".into()));
        }
        for item in self.front.iter().chain(&self.back) {
            if let Matter::Plate { path, .. } | Matter::Spread { path, .. } = item
                && !media::valid_path(path)
            {
                return Err(Error::Invalid(format!("Use a valid media/ image path for “{path}”.")));
            }
        }
        if !(6.0..=36.).contains(&self.points) || !(0.0..=3.).contains(&self.leading) {
            return Err(Error::Invalid("Use a body size of 6–36 pt and leading of 0–3 em.".into()));
        }
        if self.font.trim().is_empty() || self.font.len() > 128 || self.font.contains(char::is_control) {
            return Err(Error::Invalid("Enter a body font family.".into()));
        }
        for (id, style) in &self.styles {
            if !draft::valid("style", id)
                || (!style.font.is_empty() && !draft::valid("font", &style.font))
                || (!style.size.is_empty() && !draft::valid("size", &style.size))
            {
                return Err(Error::Invalid(format!("Check the font and size (6–144 pt) for style “{id}”.")));
            }
        }
        Ok(())
    }

    /// Whether saving this edition requires manifest format 12.
    pub fn needs_image_format(&self) -> bool {
        self.bleed > 0.0
            || self.spread_spine != SpineMode::Continuous
            || self
                .front
                .iter()
                .chain(&self.back)
                .any(|item| matches!(item, Matter::Plate { .. } | Matter::Spread { .. }))
    }

    pub fn print_styles(&self, draft: &draft::Styles) -> draft::Styles {
        let mut styles = draft.clone();
        for (id, mapping) in &self.styles {
            let Some(style) = styles.get_mut(id) else { continue };
            if mapping.reset {
                style.properties = draft::Properties::default();
            }
            for (key, value) in [("font", &mapping.font), ("size", &mapping.size)] {
                if !value.is_empty() {
                    style.properties.set(key, value);
                }
            }
        }
        styles
    }
}

fn editions(manifest: &Manifest, book: Option<&Slug>) -> Result<BTreeMap<Slug, Edition>> {
    let extra = match book {
        None => Some(&manifest.extra),
        Some(id) => manifest.manuscript.books.get(id).map(|b| &b.extra),
    };
    let Some(value) = extra.and_then(|t| t.get("editions")) else { return Ok(BTreeMap::new()) };
    let entries: BTreeMap<Slug, Edition> = value
        .clone()
        .try_into()
        .map_err(|e| Error::Invalid(format!("Check print editions in {MANIFEST_FILE}. {e}")))?;
    for edition in entries.values() {
        edition.validate()?;
    }
    Ok(entries)
}

impl Project {
    pub fn editions(&self, book: Option<&Slug>) -> Result<BTreeMap<Slug, Edition>> {
        self.book_section(book)?;
        editions(&self.manifest, book)
    }

    /// Patch just this edition. Check the original the writer opened as
    /// well as the latest disk copy, even after a folder watcher refresh.
    pub fn save_edition(
        &mut self,
        book: Option<&Slug>,
        original: Option<(&Slug, &Edition)>,
        edition: &Edition,
    ) -> Result<Slug> {
        edition.validate()?;
        self.book_section(book)?;
        let path = self.root().join(MANIFEST_FILE);
        let (text, disk) = self.read_current_manifest()?;
        let entries = editions(&disk, book)?;
        if disk.manuscript.levels != self.manifest.manuscript.levels
            || original.is_some_and(|(id, old)| entries.get(id) != Some(old))
        {
            return Err(Error::ChangedOnDisk(path));
        }
        let key = match original {
            Some((id, _)) => id.clone(),
            None => {
                let base = Slug::from_title(&edition.name).unwrap_or_else(|| Slug::new("edition").expect("valid slug"));
                Slug::unique(base, |id| entries.contains_key(id))
            }
        };
        if entries.iter().any(|(id, e)| *id != key && e.name.trim().eq_ignore_ascii_case(edition.name.trim())) {
            return Err(Error::Invalid("Choose a different name for this edition.".into()));
        }
        let prefix = book.map(|id| format!("manuscript.books.{id}.")).unwrap_or_default();
        let table = |e: &Edition| toml::Table::try_from(e).map_err(|e| Error::serialize("print edition", e));
        let before = entries.get(&key).map(table).transpose()?.unwrap_or_default();
        let mut edited =
            crate::manifest::edit::section(&text, &format!("{prefix}editions.{key}"), &before, &table(edition)?)
                .map_err(|e| Error::parse(&path, e))?;
        if edition.needs_image_format() && disk.format < crate::manifest::IMAGE_FORMAT {
            let v = toml::Value::Integer(i64::from(crate::manifest::IMAGE_FORMAT));
            edited = crate::manifest::set_key(&edited, "format", Some(&v))
                .map_err(|e| Error::parse(&path, e))?;
        }
        check_file_unchanged(&path, &text)?;
        self.write_manifest_text(&edited)?;
        Ok(key)
    }
}

#[cfg(test)]
mod tests;
