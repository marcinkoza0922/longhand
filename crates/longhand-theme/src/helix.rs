//! Helix themes to Longhand themes.
//!
//! A Helix theme maps scopes (`ui.background`, `ui.selection`, `comment`,
//! `diagnostic.error`, …) to styles, with colors given as hex or as names
//! from its `[palette]`, and may `inherits` another theme. Longhand takes its
//! base tokens from the UI scopes, its ANSI-like colors from the palette's
//! color names or from the syntax scopes that conventionally carry them, and
//! sets a few GPUI Kit colors directly (popups, links).

use toml::{Table, Value};

use crate::{Collection, Color, Colors, Mode, Theme, name_from_file_stem};

/// How deep `inherits` may go.
const MAX_INHERITS: usize = 8;

/// The 16 named terminal colors Helix accepts, with xterm's values. Themes
/// that use them look as they would in a default xterm.
const ANSI_NAMES: &[(&str, Color)] = &[
    ("black", Color::rgb(0x00, 0x00, 0x00)),
    ("red", Color::rgb(0xcd, 0x00, 0x00)),
    ("green", Color::rgb(0x00, 0xcd, 0x00)),
    ("yellow", Color::rgb(0xcd, 0xcd, 0x00)),
    ("blue", Color::rgb(0x00, 0x00, 0xee)),
    ("magenta", Color::rgb(0xcd, 0x00, 0xcd)),
    ("cyan", Color::rgb(0x00, 0xcd, 0xcd)),
    ("gray", Color::rgb(0x7f, 0x7f, 0x7f)),
    ("light-red", Color::rgb(0xff, 0x00, 0x00)),
    ("light-green", Color::rgb(0x00, 0xff, 0x00)),
    ("light-yellow", Color::rgb(0xff, 0xff, 0x00)),
    ("light-blue", Color::rgb(0x5c, 0x5c, 0xff)),
    ("light-magenta", Color::rgb(0xff, 0x00, 0xff)),
    ("light-cyan", Color::rgb(0x00, 0xff, 0xff)),
    ("light-gray", Color::rgb(0xe5, 0xe5, 0xe5)),
    ("white", Color::rgb(0xff, 0xff, 0xff)),
];

/// A Helix theme file with its `inherits` chain merged in.
pub struct HelixTheme {
    scopes: Table,
    palette: Table,
}

#[derive(Debug, Default, Clone, Copy)]
struct Style {
    fg: Option<Color>,
    bg: Option<Color>,
    underline: Option<Color>,
}

impl HelixTheme {
    /// Parse `text`, merging the themes it `inherits` from, which `load`
    /// returns by name.
    pub fn load(text: &str, load: &dyn Fn(&str) -> Option<String>) -> Result<Self, String> {
        let table = resolve(text, load, 0)?;
        let mut scopes = table;
        let palette = match scopes.remove("palette") {
            Some(Value::Table(palette)) => palette,
            Some(_) => return Err("`palette` isn't a table".into()),
            None => Table::new(),
        };
        Ok(Self { scopes, palette })
    }

    fn color(&self, name: &str) -> Option<Color> {
        if let Some(color) = Color::parse(name) {
            return Some(color);
        }
        if let Some(Value::String(value)) = self.palette.get(name) {
            return Color::parse(value).or_else(|| ansi(value));
        }
        ansi(name)
    }

    fn style(&self, scope: &str) -> Style {
        let color = |v: Option<&Value>| v.and_then(Value::as_str).and_then(|n| self.color(n));
        match self.scopes.get(scope) {
            Some(Value::String(fg)) => Style { fg: self.color(fg), ..Style::default() },
            Some(Value::Table(t)) => Style {
                fg: color(t.get("fg")),
                bg: color(t.get("bg")),
                underline: color(t.get("underline").and_then(|u| u.get("color"))),
            },
            _ => Style::default(),
        }
    }

    fn fg(&self, scopes: &[&str]) -> Option<Color> {
        scopes.iter().find_map(|s| self.style(s).fg)
    }

    fn bg(&self, scopes: &[&str]) -> Option<Color> {
        scopes.iter().find_map(|s| self.style(s).bg)
    }

