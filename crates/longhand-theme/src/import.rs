//! Importing a theme file the writer chose: Helix (`.toml`), kitty
//! (`.conf`), Ghostty, or a Longhand theme. The format is detected from the
//! text, not the file name.

use std::path::Path;

use toml::{Table, Value};

use crate::{Theme, helix, terminal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Longhand,
    Helix,
    Kitty,
    Ghostty,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Format::Longhand => "Longhand",
            Format::Helix => "Helix",
            Format::Kitty => "kitty",
            Format::Ghostty => "Ghostty",
        }
    }
}

/// What kind of theme `text` is, if any.
pub fn detect(text: &str) -> Option<Format> {
    if let Ok(table) = toml::from_str::<Table>(text) {
        if matches!(table.get("colors"), Some(Value::Table(_))) && table.contains_key("name") {
            return Some(Format::Longhand);
        }
        if matches!(table.get("palette"), Some(Value::Table(_)))
            || table.contains_key("inherits")
            || table.keys().any(|k| k.starts_with("ui."))
        {
            return Some(Format::Helix);
        }
    }
    let lines = || text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    let key_of = |line: &str, sep: char| line.split(sep).next().unwrap_or("").trim().to_owned();
    let terminal_key = |k: &str| {
        matches!(k, "background" | "foreground" | "palette" | "cursor-color" | "selection-background")
            || k.strip_prefix("color").is_some_and(|n| n.parse::<u8>().is_ok())
    };
    if lines().any(|l| l.contains('=') && terminal_key(&key_of(l, '='))) {
        return Some(Format::Ghostty);
    }
    if lines().any(|l| !l.contains('=') && terminal_key(&key_of(l, ' '))) {
        return Some(Format::Kitty);
    }
    None
}

/// Convert the theme file at `path`, whose text is `text`. `load_helix`
/// finds the Helix themes it may inherit from. The result is the writer's:
/// it has no `source`.
pub fn convert(
    path: &Path,
    text: &str,
    load_helix: &dyn Fn(&str) -> Option<String>,
) -> Result<(Theme, Format), String> {
    let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "theme".into());
    let stem = match file_name.rsplit_once('.') {
        Some((stem, "toml" | "conf" | "txt")) => stem.to_owned(),
        _ => file_name.clone(),
    };
    let format = detect(text).ok_or("not a Helix, kitty, Ghostty or Longhand theme")?;
    let mut theme = match format {
        Format::Longhand => Theme::parse(text)?,
        Format::Helix => helix::convert(&stem, text, load_helix)?,
        Format::Kitty => {
            let (mut theme, meta) = terminal::convert_kitty(&stem, text)?;
            theme.license = meta.license.as_deref().map(crate::license::normalize);
            theme
        }
        Format::Ghostty => terminal::convert_ghostty(&stem, text)?,
    };
    if format != Format::Longhand {
        theme.source = None;
    }
    Ok((theme, format))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELIX: &str =
        "\"ui.background\" = { bg = \"bg\" }\n\"ui.text\" = \"fg\"\n[palette]\nbg = \"#101418\"\nfg = \"#d0d4d8\"\n";
    const KITTY: &str = "## name: Night Sky\n## license: MIT\nbackground #101418\nforeground #d0d4d8\ncolor4 #5080f0\n";
    const GHOSTTY: &str = "palette = 4=#5080f0\nbackground = #101418\nforeground = #d0d4d8\n";

    #[test]
    fn detects_formats() {
        assert_eq!(detect(HELIX), Some(Format::Helix));
        assert_eq!(detect("inherits = \"gruvbox\"\n"), Some(Format::Helix));
        assert_eq!(detect(KITTY), Some(Format::Kitty));
        assert_eq!(detect(GHOSTTY), Some(Format::Ghostty));
        assert_eq!(detect(crate::LONGHAND_DARK), Some(Format::Longhand));
        assert_eq!(detect("Hello, world\n"), None);
        assert_eq!(detect("[section]\nkey = 1\n"), None);
    }

    #[test]
    fn converts_each_format() {
        let none = |_: &str| None;
        let (theme, format) = convert(Path::new("/x/night_sky.toml"), HELIX, &none).unwrap();
        assert_eq!((format, theme.name.as_str(), theme.source.as_deref()), (Format::Helix, "Night Sky", None));
        let (theme, format) = convert(Path::new("/x/whatever.conf"), KITTY, &none).unwrap();
        assert_eq!((format, theme.name.as_str(), theme.license.as_deref()), (Format::Kitty, "Night Sky", Some("MIT")));
        let (theme, format) = convert(Path::new("/x/Night Sky"), GHOSTTY, &none).unwrap();
        assert_eq!((format, theme.name.as_str()), (Format::Ghostty, "Night Sky"));
        assert_eq!(theme.colors.blue.unwrap().to_hex(), "#5080f0");
        let (theme, format) = convert(Path::new("/x/dark.toml"), crate::LONGHAND_DARK, &none).unwrap();
        assert_eq!((format, theme.name.as_str()), (Format::Longhand, crate::LONGHAND_DARK_NAME));
        assert!(convert(Path::new("/x/notes.txt"), "Hello\n", &none).unwrap_err().contains("not a Helix"));
    }

    #[test]
    fn helix_imports_inherit_through_the_loader() {
        let child = "inherits = \"base\"\n[palette]\nbg = \"#000000\"\n";
        let (theme, _) = convert(Path::new("mine.toml"), child, &|n| (n == "base").then(|| HELIX.to_owned())).unwrap();
        assert_eq!(theme.colors.background.to_hex(), "#000000");
        assert_eq!(theme.colors.foreground.to_hex(), "#d0d4d8");
    }
}
