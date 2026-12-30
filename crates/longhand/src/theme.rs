//! Color themes in the app (`docs/design/ui/themes.md`).
//!
//! The themes are Longhand's own two, the bundled ones (converted from the
//! Helix, kitty and Ghostty snapshots by `build.rs` and embedded), and the
//! writer's own in `~/.config/longhand/themes/`, which win on a name clash.
//! `[theme]` in `config.toml` picks one by `name`, or a `light` and a `dark`
//! one that follow the system's appearance. A theme is applied by turning it
//! into a GPUI Kit theme config ([`longhand_theme::derive`]).
//!
//! "Choose theme…" ([`Themes`]) previews each theme as the selection moves;
//! Enter keeps it and saves `[theme] name`, Escape puts the previous one
//! back. "Import theme…" ([`ImportTheme`]) converts a Helix, kitty or
//! Ghostty file into the themes directory and applies it.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::component::{Theme as KitTheme, ThemeConfig as KitThemeConfig};
use gpui_kit::*;
use longhand_theme::{
    Bundled, Collection, LONGHAND_DARK, LONGHAND_DARK_NAME, LONGHAND_LIGHT, LONGHAND_LIGHT_NAME, Mode, Theme,
    bundle::shared,
};

use crate::config::{self, Config, ConfigDir};
use crate::picker::{Picker, PickerItem};

pub mod document;

mod bundled {
    include!(concat!(env!("OUT_DIR"), "/themes.rs"));
}

actions!(
    picker,
    [
        /// Choose a color theme, previewing each.
        Themes,
    ]
);

actions!(
    workspace,
    [
        /// Convert a Helix, kitty or Ghostty theme file and use it.
        ImportTheme,
    ]
);

/// The manual's "About themes" page: every bundled theme with its
/// collection, author, license and upstream, and the ones left out.
pub fn about_themes_markdown() -> &'static str {
    include_str!(concat!(env!("OUT_DIR"), "/about-themes.md"))
}

/// Every bundled theme, Longhand's own not included.
pub fn bundled() -> &'static [Bundled] {
    bundled::BUNDLED
}

/// The themes, the writer's ones loaded, and the one in use.
pub struct ThemeState {
    /// The writer's themes, with their files.
    user: Vec<(Theme, PathBuf)>,
    /// What was wrong with the writer's theme files or `[theme]`.
    problems: Vec<String>,
    /// `~/.config/longhand/themes`; `None` in tests unless set.
    dir: Option<PathBuf>,
    /// The theme in use.
    active: Theme,
    /// Its semantic palette.
    semantic: [Hsla; 8],
    /// The binder's Manuscript and Codex.
    sections: [Hsla; 2],
    /// Distinct color for Manuscript-role levels and books.
    book: Hsla,
    page: PageColors,
}

/// What GPUI Kit's theme has no key for: the desk around the sheet, and the
/// sheet's sides ([`crate::page`]). The page itself is its background.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageColors {
    pub desk: Hsla,
    pub border: Hsla,
}

impl PageColors {
    fn new(theme: &Theme) -> Self {
        let resolved = longhand_theme::derive::Resolved::new(theme);
        Self { desk: hsla(resolved.desk), border: hsla(resolved.page_border) }
    }
}

impl Global for ThemeState {}

/// A theme as the picker lists it.
#[derive(Clone)]
pub struct Listed {
    pub name: SharedString,
    pub mode: Mode,
    pub collection: Collection,
    pub author: Option<SharedString>,
}

impl Listed {
    /// What the lists say beside the name: the mode, and whether it's the
    /// writer's own. Which program a bundled theme was taken from is left to
    /// the manual's "About themes".
    pub fn detail(&self) -> String {
        match self.collection {
            Collection::User => format!("{} · {}", self.mode.label(), self.collection.label()),
            Collection::Longhand | Collection::Helix | Collection::Kitty | Collection::Ghostty => {
                self.mode.label().to_owned()
            }
        }
    }
}

/// Load the writer's themes and apply the one `config.toml` asks for.
pub fn init(config_dir: Option<&Path>, cx: &mut App) {
    let dir = config_dir.map(|d| d.join("themes"));
    let light = Theme::parse(LONGHAND_LIGHT).expect("Longhand Light");
    cx.set_global(ThemeState {
        user: Vec::new(),
        problems: Vec::new(),
        dir,
        active: light.clone(),
        semantic: palette(&light),
        sections: longhand_theme::semantic::sections(&light).map(hsla),
        book: hsla(longhand_theme::semantic::book(&light)),
        page: PageColors::new(&light),
    });
    reload(cx);
    // Always show scrollbars whenever content overflows its viewport so
    // scrollable areas are obvious without hovering or scrolling first.
    KitTheme::set_scrollbar_mode(ScrollbarMode::Always, cx);
    apply_caret_blink(cx);
}

