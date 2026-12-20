//! Named chapter and scene templates. Definitions are shared, the first
//! available template is the default for that manuscript.

use serde::{Deserialize, Serialize};

use crate::{Error, Project, Result, Slug, structure::Section};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Chapter,
    Scene,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Chapter => "chapter",
            Self::Scene => "scene",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Heading {
    #[default]
    Title,
    Number,
    Both,
    Custom,
    Hidden,
}

/// How to print a chapter's position and suggest its initial binder title.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NumberStyle {
    #[default]
    Decimal,
    Roman,
}

impl NumberStyle {
    fn is_decimal(&self) -> bool {
        *self == Self::Decimal
    }

    pub fn format(self, number: usize) -> String {
        match self {
            Self::Decimal => number.to_string(),
            Self::Roman => crate::text::roman(number).unwrap_or_else(|| number.to_string()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Template {
    pub id: Slug,
    pub name: String,
    /// None inherits, an empty string requests blank space.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker: Option<String>,
    #[serde(skip_serializing_if = "is_title")]
    pub heading: Heading,
    #[serde(skip_serializing_if = "NumberStyle::is_decimal")]
    pub number_style: NumberStyle,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub custom: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_scene: Option<Slug>,
    /// Only used when making a scene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pov: Option<Slug>,
}

fn is_title(heading: &Heading) -> bool {
    *heading == Heading::Title
}

impl Default for Template {
    fn default() -> Self {
        Self {
            id: Slug::new("default").expect("valid slug"),
            name: "Default".into(),
            marker: None,
            heading: Heading::Title,
            number_style: NumberStyle::Decimal,
            custom: String::new(),
            style: None,
            first_scene: None,
            pov: None,
        }
    }
}

impl Template {
    pub fn chapter_title(&self, level: &str, number: usize) -> String {
        format!("{level} {}", self.number_style.format(number))
    }

    /// Expand just the fields in the pattern. A title or name containing
    /// another field is literal text, including in Typst and Markdown.
    pub fn heading_text(&self, number: usize, title: &str, pov: &str) -> String {
        match self.heading {
            Heading::Title => title.to_owned(),
            Heading::Number => self.number_style.format(number),
            Heading::Both => format!("{}\n{title}", self.number_style.format(number)),
            Heading::Hidden => String::new(),
            Heading::Custom => {
                let number = self.number_style.format(number);
                let mut out = String::new();
                let mut rest = self.custom.as_str();
                while let Some((prefix, tail)) = rest.split_once('{') {
                    out.push_str(prefix);
                    if let Some(end) = tail.strip_prefix("number}") {
                        out.push_str(&number);
                        rest = end;
                    } else if let Some(end) = tail.strip_prefix("title}") {
                        out.push_str(title);
                        rest = end;
                    } else if let Some(end) = tail.strip_prefix("pov}") {
                        out.push_str(pov);
                        rest = end;
                    } else {
                        out.push('{');
                        rest = tail;
                    }
                }
                out.push_str(rest);
                out
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offers {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chapters: Vec<Slug>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<Slug>,
}

impl Offers {
    pub fn is_empty(&self) -> bool {
        self.chapters.is_empty() && self.scenes.is_empty()
    }

    pub fn ids(&self, kind: Kind) -> &[Slug] {
        match kind {
            Kind::Chapter => &self.chapters,
            Kind::Scene => &self.scenes,
        }
    }

    pub fn ids_mut(&mut self, kind: Kind) -> &mut Vec<Slug> {
        match kind {
            Kind::Chapter => &mut self.chapters,
            Kind::Scene => &mut self.scenes,
        }
    }

    pub fn replace(&mut self, kind: Kind, old: &Slug, new: &Slug) {
        let ids = self.ids_mut(kind);
        if let Some(index) = ids.iter().position(|id| id == old) {
            ids.remove(index);
            if !ids.iter().take(index).any(|id| id == new) {
                ids.retain(|id| id != new);
                ids.insert(index, new.clone());
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Templates {
    pub chapters: Vec<Template>,
    pub scenes: Vec<Template>,
    #[serde(skip_serializing_if = "Offers::is_empty")]
    pub offer: Offers,
}

impl Default for Templates {
    fn default() -> Self {
        Self { chapters: vec![Template::default()], scenes: vec![Template::default()], offer: Offers::default() }
    }
}

impl Templates {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn list(&self, kind: Kind) -> &[Template] {
        match kind {
            Kind::Chapter => &self.chapters,
            Kind::Scene => &self.scenes,
        }
    }

    pub fn list_mut(&mut self, kind: Kind) -> &mut Vec<Template> {
        match kind {
            Kind::Chapter => &mut self.chapters,
            Kind::Scene => &mut self.scenes,
        }
    }

    pub fn find(&self, kind: Kind, id: &Slug) -> Option<&Template> {
        self.list(kind).iter().find(|t| &t.id == id)
    }

    pub fn validate(&self) -> Result<()> {
        for list in [&self.chapters, &self.scenes] {
            let mut seen = std::collections::HashSet::new();
            if list.is_empty() || list.iter().any(|t| t.name.trim().is_empty() || !seen.insert(&t.id)) {
                return Err(Error::Invalid("Each kind needs at least one named template and unique IDs".into()));
            }
        }
        Ok(())
    }

    /// Missing or stale lists inherit. Never forget an unknown ID on disk.
    pub fn choices(&self, kind: Kind, book: Option<&Offers>) -> Vec<&Template> {
        for offer in book.into_iter().chain([&self.offer]) {
            let mut choices = Vec::new();
            for id in offer.ids(kind) {
                if let Some(t) = self.find(kind, id)
                    && !choices.contains(&t)
                {
                    choices.push(t);
                }
            }
            if !choices.is_empty() {
                return choices;
            }
        }
        self.list(kind).iter().collect()
    }
}

impl Project {
    /// The list as stored at this scope, before inheritance or filtering.
    /// Settings must keep unknown IDs when editing the other choices.
    pub fn template_offer(&self, kind: Kind, book: Option<&Slug>) -> &[Slug] {
        match book {
            None => self.manifest.templates.offer.ids(kind),
            Some(_) => self.book_settings(book).map_or(&[], |s| s.templates.ids(kind)),
        }
    }

    /// Make an editable copy, expanding inherited choices on the first edit.
    pub fn editable_offer(&self, kind: Kind, book: Option<&Slug>) -> Vec<Slug> {
        let mut ids = self.template_offer(kind, book).to_vec();
        if !ids.iter().any(|id| self.manifest.templates.find(kind, id).is_some()) {
            ids.extend(self.templates(kind, book).into_iter().map(|t| t.id.clone()));
        }
        ids
    }

    pub fn templates(&self, kind: Kind, book: Option<&Slug>) -> Vec<&Template> {
        self.manifest.templates.choices(kind, self.book_settings(book).map(|b| &b.templates))
    }

    pub fn template(&self, kind: Kind, book: Option<&Slug>, explicit: Option<&Slug>) -> &Template {
        explicit
            .and_then(|id| self.manifest.templates.find(kind, id))
            .or_else(|| self.templates(kind, book).into_iter().next())
            .expect("validated templates have a default for each kind")
    }

    pub fn chapter_template(&self, section: &Section) -> &Template {
        self.template(Kind::Chapter, self.manuscript_of(&section.id).map(|b| &b.id), section.template.as_ref())
    }

    pub fn pov_name(&self, pov: Option<&Slug>) -> &str {
        pov.map_or("", |id| {
            self.entity(id).map_or_else(
                || if id.as_str() == crate::scene::NARRATOR_ID { crate::scene::NARRATOR_NAME } else { "" },
                |e| e.meta().name.as_str(),
            )
        })
    }

    pub fn project_marker(&self) -> &str {
        self.manifest.export.scene_break.as_deref().unwrap_or("* * *")
    }
}
