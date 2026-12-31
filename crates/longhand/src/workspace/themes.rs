//! Theme configuration diagnostics.

use gpui_kit::*;

use super::Workspace;
use crate::theme;

impl Workspace {
    pub(super) fn report_theme_problems(&mut self, cx: &mut Context<Self>) {
        let problems = theme::take_problems(cx);
        if let Some(first) = problems.first() {
            let more = if problems.len() > 1 { format!(" (and {} more)", problems.len() - 1) } else { String::new() };
            self.report(format!("{first}{more}").into(), cx);
        }
    }
}
