//! Compare a saved draft on a worker, then expand one document's diff at a time.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::vcs::history::ChangeKind;
use longhand_core::vcs::snapshot::{self, Comparison, DocumentChange, Snapshot};

use super::Workspace;
use crate::bottom_panel::diff_view;

impl Workspace {
    pub(super) fn compare_snapshot(&mut self, draft: &Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(reason) = self.save_both(cx) {
            window.close_dialog(cx);
            return self.report(reason.into(), cx);
        }
        let title = format!("“{}”  →  Current draft", draft.name);
        let root = self.project.root().to_path_buf();
        let draft = draft.clone();
        let result = cx.new(|_| None);
        let weak = result.downgrade();
        cx.spawn_in(window, async move |_, cx| {
            let changes = cx.background_spawn(async move { snapshot::compare(&root, &draft) }).await;
            // Closing the dialog releases its result.
            weak.update(cx, |value, cx| {
                *value = Some(changes);
                cx.refresh_windows();
            })
            .ok();
        })
        .detach();
        let selected = Rc::new(RefCell::new(None));
        window.open_dialog(cx, move |dialog, window, cx| {
            let mut body = v_flex()
                .debug_selector(|| "draft-comparison".into())
                .max_h(window.viewport_size().height * 0.62)
                .pr_3()
                .gap_3()
                .text_sm();
            body = match result.read(cx) {
                None => body.child("Comparing the project…"),
                Some(Err(error)) => body.child(div().text_color(cx.theme().danger).child(error.to_string())),
                Some(Ok(changes)) => body.child(groups(changes, &selected, cx)),
            };
            dialog.title(title.clone()).w(px(760.)).child(body.overflow_y_scrollbar().id("draft-comparison")).footer(
                DialogFooter::new()
                    .child(div().w(px(90.)).child(DialogClose::new().trigger(|button| button.label("Back")))),
            )
        });
    }
}

type Selection = Rc<RefCell<Option<Slug>>>;

fn groups(changes: &Comparison, selected: &Selection, cx: &App) -> Div {
    let mut body = v_flex().gap_2();
    let mut empty = true;
    for (label, scenes) in [
        ("Added", &changes.added),
        ("Moved", &changes.moved),
        ("Changed", &changes.changed),
        ("Removed", &changes.removed),
    ] {
        if scenes.is_empty() {
            continue;
        }
        empty = false;
        body = body.child(div().font_semibold().child(format!("{label} · {}", scenes.len())));
        for scene in scenes {
            body = body.child(document_row(scene, selected, cx));
        }
    }
    if !changes.other.is_empty() {
        body = body.child(div().font_semibold().child(format!("Other project files · {}", changes.other.len())));
        for file in &changes.other {
            let change = match file.kind {
                ChangeKind::Added => "Added",
                ChangeKind::Modified => "Changed",
                ChangeKind::Deleted => "Removed",
            };
            body = body.child(div().text_xs().child(format!("{change}  ·  {}", file.path)));
        }
    } else if empty {
        body = body.child("No changes since this snapshot.");
    }
    body
}

fn document_row(scene: &DocumentChange, selected: &Selection, cx: &App) -> Div {
    let id = scene.id.clone();
    let open = selected.borrow().as_ref() == Some(&id);
    let place = match (&scene.before, &scene.after) {
        (Some(from), Some(to)) if from != to => format!("{from}  →  {to}"),
        (_, Some(place)) | (Some(place), None) => place.clone(),
        (None, None) => "Unplaced".into(),
    };
    let selected = selected.clone();
    let mut row = v_flex().gap_2().child(
        h_flex()
            .gap_2()
            .child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .child(scene.title.clone())
                    .child(div().text_xs().text_color(cx.theme().muted_foreground).child(place)),
            )
            .child(
                Button::new(SharedString::from(format!("scene-diff-{id}")))
                    .small()
                    .outline()
                    .label(if open { "Hide diff" } else { "Show diff" })
                    .on_click(move |_, window, _| {
                        *selected.borrow_mut() = (!open).then(|| id.clone());
                        window.refresh();
                    }),
            ),
    );
    if open {
        row = row.child(diff_view::prose(&scene.diff, cx));
    }
    row
}