/// Apply `[editor] caret_blink` through GPUI Component's theme so it survives
/// subsequent `KitTheme::update` / `Theme::sync_base` theme switches.
pub fn apply_caret_blink(cx: &mut App) {
    use std::time::Duration;
    let blink = cx.try_global::<Config>().map_or(config::CaretBlink::Blink, |c| c.editor.caret_blink);
    let policy = match blink {
        config::CaretBlink::Blink => gpui_base::input::CursorBlink::default(),
        config::CaretBlink::Slow => gpui_base::input::CursorBlink::blinking(Duration::from_millis(900)),
        config::CaretBlink::Steady => gpui_base::input::CursorBlink::steady(),
    };
    KitTheme::update(cx, |kit| kit.cursor_blink = policy);
}

/// Read the writer's themes again and apply the configured one.
pub fn reload(cx: &mut App) {
    let dir = cx.global::<ThemeState>().dir.clone();
    let (user, problems) = dir.as_deref().map(load_user_themes).unwrap_or_default();
    for problem in &problems {
        eprintln!("longhand: theme: {problem}");
    }
    let themes = cx.global_mut::<ThemeState>();
    themes.user = user;
    themes.problems = problems;
    let appearance = cx.window_appearance();
    apply_configured(appearance, cx);
    apply_caret_blink(cx);
}

/// Where the writer's themes are, in tests.
#[cfg(test)]
pub fn set_user_dir(dir: Option<PathBuf>, cx: &mut App) {
    cx.global_mut::<ThemeState>().dir = dir;
    reload(cx);
}

/// The problems found loading the writer's themes or applying `[theme]`, for
/// the status bar; taken, so each is shown once.
pub fn take_problems(cx: &mut App) -> Vec<String> {
    std::mem::take(&mut cx.global_mut::<ThemeState>().problems)
}

/// The `*.toml` Longhand themes in `dir`. A file that can't be read is
/// reported and skipped; one with ignored keys is reported and loaded.
pub fn load_user_themes(dir: &Path) -> (Vec<(Theme, PathBuf)>, Vec<String>) {
    let mut themes = Vec::new();
    let mut problems = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return (themes, problems) };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .collect();
    paths.sort();
    for path in paths {
        let parsed = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| Theme::parse(&text));
        match parsed {
            Ok(theme) => {
                problems.extend(theme.problems().into_iter().map(|p| format!("{}: {p}", path.display())));
                themes.push((theme, path));
            }
            Err(e) => problems.push(format!(
                "{}: not a Longhand theme, skipped (use “Import theme…” for Helix, kitty or Ghostty files): {e}",
                path.display()
            )),
        }
    }
    (themes, problems)
}

/// Every theme, as the picker lists them: Longhand's, the writer's, then
/// the bundled ones by name.
pub fn list(cx: &App) -> Vec<Listed> {
    let mut list = vec![
        Listed { name: LONGHAND_LIGHT_NAME.into(), mode: Mode::Light, collection: Collection::Longhand, author: None },
        Listed { name: LONGHAND_DARK_NAME.into(), mode: Mode::Dark, collection: Collection::Longhand, author: None },
    ];
    let user = &cx.global::<ThemeState>().user;
    for (theme, _) in user {
        list.push(Listed {
            name: theme.name.clone().into(),
            mode: theme.mode(),
            collection: Collection::User,
            author: theme.author.clone().map(Into::into),
        });
    }
    // A writer's theme hides a bundled one of the same name.
    let hidden = |name: &str| {
        user.iter().any(|(t, _)| t.name == name) || name == LONGHAND_LIGHT_NAME || name == LONGHAND_DARK_NAME
    };
    list.extend(bundled().iter().filter(|b| !hidden(b.name)).map(|b| Listed {
        name: b.name.into(),
        mode: b.mode,
        collection: b.collection,
        author: b.author.map(Into::into),
    }));
    list
}

/// The theme called `name`: the writer's first, then Longhand's and the
/// bundled ones; by exact name, else by name ignoring case and punctuation,
/// else by the name kitty or Ghostty has for it (`Gruvbox Dark`, which is
/// Helix's `Gruvbox`).
pub fn find(name: &str, cx: &App) -> Option<Theme> {
    let user = &cx.global::<ThemeState>().user;
    let builtin = || {
        [(LONGHAND_LIGHT_NAME, LONGHAND_LIGHT), (LONGHAND_DARK_NAME, LONGHAND_DARK)]
            .into_iter()
            .map(|(name, toml)| {
                (
                    name,
                    Bundled {
                        name,
                        mode: Mode::Light,
                        collection: Collection::Longhand,
                        author: None,
                        license: "",
                        upstream: None,
                        toml,
                    },
                )
            })
            .chain(bundled().iter().map(|b| (b.name, *b)))
    };
    if let Some((theme, _)) = user.iter().find(|(t, _)| t.name == name) {
        return Some(theme.clone());
    }
    if let Some((_, b)) = builtin().find(|(n, _)| *n == name) {
        return Some(b.theme());
    }
    let key = longhand_theme::normalize_name(name);
    if let Some((theme, _)) = user.iter().find(|(t, _)| longhand_theme::normalize_name(&t.name) == key) {
        return Some(theme.clone());
    }
    let by_key = |key: &str| builtin().find(|(n, _)| longhand_theme::normalize_name(n) == key).map(|(_, b)| b.theme());
    by_key(&key).or_else(|| by_key(&longhand_theme::normalize_name(shared::helix_name(name)?)))
}

