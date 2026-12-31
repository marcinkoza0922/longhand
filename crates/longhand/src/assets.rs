//! The app's assets: the Longhand mark and every Lucide icon. The default
//! bundle holds only the icons components use, and an entity type's file can
//! name any.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use gpui_kit::*;

pub struct Assets;

/// The Longhand quill mark (from `website/static/quill.svg`).
pub const APP_ICON: &str = "longhand.svg";

pub const BOOK_FONT: &str = "Source Serif 4";
pub const SYSTEM_SERIF: &str = "system-serif";

/// Bundled prose faces. See fonts/LICENSE.md and longhand-pdf/fonts/README.md.
pub fn register_fonts(cx: &App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../fonts/SourceSerif4-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../fonts/SourceSerif4-It.ttf")),
        Cow::Borrowed(include_bytes!("../fonts/SourceSerif4-Bold.ttf")),
        Cow::Borrowed(include_bytes!("../fonts/SourceSerif4-BoldIt.ttf")),
        Cow::Borrowed(include_bytes!("../../longhand-pdf/fonts/Tinos-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../longhand-pdf/fonts/Tinos-Italic.ttf")),
        Cow::Borrowed(include_bytes!("../../longhand-pdf/fonts/Tinos-Bold.ttf")),
        Cow::Borrowed(include_bytes!("../../longhand-pdf/fonts/Tinos-BoldItalic.ttf")),
        Cow::Borrowed(include_bytes!("../../longhand-pdf/fonts/CourierPrime-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../longhand-pdf/fonts/CourierPrime-Italic.ttf")),
        Cow::Borrowed(include_bytes!("../../longhand-pdf/fonts/CourierPrime-Bold.ttf")),
        Cow::Borrowed(include_bytes!("../../longhand-pdf/fonts/CourierPrime-BoldItalic.ttf")),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("longhand: loading bundled fonts: {error}");
    }
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == APP_ICON {
            return Ok(Some(Cow::Borrowed(include_bytes!("../assets/longhand.svg"))));
        }
        assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        assets::AllAssets.list(path)
    }
}

/// The icon an entity type's file names (`user`, `book-open`), or a general
/// one if it names none, or one that doesn't exist.
pub fn type_icon(name: Option<&str>) -> SharedString {
    let Some(trimmed) = name.map(str::trim).filter(|s| !s.is_empty()) else {
        return assets::IconName::Shapes.path();
    };
    static CACHE: OnceLock<Mutex<HashMap<String, SharedString>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(hit) = guard.get(trimmed)
    {
        return hit.clone();
    }
    let path = format!("icons/{trimmed}.svg");
    let resolved: SharedString = if Assets.load(&path).is_ok_and(|icon| icon.is_some()) {
        path.into()
    } else {
        assets::IconName::Shapes.path()
    };
    if let Ok(mut guard) = cache.lock() {
        guard.insert(trimmed.to_owned(), resolved.clone());
    }
    resolved
}

#[cfg(test)]
mod tests {
    use gpui::AssetSource as _;
    use longhand_core::issue::IssueKind;

    use super::{Assets, type_icon};

    /// An icon that isn't bundled draws nothing, without an error.
    #[test]
    fn app_icon_is_bundled() {
        assert!(Assets.load(super::APP_ICON).unwrap().is_some());
    }

    #[test]
    fn every_finding_kinds_icon_is_bundled() {
        for kind in IssueKind::ALL {
            let path = crate::story::colors::finding_icon(kind).path();
            assert!(Assets.load(&path).unwrap().is_some(), "{kind:?}: no such icon ({path})");
        }
    }

    #[test]
    fn type_icons_are_lucides_by_name() {
        for raw in longhand_core::entity::builtins::BUILTIN_IDS {
            let id = longhand_core::Slug::new(*raw).unwrap();
            let ty = longhand_core::entity::builtins::builtin_type(&id).unwrap();
            let icon = ty.icon.as_deref().unwrap();
            assert_eq!(type_icon(Some(icon)).as_ref(), format!("icons/{icon}.svg"), "{id}");
        }
        assert_eq!(type_icon(Some("sailboat")).as_ref(), "icons/sailboat.svg");
        assert_eq!(type_icon(Some("no-such-icon")), type_icon(None));
        assert!(Assets.load(&type_icon(None)).unwrap().is_some());
        assert!(Assets.load("icons/panel-bottom-open.svg").unwrap().is_some());
        assert!(Assets.load("icons/panel-bottom-close.svg").unwrap().is_some());
    }
}
