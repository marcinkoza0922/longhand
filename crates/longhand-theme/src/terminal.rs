//! kitty and Ghostty themes to Longhand themes.
//!
//! Both are terminal palettes: background, foreground, cursor,
//! selection and the 16 ANSI colors. Longhand derives its UI from them
//! (`docs/design/ui/themes.md`): panels by darkening the background, borders
//! and muted text by mixing it toward the foreground ([`crate::derive`]); the accent is the
//! ANSI blue, or the cursor color if it's a distinct color; the selection
//! is the palette's own, or the background mixed toward the accent; info,
//! success, warning and danger are the ANSI blue, green, yellow and red.

use crate::{Collection, Color, Colors, Mode, Theme, name_from_file_stem};

/// A terminal palette.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Palette {
    pub background: Option<Color>,
    pub foreground: Option<Color>,
    pub cursor: Option<Color>,
    pub selection_background: Option<Color>,
    /// `color0` … `color15`.
    pub ansi: [Option<Color>; 16],
    /// kitty's `url_color`.
    pub url: Option<Color>,
}

/// What a kitty or Ghostty theme file says about itself in its header.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Metadata {
    pub name: Option<String>,
    pub author: Option<String>,
    pub license: Option<String>,
    pub upstream: Option<String>,
}

/// The cursor counts as the accent if it is this colorful (OKLCH chroma)…
const ACCENT_MIN_CHROMA: f32 = 0.06;
/// … and this far from the text color (OKLab distance).
const ACCENT_MIN_DISTANCE: f32 = 0.1;

/// Parse a kitty theme (`.conf`): `key value` lines and `## key: value`
/// metadata comments.
pub fn parse_kitty(text: &str) -> Result<(Palette, Metadata), String> {
    let mut palette = Palette::default();
    let mut meta = Metadata::default();
    for line in text.lines() {
        let line = line.trim();
        if let Some(comment) = line.strip_prefix("##") {
            if let Some((key, value)) = comment.split_once(':') {
                let value = value.trim().to_owned();
                match key.trim().to_lowercase().as_str() {
                    "name" => meta.name = Some(value),
                    "author" => meta.author = Some(value),
                    // `lincense` occurs upstream.
                    "license" | "lincense" => meta.license = Some(value),
                    "upstream" => meta.upstream = Some(value),
                    _ => {}
                }
            }
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
        set(&mut palette, key, value, "kitty")?;
    }
    check(&palette)?;
    Ok((palette, meta))
}

/// Parse a Ghostty theme: `key = value` lines, `palette = N=#rrggbb`.
pub fn parse_ghostty(text: &str) -> Result<Palette, String> {
    let mut palette = Palette::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim(), value.trim());
        if key == "palette" {
            let (index, color) =
                value.split_once('=').ok_or_else(|| format!("“{line}”: expected palette = N=#rrggbb"))?;
            let index: usize = index.trim().parse().map_err(|_| format!("“{line}”: not a palette index"))?;
            if let Some(slot) = palette.ansi.get_mut(index) {
                *slot = Some(ghostty_color(color.trim()).ok_or_else(|| format!("“{line}”: not a color"))?);
            }
            continue;
        }
        let key = match key {
            "cursor-color" => "cursor",
            "selection-background" => "selection_background",
            other => other,
        };
        set(&mut palette, key, value, "ghostty")?;
    }
    check(&palette)?;
    Ok(palette)
}

/// Ghostty takes hex with or without `#`, and X11 color names.
fn ghostty_color(value: &str) -> Option<Color> {
    Color::parse(value).or_else(|| Color::parse_hex(value)).or_else(|| x11(value))
}