/// The theme `[theme]` asks for under this appearance.
pub fn configured_name(config: &config::ThemeConfig, appearance: WindowAppearance) -> String {
    if let Some(name) = &config.name {
        return name.clone();
    }
    match appearance {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => {
            config.dark.clone().unwrap_or_else(|| LONGHAND_DARK_NAME.into())
        }
        WindowAppearance::Light | WindowAppearance::VibrantLight => {
            config.light.clone().unwrap_or_else(|| LONGHAND_LIGHT_NAME.into())
        }
    }
}

/// Apply the theme `[theme]` asks for under this appearance. An unknown
/// name is reported, and Longhand's own theme for the appearance used.
pub fn apply_configured(appearance: WindowAppearance, cx: &mut App) {
    let name = configured_name(&cx.global::<Config>().theme, appearance);
    let theme = find(&name, cx).unwrap_or_else(|| {
        let problem = format!("config.toml: [theme] “{name}” isn't a theme; using Longhand's own");
        eprintln!("longhand: {problem}");
        cx.global_mut::<ThemeState>().problems.push(problem);
        let dark = matches!(appearance, WindowAppearance::Dark | WindowAppearance::VibrantDark);
        Theme::parse(if dark { LONGHAND_DARK } else { LONGHAND_LIGHT }).expect("Longhand's themes parse")
    });
    if theme != cx.global::<ThemeState>().active || cx.global::<KitTheme>().theme_name() != theme.name.as_str() {
        apply(&theme, cx);
    } else {
        document::refresh(cx);
    }
}

/// The system's appearance changed: follow it, unless one theme is set.
pub fn appearance_changed(appearance: WindowAppearance, cx: &mut App) {
    if cx.global::<Config>().theme.name.is_none() {
        apply_configured(appearance, cx);
    }
}

/// Use `theme` now, in every window.
pub fn apply(theme: &Theme, cx: &mut App) {
    let config = kit_config(theme);
    KitTheme::update(cx, |kit| kit.apply_config(&Rc::new(config)));
    let themes = cx.global_mut::<ThemeState>();
    themes.semantic = palette(theme);
    themes.sections = longhand_theme::semantic::sections(theme).map(hsla);
    themes.book = hsla(longhand_theme::semantic::book(theme));
    themes.page = PageColors::new(theme);
    themes.active = theme.clone();
    document::refresh(cx);
    cx.refresh_windows();
}

/// The GPUI Kit theme config for a Longhand theme, through GPUI Kit's JSON
/// theme format.
pub fn kit_config(theme: &Theme) -> KitThemeConfig {
    let json = serde_json::json!({
        "name": theme.name,
        "mode": if theme.mode().is_dark() { "dark" } else { "light" },
        "colors": longhand_theme::derive::gpui_color_map(theme),
    });
    serde_json::from_value(json).expect("GPUI Kit reads its own theme format")
}

/// The theme in use.
pub fn active(cx: &App) -> &Theme {
    &cx.global::<ThemeState>().active
}

/// The theme's desk and the sides of its sheet.
pub fn page_colors(cx: &App) -> PageColors {
    cx.global::<ThemeState>().page
}

fn palette(theme: &Theme) -> [Hsla; 8] {
    longhand_theme::semantic::palette(theme).map(hsla)
}

pub(crate) fn hsla(c: longhand_theme::Color) -> Hsla {
    Rgba { r: c.r, g: c.g, b: c.b, a: c.a }.into()
}

/// A semantic palette color by slot (`thread-1` … `thread-8`), as thread
/// colors name them. An unknown slot is `thread-1`.
pub fn semantic_color(slot: &str, cx: &App) -> Hsla {
    semantic_color_at(longhand_theme::semantic::slot_index(slot).unwrap_or(0), cx)
}

/// A semantic palette color by index, 0–7 (wrapping).
pub fn semantic_color_at(index: usize, cx: &App) -> Hsla {
    let semantic = &cx.global::<ThemeState>().semantic;
    semantic.get(index % semantic.len()).copied().unwrap_or_default()
}

