//! Review proposed collation hints and explicit child choices before changing the binder.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::select::{Select, SelectItem, SelectState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::structure::CollationHint as Hint;
use longhand_core::{Slug, project::drafting::Split};

use super::{AssignHints, SplitInto, Workspace};
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

#[derive(Clone)]
struct Choice(Option<Hint>);

impl SelectItem for Choice {
    type Value = Option<Hint>;

    fn title(&self) -> SharedString {
        self.0.map_or("Auto (no hint)", Hint::name).into()
    }

    fn value(&self) -> &Self::Value {
        &self.0
    }
}

fn hints() -> Vec<Choice> {
    std::iter::once(Choice(None)).chain(Hint::ALL.into_iter().map(|hint| Choice(Some(hint)))).collect()
}

impl Workspace {
    pub(in crate::workspace) fn choose_split(&mut self, _: &SplitInto, window: &mut Window, cx: &mut Context<Self>) {
        let Some(place) = self.split_place(cx) else { return };
        let choices = hints();
        let items = choices.iter().map(|choice| PickerItem::new(choice.title())).collect();
        let this = cx.weak_entity();
        Picker::open("Split into…", items, move |ix, window, cx| {
            let Some(choice) = choices.get(ix) else { return };
            this.update(cx, |ws, cx| {
                if ws.split_place(cx).as_ref() != Some(&place) {
                    return ws.report("The cursor moved. Choose where to split again.".into(), cx);
                }
                ws.split_drafting(Split::Children(choice.0), window, cx);
            }).ok();
        }, window, cx);
    }

    pub(super) fn assign_hints(&mut self, _: &AssignHints, window: &mut Window, cx: &mut Context<Self>) {
        let book = self.active_book(cx);
        if book.is_none() && self.project.manuscripts().next().is_some() {
            return self.report("Choose a manuscript first.".into(), cx);
        }
        let before = self.project.structure.clone();
        let rows: Vec<_> = self.project.suggested_hints(book.as_ref()).into_iter().map(|(id, hint)| {
            let choices = hints();
            let initial = choices.iter().position(|choice| choice.0 == hint).map(component::IndexPath::new);
            let select = cx.new(|cx| SelectState::new(choices, initial, window, cx));
            let path = self.project.structure.ancestors(&id).into_iter().chain(self.project.structure.section(&id))
                .map(|s| s.title.as_str()).collect::<Vec<_>>().join(" › ");
            (id, path, select)
        }).collect();
        if rows.is_empty() {
            return self.report("Every item already has a collation hint.".into(), cx);
        }
        let this = cx.weak_entity();
        window.open_dialog(cx, move |dialog, window, _| {
            let rows = rows.clone();
            let before = before.clone();
            let this = this.clone();
            dialog.title("Assign collation hints")
                .w(px(540.))
                .child(v_flex().gap_3().child("Review the suggested hints. Choose Auto to leave an item unlabelled.")
                    .child(v_flex().id("hint-review").gap_2().pr_3()
                        .max_h(window.viewport_size().height * 0.5)
                        .overflow_y_scrollbar()
                        .children(rows.iter().map(|(id, path, select)| {
                            h_flex().id(SharedString::from(id.to_string())).gap_3()
                                .child(div().flex_1().min_w_0().text_sm().child(path.clone()))
                                .child(div().w(px(180.)).child(Select::new(select).small().accessibility_label(path.clone())))
                        }))))
                .footer(DialogFooter::new()
                    .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                    .child(DialogAction::new().child(Button::new("apply-hints").primary().label("Apply")
                        .debug_selector(|| "apply-hints".into()))))
                .on_ok(move |_, window, cx| {
                    let changes: Vec<(Slug, Option<Hint>)> = rows.iter().filter_map(|(id, _, select)| {
                        let hint = select.read(cx).selected_value().copied().flatten()?;
                        Some((id.clone(), Some(hint)))
                    }).collect();
                    window.close_dialog(cx);
                    this.update(cx, |ws, cx| {
                        if changes.is_empty() { return; }
                        if ws.project.structure != before {
                            return ws.report("The binder changed. Review the hints again.".into(), cx);
                        }
                        let Some(revision) = ws.draft_checkpoint(cx) else { return };
                        if let Err(e) = ws.project.assign_hints(&changes) { return ws.report_error(e, cx); }
                        ws.structure_changed(cx);
                        let item = BinderRef::Section(changes.first().expect("nonempty").0.clone());
                        ws.record_drafting(item, revision, "Assigned collation hints".to_owned(), None, cx);
                    }).ok();
                    false
                })
        });
    }
}