fn set(palette: &mut Palette, key: &str, value: &str, format: &str) -> Result<(), String> {
    let slot = match key {
        "background" => &mut palette.background,
        "foreground" => &mut palette.foreground,
        "cursor" => &mut palette.cursor,
        "selection_background" => &mut palette.selection_background,
        "url_color" => &mut palette.url,
        _ => {
            let index = key.strip_prefix("color").and_then(|n| n.parse::<usize>().ok());
            match index.and_then(|n| palette.ansi.get_mut(n)) {
                Some(slot) => slot,
                None => return Ok(()),
            }
        }
    };
    // `none`: kitty's "use the cell's own color".
    if value == "none" {
        return Ok(());
    }
    let color = if format == "ghostty" { ghostty_color(value) } else { Color::parse(value).or_else(|| x11(value)) };
    *slot = Some(color.ok_or_else(|| format!("{key}: “{value}” is not a color"))?);
    Ok(())
}

fn check(palette: &Palette) -> Result<(), String> {
    match (palette.background, palette.foreground) {
        (Some(_), Some(_)) => Ok(()),
        (None, _) => Err("no background color".into()),
        (_, None) => Err("no foreground color".into()),
    }
}

/// The few X11 color names terminal themes use.
fn x11(name: &str) -> Option<Color> {
    let color = match name.to_lowercase().as_str() {
        "black" => Color::rgb(0, 0, 0),
        "white" => Color::rgb(255, 255, 255),
        "red" => Color::rgb(255, 0, 0),
        "green" => Color::rgb(0, 255, 0),
        "blue" => Color::rgb(0, 0, 255),
        "yellow" => Color::rgb(255, 255, 0),
        "cyan" => Color::rgb(0, 255, 255),
        "magenta" => Color::rgb(255, 0, 255),
        "gray" | "grey" => Color::rgb(190, 190, 190),
        _ => return None,
    };
    Some(color)
}

impl Palette {
    /// The Longhand theme for this palette.
    pub fn to_theme(&self, name: &str) -> Result<Theme, String> {
        let background = self.background.ok_or("no background color")?.with_alpha(1.);
        let foreground = self.foreground.ok_or("no foreground color")?.over(background);
        if foreground.contrast(background) < 2. {
            return Err(format!("text ({foreground}) is unreadable on the background ({background})"));
        }
        let mut colors = Colors::new(background, foreground);
        [
            _,
            colors.red,
            colors.green,
            colors.yellow,
            colors.blue,
            colors.magenta,
            colors.cyan,
            _,
            _,
            colors.bright_red,
            colors.bright_green,
            colors.bright_yellow,
            colors.bright_blue,
            colors.bright_magenta,
            colors.bright_cyan,
            _,
        ] = self.ansi;
        colors.cursor = self.cursor;
        colors.accent = self
            .cursor
            .filter(|c| c.chroma() >= ACCENT_MIN_CHROMA && c.distance(foreground) >= ACCENT_MIN_DISTANCE)
            .or(colors.blue);
        colors.selection = self.selection_background;
        (colors.info, colors.success, colors.warning, colors.danger) =
            (colors.blue, colors.green, colors.yellow, colors.red);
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
        if let Some(url) = self.url.filter(|c| c.contrast(background) >= 3.) {
            theme.overrides.insert("link".into(), url);
        }
        Ok(theme)
    }
}

/// Convert a kitty theme. `stem` is its file name without `.conf`; the name
/// is the file's `## name`, or made from the file name as kitty does.
pub fn convert_kitty(stem: &str, text: &str) -> Result<(Theme, Metadata), String> {
    let (palette, meta) = parse_kitty(text)?;
    let name = meta.name.clone().unwrap_or_else(|| name_from_file_stem(stem));
    let mut theme = palette.to_theme(&name)?;
    theme.author = meta.author.clone();
    theme.upstream = meta.upstream.clone();
    theme.source = Some(format!("{}:{stem}", Collection::Kitty.key()));
    Ok((theme, meta))
}

