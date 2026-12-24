//! Revision passes in the workspace (`docs/design/revision-tools.md`,
//! "Revision passes in the app"): the active pass (UI state) and the status
//! bar's label for it, the commands that start, stop, rename, recolor and
//! delete passes (kept in `longhand.toml`), accepting a whole pass across
//! the manuscript, and showing or hiding the marks. The editor marks the
//! edits (`editor/revision.rs`).

use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::records::THREAD_COLORS;

use super::Workspace;
use crate::editor::SceneEditor;
use crate::editor::revision::{PassInfo, pass_color};
use crate::picker::{Picked, Picker, PickerItem};

mod progress;

actions!(
    workspace,
    [
        /// Mark your edits from now on as a revision pass: pick one, or type a name to start a new one.
        StartRevisionPass,
        /// Stop marking your edits.
        StopRevisionPass,
        /// Accept every mark of a pass, in every scene: keep the text, drop the marks.
        AcceptAllMarksOfPass,
        RenameRevisionPass,
        RecolorRevisionPass,
        /// Delete a revision pass; its marks are accepted.
        DeleteRevisionPass,
        /// Show or hide revision marks in the editor.
        ToggleRevisionMarks,
    ]
);

impl Workspace {
    /// The project's passes, as the editor shows them.
    pub(super) fn pass_infos(&self) -> Vec<PassInfo> {
        (self.project.revision_passes().iter())
            .map(|p| PassInfo { id: p.id.to_string(), name: p.name.clone(), color: p.color.clone() })
            .collect()
    }

    /// The active pass, if it still exists.
    pub(super) fn active_pass(&self) -> Option<&longhand_core::manifest::RevisionPass> {
        self.project.revision_pass(self.revision_pass.as_deref()?)
    }

    /// Tell a scene's editor the passes and the active one.
    pub(super) fn configure_revision(&self, editor: &Entity<SceneEditor>, cx: &mut App) {
        let passes = self.pass_infos();
        let active = self.active_pass().map(|p| p.id.to_string());
        editor.update(cx, |editor, cx| {
            editor.set_revision_passes(passes, cx);
            editor.set_revision_pass(active, cx);
        });
    }

    /// The passes, the active one or the marks' visibility changed: tell
    /// the open scene's editor, remember it, redraw.
    pub(super) fn revision_changed(&mut self, cx: &mut Context<Self>) {
        if self.revision_pass.is_some() && self.active_pass().is_none() {
            self.revision_pass = None;
        }
        if let Some(editor) = self.annotated_editor(cx) {
            self.configure_revision(&editor, cx);
        }
        self.beside_dirty = true;
        self.inspector_dirty = true;
        self.refresh_progress(cx);
        self.persist_ui_state(cx);
        cx.notify();
    }

    /// Make `pass` the active pass (`None` stops marking).
    pub(super) fn set_active_pass(&mut self, pass: Option<String>, cx: &mut Context<Self>) {
        // Don't assign unsaved changes to the next pass.
        if self.open_scene_id().is_some() && pass != self.revision_pass {
            self.save_now(cx);
            if !matches!(self.pane.save_state, super::SaveState::Saved) {
                return self.report("Save the scene before changing passes.".into(), cx);
            }
        }
        self.revision_pass = pass;
        self.revision_changed(cx);
    }

    /// Pick a pass (the active one first), then `then` with its id.
    fn pick_pass(
        &mut self,
        title: &'static str,
        then: impl FnOnce(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let passes = self.pass_order();
        if passes.is_empty() {
            return self.report("This project has no revision passes yet: start one first.".into(), cx);
        }
        let items = passes.iter().map(|p| self.pass_item(p)).collect();
        let ids: Vec<String> = passes.iter().map(|p| p.id.clone()).collect();
        let this = cx.entity().downgrade();
        Picker::open(
            title,
            items,
            move |ix, window, cx| {
                let Some(id) = ids.get(ix).cloned() else { return };
                this.update(cx, |this, cx| then(this, id, window, cx)).ok();
            },
            window,
            cx,
        );
    }

    /// The passes, the active one first.
    fn pass_order(&self) -> Vec<PassInfo> {
        let mut passes = self.pass_infos();
        let active = self.revision_pass.clone();
        passes.sort_by_key(|p| Some(&p.id) != active.as_ref());
        passes
    }

    fn pass_item(&self, pass: &PassInfo) -> PickerItem {
        let marks = self.project.revision_mark_counts().get(&pass.id).copied().unwrap_or(0);
        let mut detail = match marks {
            0 => "no marks".to_owned(),
            1 => "1 mark".to_owned(),
            n => format!("{n} marks"),
        };
        if self.revision_pass.as_deref() == Some(pass.id.as_str()) {
            detail = format!("active · {detail}");
        }
        PickerItem::new(pass.name.clone()).detail(format!("{detail} · {}", color_label(&pass.color)))
    }

    pub(super) fn on_start_revision_pass(
        &mut self,
        _: &StartRevisionPass,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let passes = self.pass_order();
        let items = passes.iter().map(|p| self.pass_item(p)).collect();
        let ids: Vec<String> = passes.iter().map(|p| p.id.clone()).collect();
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            "Start revision pass…",
            items,
            "New pass",
            move |picked, window, cx| {
                this.update(cx, |this, cx| match picked {
                    Picked::Item(ix) => {
                        if let Some(id) = ids.get(ix) {
                            this.set_active_pass(Some(id.clone()), cx);
                        }
                    }
                    Picked::New(name) => this.start_new_pass(&name, window, cx),
                })
                .ok();
            },
            window,
            cx,
        );
    }