/// The colors of the binder's Manuscript and Codex rows.
pub fn section_colors(cx: &App) -> [Hsla; 2] {
    cx.global::<ThemeState>().sections
}

/// The distinct color for Manuscript-role levels and book sections.
pub fn manuscript_color(cx: &App) -> Hsla {
    cx.global::<ThemeState>().book
}

/// "Choose theme…": every theme, the one in use selected. Moving through the
/// list previews each; Enter keeps it and saves `[theme] name`; Escape (or
/// closing the picker) puts the one before back.
pub fn open_picker(window: &mut Window, cx: &mut App) {
    let before = active(cx).clone();
    let listed = list(cx);
    let following = cx.global::<Config>().theme.name.is_none();
    let current = if following { Some(0) } else { listed.iter().position(|l| l.name.as_ref() == before.name).map(|i| i + 1) };
    let mut settings = cx.global::<Config>().theme.clone();
    settings.name = None;
    let system = configured_name(&settings, window.appearance());
    let mut items: Vec<_> = listed
        .iter()
        .map(|l| {
            let mut detail = l.detail();
            if !following && l.name.as_ref() == before.name {
                detail.insert_str(0, "Current · ");
            }
            if let Some(author) = &l.author {
                detail.push_str(&format!(" · {author}"));
            }
            PickerItem::new(l.name.clone()).detail(detail)
        })
        .collect();
    items.insert(0, PickerItem::new("Follow system").detail(if following { format!("Current · {system}") } else { system.clone() }));
    let names: Rc<Vec<SharedString>> = Rc::new(std::iter::once(system.into()).chain(listed.into_iter().map(|l| l.name)).collect());
    let preview = {
        let names = names.clone();
        move |ix: usize, _: &mut Window, cx: &mut App| {
            if let Some(theme) = names.get(ix).and_then(|n| find(n, cx))
                && *active(cx) != theme
            {
                apply(&theme, cx);
            }
        }
    };
    let pick = move |ix: usize, _: &mut Window, cx: &mut App| {
        if ix == 0 {
            save_choice(None, cx);
            apply_configured(cx.window_appearance(), cx);
            return;
        }
        let Some(theme) = names.get(ix).and_then(|n| find(n, cx)) else { return };
        apply(&theme, cx);
        save_choice(Some(&theme.name), cx);
    };
    let dismiss = move |cx: &mut App| {
        if *active(cx) != before {
            apply(&before, cx);
        }
    };
    let picker = Picker::open_with_preview("Choose a theme…", items, preview, pick, dismiss, window, cx);
    picker.update(cx, |picker, _| picker.initial_row = current);
}

/// Remember `name` as the theme: `[theme] name` in `config.toml`.
fn save_choice(name: Option<&str>, cx: &mut App) {
    cx.global_mut::<Config>().theme.name = name.map(str::to_owned);
    if let Some(dir) = cx.global::<ConfigDir>().0.clone()
        && let Err(e) = config::save_setting(&dir, "theme", "name", name.map_or(toml_edit::Item::None, toml_edit::value))
    {
        eprintln!("longhand: config: {e}");
    }
}

/// Import the theme file at `path`: convert it, write it to the themes
/// directory as `<slug>.toml`, and use it. Returns what to tell the writer.
pub fn import(path: &Path, cx: &mut App) -> Result<String, String> {
    let dir = cx.global::<ThemeState>().dir.clone().ok_or("there is no configuration directory to keep themes in")?;
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // A Helix theme may inherit from one beside it, or from a bundled one.
    let beside = path.parent().map(Path::to_path_buf);
    let load = move |name: &str| {
        beside
            .as_ref()
            .and_then(|d| std::fs::read_to_string(d.join(format!("{name}.toml"))).ok())
            .or_else(|| bundled::HELIX_SOURCES.iter().find(|(n, _)| *n == name).map(|(_, t)| (*t).to_owned()))
    };
    let (theme, format) =
        longhand_theme::import::convert(path, &text, &load).map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(format!("{}.toml", longhand_theme::slug(&theme.name)));
    let header = format!("# Imported by Longhand from a {} theme: {}\n", format.label(), path.display());
    std::fs::write(&file, format!("{header}{}", theme.to_toml())).map_err(|e| format!("{}: {e}", file.display()))?;
    let themes = cx.global_mut::<ThemeState>();
    themes.user.retain(|(t, p)| t.name != theme.name && *p != file);
    themes.user.push((theme.clone(), file.clone()));
    themes.user.sort_by(|a, b| a.1.cmp(&b.1));
    apply(&theme, cx);
    save_choice(Some(&theme.name), cx);
    Ok(format!("Imported “{}” ({} theme) to {}", theme.name, format.label(), file.display()))
}

#[cfg(test)]
mod tests;
