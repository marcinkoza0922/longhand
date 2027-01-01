//! Compare a reader's Word file against a recorded export. Capture both
//! panes without saving, then check their saved text on confirmation.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::import::returned::{Comparison, Current, Place};
use longhand_core::vcs::snapshot::{self, Snapshot};

use super::{Doc, Workspace};
use crate::binder::BinderRef;
use crate::bottom_panel::full_time;
use crate::import::{ManuscriptKind, file_name};
use crate::picker::{Picker, PickerItem};

mod view;

actions!(
    workspace,
    [
        /// Compare a reader's DOCX with a recorded submission.
        CompareReturnedDraft,
    ]
);

struct Preview {
    workspace: WeakEntity<Workspace>,
    focus: FocusHandle,
    comparison: Comparison,
    name: String,
    selection: Option<Place>,
    selected: usize,
    choices: BTreeMap<usize, usize>,
}

pub(super) const RECORD_DOCX: &str = "When exporting a DOCX, choose “Keep a record of this export”.";

pub(super) fn is_word(draft: &Snapshot) -> bool {
    draft.submission.as_ref().is_some_and(|s| s.format == "docx")
}

pub(super) fn prerequisite(drafts: &[(Snapshot, bool)]) -> Option<&'static str> {
    if drafts.iter().any(|(d, available)| *available && is_word(d)) {
        None
    } else if drafts.iter().any(|(d, _)| is_word(d)) {
        Some("History unavailable")
    } else {
        Some(RECORD_DOCX)
    }
}

fn description(draft: &Snapshot) -> String {
    let Some(s) = draft.submission.as_ref() else { return String::new() };
    let when = match s.sent_at {
        Some(sent) => format!("Sent {}", full_time(sent)),
        None => format!("Exported {} · sending unconfirmed", full_time(draft.time)),
    };
    let partial = if s.partial { " (partial)" } else { "" };
    format!("{} · {when} · {}{partial}", s.title, s.chapters.join(" · "))
}

impl Workspace {
    pub(super) fn on_compare_returned_draft(
        &mut self,
        _: &CompareReturnedDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let drafts = match snapshot::list(self.project.root()) {
            Err(e) => return self.report_error(e, cx),
            Ok(drafts) => drafts
                .into_iter()
                .filter(|(d, _)| is_word(d))
                .collect::<Vec<_>>(),
        };
        if let Some(reason) = prerequisite(&drafts) {
            return self.report(reason.into(), cx);
        }
        let items = drafts
            .iter()
            .map(|(draft, available)| {
                let item = PickerItem::new(draft.name.clone()).detail(description(draft));
                if *available { item } else { item.dimmed(Some("History unavailable".into())) }
            })
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Which Word export did the reader receive?",
            items,
            move |i, window, cx| {
                let Some((draft, available)) = drafts.get(i) else { return };
                // The project may have closed.
                this.update(cx, |ws, cx| {
                    if *available {
                        ws.choose_return(draft.clone(), window, cx);
                    } else {
                        ws.report(
                            "Recover the original project or an archive with history, or choose a different export."
                                .into(),
                            cx,
                        );
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn choose_return(&mut self, draft: Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            directory: None,
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose returned DOCX".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let chosen = paths.await;
            // Cancelling the chooser or closing the workspace does nothing.
            this.update_in(cx, |ws, window, cx| match chosen {
                Ok(Ok(Some(files))) => {
                    if let Some(path) = files.into_iter().next() {
                        ws.read_return(draft, path, window, cx);
                    }
                }
                Ok(Err(e)) => ws.report(format!("Couldn't open the file chooser. {e}").into(), cx),
                _ => {}
            })
            .ok();
        })
        .detach();
    }

    fn read_return(&mut self, draft: Snapshot, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if ManuscriptKind::of(&path) != Some(ManuscriptKind::Docx) {
            return self.report("Choose a returned Word document (.docx).".into(), cx);
        }
        let mut current = match Current::capture(&self.project, draft) {
            Ok(current) => current,
            Err(e) => return self.report_error(e, cx),
        };
        for pane in self.panes() {
            if let Some(open) = &pane.open
                && let (BinderRef::Document(id), Doc::Document(editor)) = (&open.target, &open.doc)
            {
                current.live(id, editor.read(cx).text(cx));
            }
        }
        let selection =
            self.annotated_document(cx).map(|(id, e)| (id, e.read(cx).passage_range(cx)));
        let name = file_name(&path);
        self.report_info(format!("Comparing {name}…").into(), None, cx);
        let task = cx.background_spawn(async move {
            std::fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|bytes| current.compare(&bytes).map_err(|e| e.to_string()))
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            // A closed project no longer needs the preview.
            this.update_in(cx, |ws, window, cx| {
                ws.info = None;
                let comparison = match result {
                    Ok(c) => c,
                    Err(e) => return ws.report(format!("Couldn't compare {name}. {e}").into(), cx),
                };
                let selection = selection.and_then(|(id, r)| comparison.selection(&id, r));
                let workspace = cx.entity().downgrade();
                let preview = cx.new(|cx| Preview {
                    workspace,
                    comparison,
                    name,
                    selected: 0,
                    choices: BTreeMap::new(),
                    selection,
                    focus: cx.focus_handle(),
                });
                let first = Cell::new(true);
                window.open_dialog(cx, move |dialog, window, cx| {
                    if first.replace(false) {
                        preview.read(cx).focus.clone().focus(window, cx);
                    }
                    dialog
                        .title("Compare returned draft")
                        .w(px(960.).min(window.viewport_size().width - px(28.)))
                        .child(preview.clone())
                });
            })
            .ok();
        })
        .detach();
    }

    fn import_selected(&mut self, preview: &Preview, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(e) = self.save_both(cx) {
            return self.report(e.into(), cx);
        }
        self.refresh_feedback(cx);
        let before:std::collections::HashSet<_>=self.story_doc.feedback.rows.iter().map(|r|r.summary.key.clone()).collect();
        let result = preview.comparison.bring_into_review(&mut self.project, &preview.choices);
        // A disk error can follow a successful write in another document.
        // Refresh both panes even then. A repeat skips those already saved.
        self.refresh_open_doc(cx);
        self.review_changed(cx);
        self.inspector_dirty = true;
        self.schedule_commit(cx);
        self.refresh_feedback(cx);
        let fingerprint=preview.comparison.fingerprint();
        let added:Vec<_>=self.story_doc.feedback.rows.iter().filter(|r|r.import.as_deref()==Some(fingerprint)&&!before.contains(&r.summary.key)).map(|r|r.summary.key.clone()).collect();
        match result {
            Ok(0)=>self.report("Nothing added. Select new feedback to add to Issues.".into(),cx),
            Ok(count)=>{
                window.close_dialog(cx);
                self.open_view(crate::binder::StoryView::Issues,true,window,cx);
                if let Some(view)=self.issues() && let Some(key)=added.first(){
                    view.update(cx,|page,cx|page.imported(fingerprint.to_owned(),key,window,cx));
                }
                self.report_info(format!("Added {count} to Issues.").into(),None,cx);
            }
            Err(e)=>self.report(format!("Saved {} items. {e} Retry to add the rest.",added.len()).into(),cx),
        }
    }
}
