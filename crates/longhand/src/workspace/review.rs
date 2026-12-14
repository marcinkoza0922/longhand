//! The bottom panel's Review tab: proposals, and suggestions and comments
//! by agents and Harper (`docs/design.md` §8, Layout).

use gpui_kit::*;

use super::Workspace;

impl Workspace {
    /// Proposals or annotations changed (on disk or in the app): refresh
    /// what the Review panel shows. Called by the folder watcher.
    pub(crate) fn review_changed(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }
}
