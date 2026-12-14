//! Stable, human-readable identifiers.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Error;

const MAX_LEN: usize = 80;

/// A stable identifier such as `mara-voss` or `dockside`.
///
/// Slugs are lowercase ASCII letters and digits separated by single hyphens.
/// They double as file stems, so they are safe on every filesystem.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Slug(String);

impl Slug {
    pub fn new(s: impl Into<String>) -> Result<Self, Error> {
        let s = s.into();
        if is_valid(&s) { Ok(Self(s)) } else { Err(Error::InvalidSlug(s)) }
    }

    /// Derive a slug from a human title: "The Arrival!" becomes `the-arrival`.
    /// Returns `None` if the title has no usable characters.
    pub fn from_title(title: &str) -> Option<Self> {
        let mut out = String::new();
        for c in title.chars() {
            let c = fold_char(c);
            match c {
                Some(c) if c.is_ascii_alphanumeric() => {
                    if out.len() >= MAX_LEN {
                        break;
                    }
                    out.push(c.to_ascii_lowercase());
                }
                // Apostrophes join rather than split: "Mara's" -> "maras".
                _ if matches!(c, Some('\'' | '’')) => {}
                _ => {
                    if !out.is_empty() && !out.ends_with('-') {
                        out.push('-');
                    }
                }
            }
        }
        while out.ends_with('-') {
            out.pop();
        }
        (!out.is_empty()).then_some(Self(out))
    }

    /// Return `base` if `taken` rejects it, else `base-2`, `base-3`, …
    pub fn unique(base: Slug, taken: impl Fn(&Slug) -> bool) -> Slug {
        if !taken(&base) {
            return base;
        }
        (2..)
            .map(|n| Slug(format!("{}-{n}", base.0)))
            .find(|s| !taken(s))
            .expect("unbounded search")
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_LEN + 8
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Map common Latin letters with diacritics to ASCII so titles like
/// "Café Noir" become `cafe-noir` rather than `caf-noir`.
fn fold_char(c: char) -> Option<char> {
    if c.is_ascii() {
        return Some(c);
    }
    let folded = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'ç' | 'Ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
        'ñ' | 'Ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'u',
        'ý' | 'ÿ' | 'Ý' => 'y',
        'ß' => 's',
        '’' => '\'',
        _ => return None,
    };
    Some(folded)
}

impl TryFrom<String> for Slug {
    type Error = Error;
    fn try_from(s: String) -> Result<Self, Error> {
        Self::new(s)
    }
}

impl From<Slug> for String {
    fn from(s: Slug) -> String {
        s.0
    }
}

impl fmt::Display for Slug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for Slug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Slug({})", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates() {
        assert!(Slug::new("mara-voss").is_ok());
        assert!(Slug::new("chapter-12").is_ok());
        for bad in ["", "Mara", "-a", "a-", "a--b", "a b", "a_b", "../x"] {
            assert!(Slug::new(bad).is_err(), "{bad:?} should be invalid");
        }
    }

    #[test]
    fn from_title() {
        let s = |t| Slug::from_title(t).map(|s| s.0);
        assert_eq!(s("The Arrival!").as_deref(), Some("the-arrival"));
        assert_eq!(s("Mara's Letter").as_deref(), Some("maras-letter"));
        assert_eq!(s("Café   Noir — Part 2").as_deref(), Some("cafe-noir-part-2"));
        assert_eq!(s("  ...  "), None);
    }

    #[test]
    fn unique() {
        let base = Slug::new("scene").unwrap();
        let taken = ["scene", "scene-2"];
        let got = Slug::unique(base, |s| taken.contains(&s.as_str()));
        assert_eq!(got.as_str(), "scene-3");
    }
}
