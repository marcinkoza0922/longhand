//! The writing surface and swatches are independent of the surrounding controls.

use super::{Config, KitTheme, Rc, Theme, active, kit_config};
use crate::config::PageAppearance;
use gpui_kit::{App, Global, Hsla};
use longhand_core::color_palette::Slot;
use longhand_theme::{Color, DocumentPalette, LONGHAND_DARK, LONGHAND_LIGHT};

pub(crate) struct Page {
    appearance: PageAppearance,
    fixed: Option<KitTheme>,
    palette: DocumentPalette,
    pub foreground: Color,
    pub page: Color,
}

impl Global for Page {}

pub(crate) fn theme(cx: &App) -> &KitTheme {
    cx.try_global::<Page>()
        .and_then(|p| p.fixed.as_ref())
        .unwrap_or_else(|| cx.global::<KitTheme>())
}

pub(crate) fn current(cx: &App) -> &Page {
    cx.global::<Page>()
}

fn rgb(hsla: Hsla) -> Color {
    let c = hsla.to_rgb();
    Color {
        r: c.r,
        g: c.g,
        b: c.b,
        a: 1.,
    }
}

fn fixed(appearance: PageAppearance) -> Option<KitTheme> {
    let mut source = match appearance {
        PageAppearance::Theme => return None,
        PageAppearance::Dark => Theme::parse(LONGHAND_DARK),
        PageAppearance::White | PageAppearance::Sepia => Theme::parse(LONGHAND_LIGHT),
    }
    .expect("bundled Longhand theme");
    match appearance {
        PageAppearance::Sepia => {
            source.colors.page = Some(Color::rgb(0xf5, 0xea, 0xd3));
            source.colors.foreground = Color::rgb(0x42, 0x32, 0x22);
            source.colors.selection = Some(Color::rgb(0xe2, 0xcc, 0xa6));
        }
        PageAppearance::White => source.colors.page = Some(Color::WHITE),
        PageAppearance::Dark | PageAppearance::Theme => {}
    }
    let mut kit = KitTheme::default();
    kit.apply_config(&Rc::new(kit_config(&source)));
    Some(kit)
}

pub(crate) fn refresh(cx: &mut App) {
    let appearance = cx.global::<Config>().prose.page;
    // Previewing interface themes leaves a fixed page entirely alone.
    if appearance != PageAppearance::Theme
        && cx
            .try_global::<Page>()
            .is_some_and(|p| p.appearance == appearance)
    {
        return;
    }
    let fixed = fixed(appearance);
    let kit = fixed.as_ref().unwrap_or_else(|| cx.global::<KitTheme>());
    let page = rgb(kit.background);
    let foreground = rgb(kit.foreground);
    let palette = active(cx)
        .document
        .filter(|_| fixed.is_none())
        .or_else(|| authored(page))
        .unwrap_or_else(|| generated(page));
    cx.set_global(Page {
        appearance,
        fixed,
        palette,
        foreground,
        page,
    });
}

pub(crate) fn swatch(slot: Slot, background: bool, cx: &App) -> Color {
    let palette = &current(cx).palette;
    let colors = if background {
        &palette.background
    } else {
        &palette.text
    };
    *colors
        .get(slot.index())
        .expect("one color per permanent slot")
}

pub(crate) fn resolve(value: &str, background: bool, cx: &App) -> Option<Color> {
    if let Some(slot) = Slot::parse(value) {
        return Some(swatch(slot, background, cx));
    }
    Color::parse(value)
}

/// A translucent mark needs a bright tint even on dark paper.
pub(crate) fn marker(slot: Slot, cx: &App) -> Color {
    swatch(slot, !current(cx).page.is_dark(), cx)
}

/// On a built-in fill, retain the page ink where possible. Some themes
/// use muted ink that only just clears the contrast threshold on plain paper.
pub(crate) fn automatic(ink: Color, fill: Color) -> Color {
    ink.ensure_contrast(fill, 4.55)
}

fn hex(value: &str) -> Color {
    Color::parse(value).expect("authored swatch is RGB")
}

fn white() -> DocumentPalette {
    DocumentPalette {
        text: Slot::ALL.map(|slot| hex(slot.print(false))),
        background: Slot::ALL.map(|slot| hex(slot.print(true))),
    }
}

