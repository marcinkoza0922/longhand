//! Project color palette and the built-in choices.

use crate::{Error, Result, Slug};
use serde::{Deserialize, Serialize};

/// Built-in colors in display order.
pub const SWATCHES: &[(&str, &str)] = &[
    ("Ink", "#244989"),
    ("Wine", "#933354"),
    ("Violet", "#7846A8"),
    ("Forest", "#17775C"),
    ("Gold", "#FFDF75"),
    ("Mint", "#86D9B2"),
    ("Sky", "#93CEFF"),
    ("Rose", "#FFA6BD"),
];

/// A stable, named opaque RGB color.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteColor {
    pub id: Slug,
    pub name: String,
    pub hex: String,
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// Saved project colors; an inactive list can be restored later.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorPalette {
    pub use_project: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<PaletteColor>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl ColorPalette {
    pub fn active(&self) -> Vec<PaletteColor> {
        if self.use_project { self.colors.clone() } else { Self::defaults() }
    }

    pub fn label<'a>(&'a self, hex: &'a str) -> &'a str {
        if self.use_project && let Some(row) = self.colors.iter().find(|r| r.hex.eq_ignore_ascii_case(hex)) {
            return &row.name;
        }
        SWATCHES.iter().find(|(_, value)| value.eq_ignore_ascii_case(hex)).map_or(hex, |(name, _)| *name)
    }

    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }

    /// Copy the built-in choices into editable rows.
    pub fn defaults() -> Vec<PaletteColor> {
        SWATCHES
            .iter()
            .map(|(name, hex)| PaletteColor {
                id: Slug::from_title(name).expect("built-in color names have slugs"),
                name: (*name).to_owned(),
                hex: (*hex).to_owned(),
                extra: toml::Table::new(),
            })
            .collect()
    }

    /// Generate a stable identifier for a new row.
    pub fn new_id(&self, name: &str) -> Slug {
        let base = Slug::from_title(name)
            .unwrap_or_else(|| Slug::from_title("color").expect("color is a slug"));
        Slug::unique(base, |id| self.colors.iter().any(|color| &color.id == id))
    }

    pub fn validate(&self) -> Result<()> {
        if self.use_project && self.colors.is_empty() {
            return Err(Error::Invalid(
                "color_palette.use_project requires colors".into(),
            ));
        }
        for (index, color) in self.colors.iter().enumerate() {
            let invalid = |key| {
                Error::Invalid(format!(
                    "color_palette.colors row {}: invalid or duplicate {key}",
                    index + 1
                ))
            };
            if self.colors.iter().take(index).any(|c| c.id == color.id) {
                return Err(invalid("id"));
            }
            if color.name.is_empty()
                || color.name.trim() != color.name
                || color.name.contains(['\n', '\r'])
                || self
                    .colors
                    .iter()
                    .take(index)
                    .any(|c| c.name.to_lowercase() == color.name.to_lowercase())
            {
                return Err(invalid("name"));
            }
            if color.hex.len() != 7
                || !color.hex.starts_with('#')
                || !color.hex.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
                || self
                    .colors
                    .iter()
                    .take(index)
                    .any(|c| c.hex.eq_ignore_ascii_case(&color.hex))
            {
                return Err(invalid("hex"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_active_and_inactive_rows() {
        let mut palette = ColorPalette {
            use_project: true,
            colors: ColorPalette::defaults(),
            extra: toml::Table::new(),
        };
        assert!(palette.validate().is_ok());
        palette.colors.push(palette.colors.first().unwrap().clone());
        palette.use_project = false;
        assert!(palette.validate().is_err());
        palette.colors.clear();
        palette.use_project = true;
        assert!(palette.validate().is_err());
    }
}
