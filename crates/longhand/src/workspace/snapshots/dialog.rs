//! Named drafts and backup status, reached from History or the palette.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::vcs::snapshot::{self, Snapshot};

use super::backups::Report;
use crate::workspace::returned::{is_word, RECORD_DOCX};
use super::{SaveSnapshot, ShowSnapshots, Workspace};
use crate::bottom_panel::full_time;

impl Workspace {
    fn mark_sent(&mut self, draft: &Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vcs) = &self.vcs else { return self.report("Version control is unavailable.".into(), cx); };
        let result = {
            let mut vcs = vcs.lock().unwrap_or_else(|e| e.into_inner());
            let author = vcs.author(&self.project.manifest.author);
            vcs.confirm_sent(draft, &author, &self.project.manifest.versioning)
        };
        window.close_dialog(cx);
        match result {
            Ok(mut outcome) => {
                outcome.held_back.clone_from(&self.held_back);
                self.commit_finished(Ok(outcome), cx);
                self.on_show_snapshots(&ShowSnapshots, window, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(in crate::workspace) fn on_show_snapshots(
        &mut self,
        _: &ShowSnapshots,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let drafts = snapshot::list(self.project.root());
        let references = longhand_core::items::records::Index::read(self.root()).map_or(0, |index| index.iter().filter(|(_, record)| record.storage.is_some() && !record.missing).count());
        let this = cx.entity().downgrade();
        let backups = self.backups.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            let records = backups.records();
            let muted = cx.theme().muted_foreground;
            let danger = cx.theme().danger;
            let mut content = v_flex()
                .debug_selector(|| "snapshots".into())
                .max_h(window.viewport_size().height * 0.62)
                .pr_3()
                .text_sm()
                .gap_3()
                .child(div().font_semibold().child("Backup status on this device"))
                .children(records.error.map(|error| div().text_color(danger).child(error)))
                .child(status("Local save", "No edits saved yet.", &records.local, cx))
                .child(status("Project archive", "No archive made yet.", &records.archive, cx))
                .child(status("Archive with all reference files", "No complete archive yet.", &records.complete_archive, cx))
                .children((references > 0).then(|| div().text_xs().text_color(muted).child(format!("Snapshots and pushes omit the contents of {references} reference files."))))
                .child(status("Push", "No successful push yet.", &records.push, cx))
                .child(div().text_xs().text_color(muted).child(
                    "A push covers committed files only. For a backup, export an archive to another drive. \
                     Include history to keep earlier drafts. Open the archive in another folder to check it."))
                .child(h_flex().gap_2()
                    .child(Button::new("backup-archive").small().outline().label("Export project archive…")
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                            window.dispatch_action(Box::new(crate::export::ExportArchive), cx);
                        }))
                    .child(Button::new("backup-open").small().ghost().label("Open project archive…")
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                            window.dispatch_action(Box::new(crate::app::OpenArchive), cx);
                        })))
                .child(div().pt_3().border_t_1().border_color(cx.theme().border).font_semibold().child("Named drafts"))
                .child(div().text_xs().text_color(muted).child(
                    "An archive recovers this project. Open as a copy creates an independent project with new history and no remote."));
            if !drafts.as_ref().is_ok_and(|list| list.iter().any(|(draft, _)| is_word(draft))) {
                content = content.child(v_flex().gap_1()
                    .child(h_flex().child(Button::new("return-unavailable").small().outline()
                        .label("Compare returned draft…").disabled(true)))
                    .child(div().text_xs().text_color(muted).child(RECORD_DOCX)));
            }
            match &drafts {
                Err(e) => content = content.child(div().text_color(danger).child(format!("Couldn't read snapshots. {e}"))),
                Ok(drafts) if drafts.is_empty() => {
                    content = content.child(div().text_color(muted).child("No snapshots yet. Save a draft here or while exporting."));
                }
                Ok(drafts) => {
                    if drafts.iter().any(|(_, available)| !available) {
                        content = content.child(div().text_color(danger).child(
                            "Some drafts are unavailable. Archives without history keep names and export records. Open the original project or an archive with history."));
                    }
                    for (draft, available) in drafts {
                        content = content.child(row(draft, *available, &this, cx));
                    }
                }
            }
            dialog.title("Snapshots and backups").w(px(780.)).child(content.overflow_y_scrollbar().id("snapshots")).footer(
                DialogFooter::new()
                    .child(div().w(px(90.)).child(DialogClose::new().trigger(|button| button.label("Close"))))
                    .child(Button::new("save-draft").primary().label("Save snapshot…").on_click(|_, window, cx| {
                        window.close_dialog(cx);
                        window.dispatch_action(Box::new(SaveSnapshot), cx);
                    })),
            )
        });
    }
}

