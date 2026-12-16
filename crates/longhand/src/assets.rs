//! The app's assets: every Lucide icon. The default bundle holds only the
//! icons components use, and an entity type's file can name any.

use std::borrow::Cow;

use gpui_kit::*;

pub struct Assets;

pub const BOOK_FONT: &str = "Source Serif 4";
pub const SYSTEM_SERIF: &str = "system-serif";

/// Adobe's static faces, under the SIL Open Font License in fonts/LICENSE.md.
pub fn register_fonts(cx: &App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../fonts/SourceSerif4-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../fonts/SourceSerif4-It.ttf")),
        Cow::Borrowed(include_bytes!("../fonts/SourceSerif4-Bold.ttf")),
        Cow::Borrowed(include_bytes!("../fonts/SourceSerif4-BoldIt.ttf")),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("longhand: loading {BOOK_FONT}: {error}");
    }
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        assets::AllAssets.list(path)
    }
}

/// The icon an entity type's file names (`user`, `book-open`), or a general
/// one if it names none, or one that doesn't exist.
pub fn type_icon(name: Option<&str>) -> SharedString {
    name.map(|name| format!("icons/{}.svg", name.trim()))
        .filter(|path| Assets.load(path).is_ok_and(|icon| icon.is_some()))
        .map_or_else(|| assets::IconName::Shapes.path(), Into::into)
}

#[cfg(test)]
mod tests {
    use gpui::AssetSource as _;
    use longhand_core::finding::FindingKind;

    use super::{Assets, type_icon};

    /// An icon that isn't bundled draws nothing, without an error.
    #[test]
    fn every_finding_kinds_icon_is_bundled() {
        for kind in FindingKind::ALL {
            let path = crate::story::colors::finding_icon(kind).path();
            assert!(Assets.load(&path).unwrap().is_some(), "{kind:?}: no such icon ({path})");
        }
    }

    #[test]
    fn type_icons_are_lucides_by_name() {
        for (id, text) in longhand_core::entity::DEFAULT_TYPES {
            let ty: longhand_core::entity::EntityType = toml::from_str(text).unwrap();
            let icon = ty.icon.unwrap();
            assert_eq!(type_icon(Some(&icon)).as_ref(), format!("icons/{icon}.svg"), "{id}");
        }
        assert_eq!(type_icon(Some("sailboat")).as_ref(), "icons/sailboat.svg");
        assert_eq!(type_icon(Some("no-such-icon")), type_icon(None));
        assert!(Assets.load(&type_icon(None)).unwrap().is_some());
    }
}
