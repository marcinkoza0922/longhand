//! Project color palette and the built-in choices.

use crate::{Error, Result, Slug};
use serde::{Deserialize, Serialize};

/// Legacy RGB choices used to seed project palettes before adaptive colors.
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

/// Permanent wire identities. The picker can reorder these without renumbering
/// stored attributes. Each slot has separate print ink and fill on white.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot(usize);

impl Slot {
    pub const ALL: [Self; 8] = [
        Self(0),
        Self(1),
        Self(2),
        Self(3),
        Self(4),
        Self(5),
        Self(6),
        Self(7),
    ];
    pub const GOLD: Self = Self(4);
    pub const SKY: Self = Self(6);

    pub fn parse(value: &str) -> Option<Self> {
        let [digit] = value.strip_prefix("palette-")?.as_bytes() else {
            return None;
        };
        let index = usize::from(digit.checked_sub(b'0')?);
        (index < Self::ALL.len()).then_some(Self(index))
    }

    pub fn index(self) -> usize {
        self.0
    }

    pub fn key(self) -> &'static str {
        [
            "palette-0",
            "palette-1",
            "palette-2",
            "palette-3",
            "palette-4",
            "palette-5",
            "palette-6",
            "palette-7",
        ]
        .get(self.0)
        .expect("only the eight slots can be constructed")
    }

    pub fn name(self) -> &'static str {
        SWATCHES.get(self.0).expect("each slot has a name").0
    }

    pub fn print(self, background: bool) -> &'static str {
        let values = if background {
            [
                "#B6C6F4", "#E79196", "#D9B9FA", "#B5DB98", "#FFDF75", "#86D9B2", "#93CEFF",
                "#FFA6BD",
            ]
        } else {
            [
                "#244989", "#933354", "#7846A8", "#386B23", "#885900", "#006C58", "#00668B",
                "#B22454",
            ]
        };
        values.get(self.0).expect("each slot has print colors")
    }
}

/// A stable, named opaque RGB color.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteColor {
    pub id: Slug,
    pub name: String,
    pub hex: String,
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// Saved project colors. Keep the legacy palette switch for older readers.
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
    pub fn label<'a>(&'a self, hex: &'a str) -> &'a str {
        if let Some(slot) = Slot::parse(hex) {
            return slot.name();
        }
        if let Some(row) = self.colors.iter().find(|r| r.hex.eq_ignore_ascii_case(hex)) {
            return &row.name;
        }
        hex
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
