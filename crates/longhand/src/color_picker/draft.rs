//! Draft color seeds and the anchored swatch surface shared by formatting controls.

use super::*;
use gpui_kit::component::popover::Popover;

impl Choice {
    pub fn property(self) -> Option<String> {
        match self {
            Self::Slot(slot) => Some(slot.key().to_owned()),
            Self::Rgb(c) => Some(c.to_hex().to_uppercase()),
            Self::Automatic => Some("auto".into()),
            Self::Inherit => Some(String::new()),
            Self::Mixed => None,
        }
    }
}

impl Picker {
    pub fn draft(
        key: &str,
        value: &str,
        sample: Sample,
        palette: &Entity<Palette>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let seed = if key == "color" { sample.ink } else { sample.paper };
        let original = match value {
            "Mixed" => Choice::Mixed,
            "Inherit" => Choice::Inherit,
            "" | "auto" => Choice::Automatic,
            _ => longhand_core::color_palette::Slot::parse(value).map_or(Choice::Rgb(seed), Choice::Slot),
        };
        Self::new(original, seed, sample, palette, w, cx)
    }

    pub fn popover(
        key: &'static str,
        trigger: Button,
        picker: Option<Entity<Self>>,
        toggle: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Popover {
        Popover::new(SharedString::from(format!("colors-{key}")))
            .trigger(trigger)
            .open(picker.is_some())
            .on_open_change(toggle)
            .content(move |_, _, _| div().children(picker.clone()))
    }

    pub fn unchanged(&self) -> bool {
        self.state.original.property() == self.state.candidate.property()
    }
}
