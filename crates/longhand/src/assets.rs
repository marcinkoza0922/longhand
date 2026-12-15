//! The app's assets: GPUI Kit's default icons plus the few others Longhand
//! draws (the default bundle holds only the icons components use).

use std::borrow::Cow;

use gpui_kit::*;

gpui_kit::assets::icon_assets!(
    ExtraIcons,
    [
        CircleDashed, CircleQuestionMark, Flag, GitCompareArrows, Highlighter, MessageSquareText, PanelBottomClose,
        PanelLeftClose, PanelLeftOpen, PanelRightClose, PanelRightOpen, Pencil, PencilLine, RotateCcw, Shuffle,
        SpellCheck2, Unlink, WholeWord, X
    ]
);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = assets::Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use gpui::AssetSource as _;
    use longhand_core::finding::FindingKind;

    use super::Assets;

    /// An icon that isn't bundled draws nothing, without an error.
    #[test]
    fn every_finding_kinds_icon_is_bundled() {
        for kind in FindingKind::ALL {
            let path = crate::story::colors::finding_icon(kind).path();
            assert!(Assets.load(&path).unwrap().is_some(), "{kind:?}: add its icon to ExtraIcons ({path})");
        }
    }
}