    /// A palette color by hue name: `blue`, else `blue1`, `bright_blue`,
    /// `blue-500`… (the one that reads best on `background`).
    fn hue(&self, names: &[&str], background: Color) -> Option<Color> {
        for name in names {
            if let Some(Value::String(v)) = self.palette.get(*name)
                && let Some(c) = Color::parse(v)
            {
                return Some(c);
            }
        }
        let mut best: Option<Color> = None;
        for (key, value) in &self.palette {
            let key = key.to_lowercase();
            let words: Vec<&str> = key.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| !w.is_empty()).collect();
            // `blue1`, `bright_blue`, `blue_dark`: the hue is one of its words.
            if !names.iter().any(|n| words.contains(n)) || words.iter().any(|w| ["bg", "background"].contains(w)) {
                continue;
            }
            let Some(c) = value.as_str().and_then(Color::parse) else { continue };
            if best.is_none_or(|b| c.contrast(background) > b.contrast(background)) {
                best = Some(c);
            }
        }
        best
    }

    /// The Longhand theme. `name` is the display name; the caller sets the
    /// author, license and source.
    pub fn to_theme(&self, name: &str) -> Result<Theme, String> {
        let background = self
            .bg(&["ui.background"])
            .ok_or("no background color (`ui.background`): the theme shows the terminal's own")?
            .with_alpha(1.);
        let foreground = self
            .fg(&["ui.text", "ui.background", "variable"])
            .or_else(|| self.hue(&["foreground", "fg", "text"], background))
            .ok_or("no text color (`ui.text`)")?
            .over(background);
        if foreground.contrast(background) < 2. {
            return Err(format!("text ({foreground}) is unreadable on the background ({background})"));
        }
        let near = |c: Color, max: f32| c.contrast(background) > 1.005 && c.contrast(background) <= max;

        let mut colors = Colors::new(background, foreground);
        colors.muted = self.fg(&["ui.text.inactive", "comment", "ui.virtual.inlay-hint", "ui.linenr"]);
        colors.panel = ["ui.popup", "ui.menu", "ui.help", "ui.statusline"]
            .iter()
            .filter_map(|s| self.style(s).bg)
            .find(|c| near(*c, 1.6));
        colors.border = self.fg(&["ui.window"]).filter(|c| near(*c, 3.));
        colors.status_bar = self.bg(&["ui.statusline"]).filter(|c| near(*c, 1.8));
        colors.selection = self.bg(&["ui.selection.primary", "ui.selection"]);
        colors.cursor = self.bg(&["ui.cursor.primary", "ui.cursor"]).filter(|c| c.distance(background) > 0.05);

        let fg = |scopes: &[&str]| self.fg(scopes).filter(|c| c.chroma() > 0.03);
        let underline = |scope: &str| self.style(scope).underline;
        colors.red = self.hue(&["red"], background).or_else(|| fg(&["error", "diff.minus"]));
        colors.green = self.hue(&["green"], background).or_else(|| fg(&["diff.plus", "string"]));
        colors.yellow = self.hue(&["yellow"], background).or_else(|| fg(&["warning", "diff.delta"]));
        colors.blue = self.hue(&["blue"], background).or_else(|| fg(&["function", "info", "hint"]));
        colors.magenta = self
            .hue(&["magenta", "purple", "violet", "mauve", "pink"], background)
            .or_else(|| fg(&["keyword", "constant"]));
        colors.cyan = self.hue(&["cyan", "aqua", "teal"], background).or_else(|| fg(&["type", "info"]));
        colors.danger = fg(&["error"]).or_else(|| underline("diagnostic.error"));
        colors.warning = fg(&["warning"]).or_else(|| underline("diagnostic.warning"));
        colors.info = fg(&["info"]).or_else(|| underline("diagnostic.info"));
        colors.success = fg(&["diff.plus"]);
        colors.accent = colors.blue.or_else(|| fg(&["function", "keyword"]));

        let mut theme = Theme {
            name: name.to_owned(),
            mode: Some(if background.luminance() < foreground.luminance() { Mode::Dark } else { Mode::Light }),
            author: None,
            license: None,
            source: None,
            upstream: None,
            colors,
            overrides: Default::default(),
            semantic: Default::default(),
            document: None,
        };
        let popup = self.style("ui.popup");
        if let Some(bg) = popup.bg.filter(|c| near(*c, 1.6)) {
            theme.overrides.insert("popover.background".into(), bg);
            let text = popup.fg.unwrap_or(foreground);
            if text.contrast(bg) >= 4.5 {
                theme.overrides.insert("popover.foreground".into(), text);
            }
        }
        if let Some(link) = self.fg(&["markup.link.url"]).filter(|c| c.contrast(background) >= 3.) {
            theme.overrides.insert("link".into(), link);
        }
        Ok(theme)
    }
}

