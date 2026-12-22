//! Opening the interactive Collate dialog from the workspace and handing
//! its ephemeral overrides directly to Export.

use std::cell::Cell;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::*;

use super::{OpenCollate, Workspace};
use crate::collation::CollateDialog;

impl Workspace {
    pub(super) fn on_open_collate(&mut self, _: &OpenCollate, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(reason) = self.save_both(cx) {
            self.report(format!("Collate stopped. {reason}").into(), cx);
            return;
        }
        let levels = self.project.levels();
        let top_folders: Vec<_> = self
            .project
            .structure
            .sections
            .iter()
            .filter(|s| s.parent.is_none() && !s.is_file(levels))
            .map(|s| (s.id.clone(), s.title.clone()))
            .collect();
        let this = cx.entity().downgrade();
        let dialog = cx.new(|cx| CollateDialog::new(this.clone(), top_folders, window, cx));
        let first = Cell::new(true);
        window.open_dialog(cx, move |d, window, cx| {
            if first.replace(false) {
                let focus = dialog.read(cx).focus_handle().clone();
                focus.focus(window, cx);
            }
            let (this, content) = (this.clone(), dialog.clone());
            d.title("Collate manuscript")
                .w(px(1080.).min(window.viewport_size().width - px(28.)))
                .child(dialog.clone())
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(
                            DialogAction::new().child(
                                Button::new("collate-export")
                                    .debug_selector(|| "collate-export".into())
                                    .primary()
                                    .label("Export collated draft…"),
                            ),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    let overrides = content.read(cx).overrides();
                    window.close_dialog(cx);
                    this.update(cx, |ws, cx| ws.open_export_with_collation(Some(overrides), window, cx))
                        .ok();
                    false
                })
        });
    }
}