// The families share ink and fill choices on similar papers. Key by actual
// page RGB so two themes with the same paper get exactly the same choices.
fn authored(page: Color) -> Option<DocumentPalette> {
    let (text, background) = match page.to_hex().as_str() {
        "#ffffff" | "#fafafa" | "#fcfbf9" | "#fffcf0" => return Some(white()),
        // Sepia, Gruvbox, Solarized, Everforest and Rose Pine Dawn.
        "#f5ead3" | "#fbf1c7" | "#f9f5d7" | "#fdf6e3" | "#faf4ed" | "#faf3e1" | "#f0f0ca" | "#f0edec" => (
            [
                "#28416E", "#812C42", "#693F85", "#3C591C", "#754900", "#09594B", "#155675",
                "#98244B",
            ],
            [
                "#B7BDE0", "#E7A79C", "#D2B4E1", "#BDCE8F", "#F5CE69", "#89CEAD", "#91C4E5",
                "#F29FB2",
            ],
        ),
        // Cool light pages.
        "#eff1f5" | "#e1e2e7" | "#eeeeee" => (
            [
                "#213D81", "#782446", "#613998", "#2D5818", "#744900", "#00584A", "#005573",
                "#9B174C",
            ],
            [
                "#ADBEF8", "#E8A1B0", "#D0AFFB", "#A7D186", "#FAD76A", "#7ED6BC", "#85CAFF",
                "#FF9ABF",
            ],
        ),
        // Charcoal and warm blacks.
        "#1c1d1f" | "#1c1c1f" | "#161616" | "#100f0f" | "#282828" | "#1d2021" | "#151515"
        | "#181616" | "#161617" | "#1b1d1e" | "#191919" | "#101010" | "#1c1917" => (
            [
                "#97ACFF", "#EE8C99", "#CE9EF8", "#A2CB77", "#F4CB62", "#74D6B3", "#79CFFF",
                "#FF9FCB",
            ],
            [
                "#33477F", "#723645", "#573977", "#3B5921", "#70551C", "#185748", "#1F506C",
                "#84386D",
            ],
        ),
        // Slate and blue-black.
        "#0f1419" | "#1f2430" | "#282c34" | "#2d353b" | "#0d1117" | "#22272e" | "#0a0c10"
        | "#011627" | "#192330" | "#2e3440" | "#002b36" | "#0e101a" | "#2c343a" | "#2f3541" => (
            [
                "#A4B6FF", "#FD98A4", "#DCA5FF", "#B4DE83", "#FFD574", "#81E5C2", "#83DAFF",
                "#FFAADF",
            ],
            [
                "#31467B", "#68313F", "#52336F", "#384E23", "#635019", "#175043", "#184866",
                "#803161",
            ],
        ),
        "#4b4b4b" => (
            ["#c3ceff", "#ffb8c2", "#e5c6ff", "#c5ec9d", "#ffdf8f", "#99ebd1", "#9ee1ff", "#ffbce1"],
            ["#31467b", "#68313f", "#52336f", "#384e23", "#635019", "#175043", "#184866", "#803161"],
        ),
        // Indigo and plum pages.
        "#303446" | "#24273a" | "#1e1e2e" | "#282a36" | "#1f1f28" | "#191724" | "#232136"
        | "#1a1b26" | "#222436" | "#24283b" => (
            [
                "#A7B7FF", "#FF9CA9", "#DCAAFF", "#B9DB91", "#FFD980", "#89E3BF", "#86D8FF",
                "#FFADE3",
            ],
            [
                "#36477B", "#703342", "#583774", "#3B5027", "#68501A", "#1B5546", "#1D4E6F",
                "#823168",
            ],
        ),
        _ => return None,
    };
    Some(DocumentPalette {
        text: text.map(hex),
        background: background.map(hex),
    })
}

fn generated(page: Color) -> DocumentPalette {
    let base = white();
    let ink = base.text.map(|c| c.ensure_contrast(page, 4.6));
    let foreground = if page.is_dark() {
        Color::WHITE
    } else {
        Color::BLACK
    };
    DocumentPalette {
        text: ink,
        background: base
            .background
            .map(|c| page.mix(c, 0.42).ensure_contrast(foreground, 4.6)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, page: Color, ink: Color) {
        let palette =
            authored(page).unwrap_or_else(|| panic!("{name} needs an authored palette for {page}"));
        for (colors, background) in [(palette.text, false), (palette.background, true)] {
            for (i, c) in colors.iter().enumerate() {
                let against = if background { automatic(ink, *c) } else { page };
                assert!(
                    c.contrast(against) >= 4.5,
                    "{name} {c} on {against} = {}",
                    c.contrast(against)
                );
                for other in colors.iter().take(i) {
                    assert!(
                        c.distance(*other) > 0.04,
                        "{name} {c} and {other} = {}",
                        c.distance(*other)
                    );
                }
            }
        }
    }

    #[test]
    fn every_shipped_page_has_distinct_readable_colors() {
        for appearance in [
            PageAppearance::White,
            PageAppearance::Dark,
            PageAppearance::Sepia,
        ] {
            let theme = fixed(appearance).unwrap();
            check("fixed", rgb(theme.background), rgb(theme.foreground));
        }
        for theme in super::super::bundled()
            .iter()
            .map(longhand_theme::Bundled::theme)
            .chain([
                Theme::parse(LONGHAND_LIGHT).unwrap(),
                Theme::parse(LONGHAND_DARK).unwrap(),
            ])
        {
            let mut kit = KitTheme::default();
            kit.apply_config(&Rc::new(kit_config(&theme)));
            check(&theme.name, rgb(kit.background), rgb(kit.foreground));
        }
    }

    #[test]
    fn fallback_uses_actual_page() {
        for page in ["#312309", "#fefaca", "#cc9966", "#314557", "#777777"].map(hex) {
            assert!(authored(page).is_none());
            for color in generated(page).text {
                assert!(color.contrast(page) >= 4.5, "{color} on {page}");
            }
        }
    }
}