fn ansi(name: &str) -> Option<Color> {
    ANSI_NAMES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

/// Parse a theme and merge what it inherits: palettes merge entry by entry,
/// and the child's scopes replace the parent's.
fn resolve(text: &str, load: &dyn Fn(&str) -> Option<String>, depth: usize) -> Result<Table, String> {
    let mut table: Table = toml::from_str(text).map_err(|e| e.to_string())?;
    let Some(parent) = table.remove("inherits") else { return Ok(table) };
    let parent = parent.as_str().ok_or("`inherits` isn't a theme name")?.to_owned();
    if depth >= MAX_INHERITS {
        return Err(format!("`inherits` goes deeper than {MAX_INHERITS} themes"));
    }
    let parent_text = load(&parent).ok_or_else(|| format!("inherits “{parent}”, which isn't available"))?;
    let mut merged = resolve(&parent_text, load, depth + 1).map_err(|e| format!("{parent}: {e}"))?;
    for (key, value) in table {
        if let (Value::Table(child), Some(Value::Table(base))) = (&value, merged.get_mut(&key))
            && key == "palette"
        {
            base.extend(child.clone());
            continue;
        }
        merged.insert(key, value);
    }
    Ok(merged)
}

/// The header comments of a Helix theme file: its leading `#` lines.
pub fn header(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .take_while(|l| l.is_empty() || l.starts_with('#'))
        .filter(|l| l.starts_with('#'))
        .map(|l| l.trim_start_matches('#').trim())
        .collect()
}

/// The author named in a Helix theme's header (`# Author : Name <email>`),
/// without the email address.
pub fn author(text: &str) -> Option<String> {
    header(text).into_iter().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        let key = key.trim().to_lowercase();
        if !(key == "author" || key == "authors" || key == "maintainer" || key == "ported by") {
            return None;
        }
        let mut author = value.to_owned();
        while let (Some(start), Some(end)) = (author.find('<'), author.find('>')) {
            if end < start {
                break;
            }
            author.replace_range(start..=end, "");
        }
        let author = author.split_whitespace().collect::<Vec<_>>().join(" ").replace(" ,", ",");
        let author = author.trim_matches(|c: char| c == ',' || c == '(' || c == ')' || c.is_whitespace()).to_owned();
        (!author.is_empty()).then_some(author)
    })
}

