//! Opening the panel that chooses a date (`crate::date_panel`), and putting
//! what was chosen in the field it was opened from.

use std::cell::Cell;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::*;
use longhand_core::story::time::{TimeRef, TimeSpec};

use super::{Doc, Workspace};
use crate::date_panel::{Confirmed, DatePanel, DatePanelInit};
use crate::sheet::EntitySheet;
use crate::story::record_sheet::Lookup;

impl Workspace {
    /// Choose the time of the document in the inspector.
    pub(super) fn choose_scene_time(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.inspected_document() else { return };
        let Some(scene) = self.project.document(&id) else { return };
        let time = self.pane.pending_meta.get(&id).unwrap_or(scene.meta()).time.clone();
        let init = self.date_panel_init(time, Some(TimeRef::Scene(id)));
        let inspector = self.inspector.clone();
        self.open_date_panel("When is this scene?", init, window, cx, move |time, window, cx| {
            inspector.update(cx, |inspector, cx| inspector.set_time(time, window, cx));
        });
    }

    /// Choose the open event's time.
    pub(super) fn choose_event_time(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Doc::Record(sheet)) = self.pane.open.as_ref().map(|open| &open.doc) else { return };
        let sheet = sheet.clone();
        let Some((own, time)) = sheet.read(cx).time() else { return };
        let init = self.date_panel_init(time, Some(own));
        self.open_date_panel("When is this event?", init, window, cx, move |time, window, cx| {
            sheet.update(cx, |sheet, cx| sheet.set_time(time, window, cx));
        });
    }

    /// Choose the date or story time in field `ix` of a Codex entry or a note.
    pub(super) fn choose_field_date(
        &mut self,
        sheet: &Entity<EntitySheet>,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (name, time, is_time, own) = {
            let s = sheet.read(cx);
            let Some((name, time)) = s.date_field(ix) else { return };
            let is_time = s.is_time_field(ix);
            let own = (is_time && self.project.entity(s.id()).is_some_and(|e| self.project.is_event_entity(e)))
                .then(|| TimeRef::Event(s.id().clone()));
            (name, time, is_time, own)
        };
        let init = DatePanelInit { only_date: !is_time, ..self.date_panel_init(time, own) };
        let sheet = sheet.clone();
        self.open_date_panel(name, init, window, cx, move |time, window, cx| {
            sheet.update(cx, |sheet, cx| sheet.set_date(ix, time, window, cx));
        });
    }

    pub(super) fn date_panel_init(&self, time: Option<TimeSpec>, own: Option<TimeRef>) -> DatePanelInit {
        DatePanelInit { time, own, only_date: false, lookup: Lookup::new(&self.project, None) }
    }

    pub(super) fn open_date_panel(
        &mut self,
        title: impl Into<SharedString>,
        init: DatePanelInit,
        window: &mut Window,
        cx: &mut Context<Self>,
        done: impl Fn(&TimeSpec, &mut Window, &mut App) + 'static,
    ) {
        let title = title.into();
        let panel = cx.new(|cx| DatePanel::new(init, window, cx));
        #[cfg(test)]
        {
            self.date_panel = Some(panel.downgrade());
        }
        // Close first, which gives the focus back to where it was. The field
        // is then written to as if the writer typed in it.
        let confirm = std::rc::Rc::new(move |panel: &Entity<DatePanel>, window: &mut Window, cx: &mut App| {
            if let Some(time) = panel.update(cx, DatePanel::confirm) {
                window.close_dialog(cx);
                done(&time, window, cx);
            }
        });
        let on_enter = confirm.clone();
        self._dialog_subscription =
            Some(cx.subscribe_in(&panel, window, move |_, panel, _: &Confirmed, window, cx| {
                let (panel, confirm) = (panel.clone(), on_enter.clone());
                window.defer(cx, move |window, cx| confirm(&panel, window, cx));
            }));
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                panel.update(cx, |panel, cx| panel.focus_first(window, cx));
            }
            let (content, confirm) = (panel.clone(), confirm.clone());
            dialog
                .title(title.clone())
                .w(px(620.))
                .child(panel.clone())
                .footer(
                    DialogFooter::new().child(DialogClose::new().trigger(|button| button.label("Cancel"))).child(
                        DialogAction::new().child(
                            Button::new("date-ok").debug_selector(|| "date-ok".into()).primary().label("Set date"),
                        ),
                    ),
                )
                .on_ok(move |_, window, cx| {
                    confirm(&content, window, cx);
                    false
                })
        });
    }
}