fn status(label: &'static str, empty: &'static str, report: &Report, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    let mut detail = v_flex().gap_1().min_w_0().flex_1().text_xs();
    if let Some(saved) = &report.success {
        detail = detail
            .child(div().child(format!("{}  ·  {}", full_time(saved.time), saved.destination)))
            .child(div().text_color(muted).child(saved.detail.clone()))
            .when(!saved.omitted.is_empty(), |item| {
                item.child(div().text_color(muted).child(format!("Left out · {}", saved.omitted.join(", "))))
            });
    } else {
        detail = detail.child(div().text_color(muted).child(empty));
    }
    if let Some(failed) = &report.failure {
        detail = detail.child(div().text_color(cx.theme().danger).child(format!(
            "Failed {}  ·  {}  ·  {}",
            full_time(failed.time),
            failed.destination,
            failed.detail,
        )));
    }
    h_flex().items_start().gap_2().child(div().flex_none().w(px(124.)).child(label)).child(detail)
}

fn row(draft: &Snapshot, available: bool, ws: &WeakEntity<Workspace>, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    let id = draft.id;
    let (compare_ws, comparison) = (ws.clone(), draft.clone());
    let (copy_ws, copy) = (ws.clone(), draft.clone());
    let when = full_time(draft.time);
    let short = draft.commit.get(..8).unwrap_or(&draft.commit);
    let info = if available { format!("{when}  ·  {short}") } else { format!("{when}  ·  History unavailable") };
    let buttons = h_flex()
        .gap_2()
        .child(
            v_flex()
                .min_w_0()
                .flex_1()
                .child(div().font_semibold().child(draft.name.clone()))
                .child(div().text_xs().text_color(muted).child(info)),
        )
        .child(
            div().debug_selector(move || format!("compare-{id}")).child(
                Button::new(SharedString::from(format!("compare-{id}")))
                    .small()
                    .outline()
                    .disabled(!available)
                    .label("Compare with current draft")
                    .on_click(move |_, window, cx| {
                        // The project may have closed while the dialog was up.
                        compare_ws.update(cx, |ws, cx| ws.compare_snapshot(&comparison, window, cx)).ok();
                    }),
            ),
        )
        .child(
            div().debug_selector(move || format!("copy-{id}")).child(
                Button::new(SharedString::from(format!("copy-{id}")))
                    .small()
                    .outline()
                    .disabled(!available)
                    .label("Open as a copy…")
                    .on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        // The workspace may no longer be open.
                        copy_ws.update(cx, |ws, cx| ws.copy_snapshot(copy.clone(), window, cx)).ok();
                    }),
            ),
        );
    v_flex()
        .gap_1()
        .child(buttons)
        .when_some(draft.submission.as_ref(), |row, export| {
            let when = export.sent_at.map_or_else(|| "Exported · Sending unconfirmed".into(), |t| format!("Sent · {}", full_time(t)));
            let mut detail = v_flex().gap_1().text_xs()
                .child(format!("{when} · {} · {} · {} words · {}", export.title, export.preset, export.words, export.format.to_uppercase()))
                .child(div().text_color(muted).child(format!("{}{}", export.chapters.join(" · "), if export.partial { " (partial)" } else { "" })));
            if is_word(draft) {
                let (ws, draft) = (ws.clone(), draft.clone());
                detail = detail.child(
                    h_flex().child(
                        Button::new(SharedString::from(format!("return-{id}")))
                            .debug_selector(move || format!("return-{id}"))
                            .small()
                            .outline()
                            .label("Compare returned draft…")
                            .disabled(!available)
                            .on_click(move |_, window, cx| {
                                if available {
                                    window.close_dialog(cx);
                                    ws.update(cx, |ws, cx| ws.choose_return(draft.clone(), window, cx)).ok();
                                }
                            }),
                    ),
                );
            }
            if export.sent_at.is_none() {
                let (ws, draft) = (ws.clone(), draft.clone());
                detail = detail.child(h_flex().child(div().debug_selector(|| "mark-export-sent".into()).child(
                    Button::new(SharedString::from(format!("sent-{id}"))).small().outline().label("Mark as sent")
                        .tooltip("Confirm you sent this file yourself. Longhand sends nothing.")
                        .on_click(move |_, window, cx| {
                            // The workspace may have closed.
                            ws.update(cx, |ws, cx| ws.mark_sent(&draft, window, cx)).ok();
                        }))));
            }
            row.child(detail)
        })
        .when(!draft.held_back.is_empty(), |row| {
            row.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(format!("Held back · {}", draft.held_back.join(", "))),
            )
        })
        .when(!draft.ignored.is_empty(), |row| {
            row.child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("Ignored or unsupported · {}", draft.ignored.join(", "))),
            )
        })
}