    /// Make a pass named `name`, with the next free color, and start it.
    pub(super) fn start_new_pass(&mut self, name: &str, _: &mut Window, cx: &mut Context<Self>) {
        match self.project.add_revision_pass(name) {
            Ok(id) => self.set_active_pass(Some(id.to_string()), cx),
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn on_stop_revision_pass(&mut self, _: &StopRevisionPass, _: &mut Window, cx: &mut Context<Self>) {
        self.set_active_pass(None, cx);
    }

    pub(super) fn on_toggle_revision_marks(&mut self, _: &ToggleRevisionMarks, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_marks(|m| &mut m.hide_revision_marks, cx);
    }

    pub(super) fn on_accept_all_marks(
        &mut self,
        _: &AcceptAllMarksOfPass,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pick_pass(
            "Accept all marks in a pass…",
            |this, id, window, cx| this.confirm_accept_pass(id, window, cx),
            window,
            cx,
        );
    }

    /// How many marks of a pass there are: the open scene's live, the
    /// rest as saved.
    fn mark_count(&self, pass: &str, cx: &App) -> usize {
        let open = self.annotated_scene(cx);
        let saved: usize = (self.project.scenes())
            .filter(|(id, _)| open.as_ref().map(|(s, _)| s) != Some(*id))
            .map(|(id, _)| self.project.saved_annotations(id).count_pass(pass))
            .sum();
        let live = open.map_or(0, |(_, e)| e.read(cx).annotations().count_pass(pass));
        saved + live
    }

    fn confirm_accept_pass(&mut self, pass: String, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.project.revision_pass(&pass).map_or(pass.clone(), |p| p.name.clone());
        let n = self.mark_count(&pass, cx);
        if n == 0 {
            return self.report(format!("“{name}” has no marks to accept.").into(), cx);
        }
        let title = match n {
            1 => format!("Accept the mark in “{name}”?"),
            _ => format!("Accept all {n} marks in “{name}”?"),
        };
        let description = "This removes the pass’s marks from all scenes without changing the text. \
                           Undo works only in the open scene.";
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, pass) = (this.clone(), pass.clone());
            alert.confirm().title(title.clone()).description(description).ok_text("Accept all").on_ok(
                move |_, _, cx| {
                    this.update(cx, |this, cx| this.accept_pass(&pass, cx)).ok();
                    true
                },
            )
        });
    }

    /// Accept every mark of a pass: the open scene's in its editor (one
    /// undo step), the others on disk. Returns how many.
    pub(super) fn accept_pass(&mut self, pass: &str, cx: &mut Context<Self>) -> usize {
        let open = self.annotated_scene(cx);
        let mut n = match &open {
            Some((_, editor)) => editor.update(cx, |editor, cx| editor.accept_revision_pass(pass, cx)),
            None => 0,
        };
        let excluded = open.as_ref().map(|(id, _)| id);
        match self.project.accept_revision_pass(pass, excluded) {
            Ok(saved) => n += saved,
            Err(e) => self.report_error(e, cx),
        }
        self.after_marks_changed(cx);
        n
    }

    fn after_marks_changed(&mut self, cx: &mut Context<Self>) {
        self.inspector_dirty = true;
        self.review_dirty = true;
        cx.notify();
    }

    pub(super) fn on_rename_revision_pass(
        &mut self,
        _: &RenameRevisionPass,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pick_pass(
            "Rename revision pass…",
            |this, id, window, cx| {
                let name = this.project.revision_pass(&id).map(|p| p.name.clone()).unwrap_or_default();
                this.prompt(
                    "Rename revision pass",
                    "Existing marks stay with this pass.",
                    name,
                    "Rename",
                    move |this, name, _, cx| {
                        let name = name.trim().to_owned();
                        if name.is_empty() {
                            return Err("A pass needs a name.".into());
                        }
                        this.project.update_revision_pass(&id, |p| p.name = name).map_err(|e| e.to_string())?;
                        this.revision_changed(cx);
                        Ok(())
                    },
                    window,
                    cx,
                );
            },
            window,
            cx,
        );
    }

    pub(super) fn on_recolor_revision_pass(
        &mut self,
        _: &RecolorRevisionPass,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pick_pass(
            "Change the color of revision pass…",
            |this, id, window, cx| {
                let passes = this.pass_infos();
                let items = (THREAD_COLORS.iter())
                    .map(|slot| {
                        let users: Vec<&str> =
                            passes.iter().filter(|p| p.color == *slot).map(|p| p.name.as_str()).collect();
                        let detail = match users.as_slice() {
                            [] => "free".to_owned(),
                            names => format!("used by {}", names.join(", ")),
                        };
                        PickerItem::new(color_label(slot)).detail(detail)
                    })
                    .collect();
                let this_ = cx.entity().downgrade();
                Picker::open(
                    "Color…",
                    items,
                    move |ix, _, cx| {
                        let Some(slot) = THREAD_COLORS.get(ix).map(|slot| (*slot).to_owned()) else { return };
                        this_
                            .update(cx, |this, cx| {
                                match this.project.update_revision_pass(&id, |p| p.color = slot) {
                                    Ok(()) => this.revision_changed(cx),
                                    Err(e) => this.report_error(e, cx),
                                }
                            })
                            .ok();
                    },
                    window,
                    cx,
                );
            },
            window,
            cx,
        );
    }

    pub(super) fn on_delete_revision_pass(
        &mut self,
        _: &DeleteRevisionPass,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pick_pass(
            "Delete revision pass…",
            |this, id, window, cx| {
                let name = this.project.revision_pass(&id).map_or(id.clone(), |p| p.name.clone());
                let n = this.mark_count(&id, cx);
                let description = match n {
                    0 => "This pass has no marks.".to_owned(),
                    1 => "This removes the mark and keeps the text.".to_owned(),
                    n => format!("This removes all {n} marks and keeps the text."),
                };
                let entity = cx.entity().downgrade();
                window.open_alert_dialog(cx, move |alert, _, _| {
                    let (entity, id) = (entity.clone(), id.clone());
                    alert
                        .confirm()
                        .title(format!("Delete the revision pass “{name}”?"))
                        .description(description.clone())
                        .ok_text("Delete pass")
                        .ok_variant(ButtonVariant::Danger)
                        .on_ok(move |_, _, cx| {
                            entity.update(cx, |this, cx| this.delete_pass(&id, cx)).ok();
                            true
                        })
                });
            },
            window,
            cx,
        );
    }

    /// Delete a pass, accepting its marks everywhere.
    pub(super) fn delete_pass(&mut self, id: &str, cx: &mut Context<Self>) {
        let open = self.annotated_scene(cx);
        if let Some((_, editor)) = &open {
            editor.update(cx, |editor, cx| editor.accept_revision_pass(id, cx));
        }
        let excluded = open.as_ref().map(|(scene, _)| scene);
        if let Err(e) = self.project.delete_revision_pass(id, excluded) {
            self.report_error(e, cx);
        }
        self.after_marks_changed(cx);
        self.revision_changed(cx);
    }

    /// `longhand.toml` changed on disk: passes may have come or gone.
    pub(super) fn revision_passes_changed(&mut self, cx: &mut Context<Self>) {
        self.revision_changed(cx);
    }

    /// The status bar's label for the active pass, in its color; a click
    /// changes it.
    pub(super) fn render_revision_status(&self, cx: &App) -> Option<AnyElement> {
        let pass = self.active_pass()?;
        let color = pass_color(&pass.color, cx);
        let hover = cx.theme().accent;
        let hidden = self.marks.hide_revision_marks && !self.marks.clean_page;
        let tooltip = if hidden {
            "Your edits are marked as this pass (marks hidden). Click to change the pass"
        } else {
            "Your edits are marked as this pass. Click to change the pass"
        };
        let tooltip = crate::keys::tooltip(tooltip, &StartRevisionPass, cx);
        let muted = cx.theme().muted_foreground;
        Some(
            div()
                .id("revision-pass")
                .debug_selector(|| "revision-pass".into())
                .flex()
                .items_center()
                .gap_1()
                .px_1p5()
                .rounded_sm()
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .text_color(color)
                .child("●")
                .child(pass.name.clone())
                .when(hidden, |this| this.child(div().text_color(muted).child("(marks hidden)")))
                .tooltip(crate::keys::tip(tooltip))
                .on_click(|_, window, cx| window.dispatch_action(StartRevisionPass.boxed_clone(), cx))
                .into_any_element(),
        )
    }

    /// Register the revision commands on the workspace's root element.
    pub(super) fn revision_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        Self::progress_actions(div, cx)
            .on_action(cx.listener(Self::on_start_revision_pass))
            .on_action(cx.listener(Self::on_stop_revision_pass))
            .on_action(cx.listener(Self::on_accept_all_marks))
            .on_action(cx.listener(Self::on_rename_revision_pass))
            .on_action(cx.listener(Self::on_recolor_revision_pass))
            .on_action(cx.listener(Self::on_delete_revision_pass))
            .on_action(cx.listener(Self::on_toggle_revision_marks))
    }

    /// The active pass's id.
    #[cfg(test)]
    pub(crate) fn revision_pass(&self) -> Option<&str> {
        self.revision_pass.as_deref()
    }
}

/// A palette slot as the writer sees it: `thread-3` → "Color 3".
fn color_label(slot: &str) -> String {
    match slot.strip_prefix("thread-") {
        Some(n) => format!("Color {n}"),
        None => slot.to_owned(),
    }
}