/// Convert a Helix theme file. `stem` is its file name without `.toml`;
/// `load` finds the themes it inherits from.
pub fn convert(stem: &str, text: &str, load: &dyn Fn(&str) -> Option<String>) -> Result<Theme, String> {
    let helix = HelixTheme::load(text, load)?;
    let mut theme = helix.to_theme(&name_from_file_stem(stem))?;
    theme.author = author(text);
    theme.source = Some(format!("{}:{stem}", Collection::Helix.key()));
    Ok(theme)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARENT: &str = r##"
# Author : Jane Doe <jane@example.com>
"ui.background" = { bg = "bg0" }
"ui.text" = { fg = "fg1" }
"ui.selection" = { bg = "bg2" }
"ui.popup" = { bg = "bg1" }
"ui.window" = { fg = "bg3" }
"ui.statusline" = { fg = "fg1", bg = "bg1" }
"comment" = { fg = "gray", modifiers = ["italic"] }
"error" = { fg = "red1" }
"warning" = "yellow1"
"markup.link.url" = { fg = "blue1", modifiers = ["underlined"] }

[palette]
bg0 = "#282828"
bg1 = "#32302f"
bg2 = "#504945"
bg3 = "#665c54"
fg1 = "#ebdbb2"
gray = "#928374"
red1 = "#fb4934"
yellow1 = "#fabd2f"
blue1 = "#83a598"
aqua1 = "#8ec07c"
purple1 = "#d3869b"
green1 = "#b8bb26"
"##;

    fn load(name: &str) -> Option<String> {
        (name == "parent").then(|| PARENT.to_owned())
    }

    #[test]
    fn converts_the_ui_scopes() {
        let theme = convert("gruvbox_like", PARENT, &load).unwrap();
        assert_eq!(theme.name, "Gruvbox Like");
        assert_eq!(theme.source.as_deref(), Some("helix:gruvbox_like"));
        assert_eq!(theme.author.as_deref(), Some("Jane Doe"));
        assert_eq!(theme.mode, Some(Mode::Dark));
        let c = &theme.colors;
        assert_eq!(c.background.to_hex(), "#282828");
        assert_eq!(c.foreground.to_hex(), "#ebdbb2");
        assert_eq!(c.selection.unwrap().to_hex(), "#504945");
        assert_eq!(c.panel.unwrap().to_hex(), "#32302f");
        assert_eq!(c.border.unwrap().to_hex(), "#665c54");
        assert_eq!(c.muted.unwrap().to_hex(), "#928374");
        assert_eq!(c.danger.unwrap().to_hex(), "#fb4934");
        assert_eq!(c.warning.unwrap().to_hex(), "#fabd2f");
        // Hues from the palette's names.
        assert_eq!(c.red.unwrap().to_hex(), "#fb4934");
        assert_eq!(c.blue.unwrap().to_hex(), "#83a598");
        assert_eq!(c.cyan.unwrap().to_hex(), "#8ec07c", "aqua is cyan");
        assert_eq!(c.magenta.unwrap().to_hex(), "#d3869b", "purple is magenta");
        assert_eq!(c.accent, c.blue);
        assert_eq!(theme.overrides["popover.background"].to_hex(), "#32302f");
        assert_eq!(theme.overrides["link"].to_hex(), "#83a598");
    }

    #[test]
    fn inherits_merges_palettes_and_scopes() {
        let child = "inherits = \"parent\"\n\"ui.text\" = \"fg0\"\n[palette]\nbg0 = \"#1d2021\"\nfg0 = \"#fbf1c7\"\n";
        let theme = convert("child", child, &load).unwrap();
        assert_eq!(theme.colors.background.to_hex(), "#1d2021", "palette entry replaced");
        assert_eq!(theme.colors.foreground.to_hex(), "#fbf1c7", "scope replaced");
        assert_eq!(theme.colors.selection.unwrap().to_hex(), "#504945", "parent's scope kept");
        assert_eq!(theme.author, None, "the author is the child file's");
        let missing = convert("orphan", "inherits = \"nowhere\"\n", &load).unwrap_err();
        assert!(missing.contains("nowhere"), "{missing}");
        let looping = convert("loop", "inherits = \"loop\"\n", &|_| Some("inherits = \"loop\"\n".into())).unwrap_err();
        assert!(looping.contains("deeper"), "{looping}");
    }

    #[test]
    fn a_theme_without_a_background_is_refused() {
        let err = convert("term16", "\"ui.background\" = { }\n\"ui.text\" = \"white\"\n", &load).unwrap_err();
        assert!(err.contains("terminal"), "{err}");
    }

    #[test]
    fn named_terminal_colors_work() {
        let theme =
            convert("t", "\"ui.background\" = { bg = \"black\" }\n\"ui.text\" = \"light-gray\"\n", &load).unwrap();
        assert_eq!(theme.colors.background.to_hex(), "#000000");
        assert_eq!(theme.colors.foreground.to_hex(), "#e5e5e5");
    }

    #[test]
    fn light_themes_are_light() {
        let text = "\"ui.background\" = { bg = \"#fdf6e3\" }\n\"ui.text\" = \"#586e75\"\n";
        assert_eq!(convert("solarized_light", text, &load).unwrap().mode, Some(Mode::Light));
    }

    #[test]
    fn authors() {
        assert_eq!(author("# Author : Jakub <k@x.com>\n\"a\" = \"b\"\n").as_deref(), Some("Jakub"));
        assert_eq!(author("# Author: Name1 <a@b>, Name2 <c@d>\n").as_deref(), Some("Name1, Name2"));
        assert_eq!(author("# A theme\n\n# Maintainer: Someone\n").as_deref(), Some("Someone"));
        assert_eq!(author("\"ui.text\" = \"x\"\n# Author: Late\n"), None, "only the header");
    }
}