/// Convert a Ghostty theme; its file name is its name.
pub fn convert_ghostty(file_name: &str, text: &str) -> Result<Theme, String> {
    let mut theme = parse_ghostty(text)?.to_theme(file_name)?;
    theme.source = Some(format!("{}:{file_name}", Collection::Ghostty.key()));
    Ok(theme)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRACULA_KITTY: &str = "# vim:ft=kitty
## name: Dracula
## author: Keegan Carruthers-Smith
## license: MIT
## upstream: https://raw.githubusercontent.com/dracula/kitty/master/dracula.conf

foreground            #f8f8f2
background            #282a36
selection_foreground  #ffffff
selection_background  #44475a
url_color #8be9fd
cursor #f8f8f2
color0  #21222c
color1  #ff5555
color2  #50fa7b
color3  #f1fa8c
color4  #bd93f9
color5  #ff79c6
color6  #8be9fd
color7  #f8f8f2
color9  #ff6e6e
color12 #d6acff
active_tab_background #282a36
";

    const DRACULA_GHOSTTY: &str = "palette = 0=#21222c
palette = 1=#ff5555
palette = 2=#50fa7b
palette = 3=#f1fa8c
palette = 4=#bd93f9
palette = 5=#ff79c6
palette = 6=#8be9fd
palette = 7=#f8f8f2
palette = 12=#d6acff
background = #282a36
foreground = f8f8f2
cursor-color = #ff79c6
cursor-text = #282a36
selection-background = #44475a
selection-foreground = #ffffff
";

    #[test]
    fn kitty_palettes_and_metadata() {
        let (theme, meta) = convert_kitty("Dracula", DRACULA_KITTY).unwrap();
        assert_eq!(meta.license.as_deref(), Some("MIT"));
        assert_eq!(theme.name, "Dracula");
        assert_eq!(theme.author.as_deref(), Some("Keegan Carruthers-Smith"));
        assert_eq!(theme.source.as_deref(), Some("kitty:Dracula"));
        assert_eq!(theme.mode, Some(Mode::Dark));
        let c = &theme.colors;
        assert_eq!(c.red.unwrap().to_hex(), "#ff5555");
        assert_eq!(c.bright_red.unwrap().to_hex(), "#ff6e6e");
        assert_eq!(c.bright_blue.unwrap().to_hex(), "#d6acff");
        assert_eq!(c.bright_green, None);
        assert_eq!(c.selection.unwrap().to_hex(), "#44475a");
        // The cursor is the text color, so the accent is the ANSI blue.
        assert_eq!(c.accent.unwrap().to_hex(), "#bd93f9");
        assert_eq!((c.info, c.success, c.warning, c.danger), (c.blue, c.green, c.yellow, c.red));
        assert_eq!(theme.overrides["link"].to_hex(), "#8be9fd");
    }

    #[test]
    fn kitty_names_come_from_the_file_when_unnamed() {
        let text = "background #000000\nforeground #ffffff\n";
        assert_eq!(convert_kitty("Belafonte_Day", text).unwrap().0.name, "Belafonte Day");
        assert!(convert_kitty("x", "foreground #ffffff\n").unwrap_err().contains("background"));
        assert!(
            convert_kitty("x", "background #000\nforeground #ffffff\ncolor1 nonsense\n")
                .unwrap_err()
                .contains("color1")
        );
    }

    #[test]
    fn ghostty_palettes() {
        let theme = convert_ghostty("Dracula", DRACULA_GHOSTTY).unwrap();
        assert_eq!(theme.source.as_deref(), Some("ghostty:Dracula"));
        let c = &theme.colors;
        assert_eq!(c.foreground.to_hex(), "#f8f8f2", "hex without #");
        assert_eq!(c.magenta.unwrap().to_hex(), "#ff79c6");
        // A colorful cursor, distinct from the text, is the accent.
        assert_eq!(c.accent.unwrap().to_hex(), "#ff79c6");
        assert_eq!(c.cursor.unwrap().to_hex(), "#ff79c6");
        assert!(parse_ghostty("palette = 1\n").unwrap_err().contains("palette"));
    }

    #[test]
    fn light_palettes_are_light() {
        let p = parse_ghostty("background = #fdf6e3\nforeground = #657b83\n").unwrap();
        assert_eq!(p.to_theme("Solarized Light").unwrap().mode, Some(Mode::Light));
    }

    #[test]
    fn unreadable_palettes_are_refused() {
        let p = parse_ghostty("background = #101010\nforeground = #141414\n").unwrap();
        assert!(p.to_theme("Mono").unwrap_err().contains("unreadable"));
    }
}
