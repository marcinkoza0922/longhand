//! Check for changes. Fetch and validate away from the window. Keep the
//! dialog cancellable until the final save, recheck and installation.

use std::cell::Cell;
use std::path::Path;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::*;
use longhand_core::vcs::merge::{self, Prepared, Preview, Side, Update, Versions};

use super::{CheckForChanges, PushState, Workspace};
use crate::bottom_panel::{diff_view, full_time};

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Changes,
    Result,
    Version(Side),
}

struct Review {
    workspace: WeakEntity<Workspace>,
    focus: FocusHandle,
    preview: Preview,
    selected: usize,
    view: View,
    versions: Option<Versions>,
    problem: Option<String>,
    // The workspace has only a weak reference. Every exit, even closing
    // the project during the network request, releases the pause.
    pause: Option<Arc<()>>,
    checking: bool,
}

impl Workspace {
    pub(in crate::workspace) fn on_check_for_changes(
        &mut self,
        _: &CheckForChanges,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.vcs.is_none() {
            return self.report("This project isn't under version control.".into(), cx);
        }
        if self.update_preview.upgrade().is_some() || matches!(self.push_state, PushState::Running) {
            return self.report("A remote operation is in progress. Try again shortly.".into(), cx);
        }
        let pause = Arc::new(());
        self.update_preview = Arc::downgrade(&pause);
        self.report_info("Checking for changes…".into(), None, cx);
        let root = self.project.root().to_owned();
        let task = cx.background_spawn(async move { merge::check(&root) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            // The writer may have closed the project during fetch.
            this.update_in(cx, |ws, window, cx| {
                ws.info = None;
                let preview = match result {
                    Err(e) => return ws.report_error(e, cx),
                    Ok(p) if p.update() == Update::Current => {
                        return ws.report_info("The saved project matches origin.".into(), None, cx);
                    }
                    Ok(p) => p,
                };
                let workspace = cx.entity().downgrade();
                let review = cx.new(|cx| {
                    let mut review = Review {
                        workspace,
                        preview,
                        focus: cx.focus_handle(),
                        selected: 0,
                        view: View::Changes,
                        versions: None,
                        problem: None,
                        checking: false,
                        pause: Some(pause),
                    };
                    review.select(0, cx);
                    review
                });
                let first = Cell::new(true);
                window.open_dialog(cx, move |dialog, window, cx| {
                    if first.replace(false) {
                        review.read(cx).focus.clone().focus(window, cx);
                    }
                    let view = review.clone();
                    dialog
                        .title("Check for changes")
                        .w(px(980.).min(window.viewport_size().width - px(28.)))
                        .on_close(move |_, _, cx| view.update(cx, |view, _| view.pause = None))
                        .child(review.clone())
                });
            })
            .ok();
        })
        .detach();
    }

    fn apply_update(&mut self, prepared: Prepared, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        self.save_both(cx)?;
        let vcs = self.vcs.clone().ok_or("The project was closed.")?;
        let outcome = {
            let mut vcs = vcs.lock().unwrap_or_else(|e| e.into_inner());
            prepared.apply(&mut vcs).map_err(|e| e.to_string())?
        };
        self.idle_commit = None;
        self.update_preview = Default::default();
        self.push_state = PushState::Idle;
        self.refresh_from_disk(window, cx);
        self.commit_finished(Ok(outcome), cx);
        self.report_info("Updated the project. The previous draft is in Snapshots and backups.".into(), None, cx);
        Ok(())
    }
}

impl Review {
    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.checking || index >= self.preview.documents().len() {
            return;
        }
        self.selected = index;
        self.view = View::Changes;
        self.problem = None;
        self.versions = match self.preview.versions(index) {
            Ok(versions) => Some(versions),
            Err(e) => {
                self.problem = Some(e.to_string());
                None
            }
        };
        cx.notify();
    }

    fn choose(&mut self, side: Side, cx: &mut Context<Self>) {
        if !self.checking {
            self.preview.choose(self.selected, side);
            self.select(self.selected, cx);
            self.view = View::Result;
        }
    }

    fn ready(&self) -> bool {
        !self.checking
            && !self.preview.incoming().is_empty()
            && self.preview.unresolved() == 0
            && (self.versions.is_some() || self.preview.documents().is_empty())
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ready() {
            return;
        }
        self.checking = true;
        self.problem = None;
        cx.notify();
        let preview = self.preview.clone();
        let task = cx.background_spawn(async move { preview.prepare() });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            // Escape, Cancel and closing the window all abandon the result.
            this.update_in(cx, |this, window, cx| {
                if this.pause.is_none() {
                    return;
                }
                this.checking = false;
                let result = result.map_err(|e| e.to_string()).and_then(|prepared| {
                    this.workspace
                        .update(cx, |ws, cx| ws.apply_update(prepared, window, cx))
                        .map_err(|e| e.to_string())?
                });
                match result {
                    Ok(()) => {
                        this.pause = None;
                        window.close_dialog(cx);
                    }
                    Err(e) => this.problem = Some(e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let n = self.preview.documents().len().max(1);
        match key.key.as_str() {
            "up" | "left" => self.select((self.selected + n - 1) % n, cx),
            "down" | "right" => self.select((self.selected + 1) % n, cx),
            "l" => self.choose(Side::Local, cx),
            "i" => self.choose(Side::Incoming, cx),
            "1" => self.view = View::Changes,
            "2" => self.view = View::Result,
            "3" => self.view = View::Version(Side::Local),
            "4" => self.view = View::Version(Side::Incoming),
            "enter" if key.modifiers.control => self.confirm(window, cx),
            _ => return,
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn save_copy(&self, side: Side, cx: &mut Context<Self>) {
        let selected = self.selected;
        let Some(doc) = self.preview.documents().get(selected) else { return };
        let name = Path::new(&doc.path).file_name().and_then(|name| name.to_str());
        let Ok(root) = self.workspace.read_with(cx, |ws, _| ws.project.root().to_path_buf()) else { return };
        let dest = cx.prompt_for_new_path(root.parent().unwrap_or(&root), name);
        let preview = self.preview.clone();
        cx.spawn(async move |this, cx| {
            let error = match dest.await {
                Ok(Ok(Some(dest))) => cx
                    .background_spawn(async move { preview.save_copy(selected, side, &dest) })
                    .await
                    .err()
                    .map(|e| e.to_string()),
                Ok(Err(e)) => Some(e.to_string()),
                Ok(Ok(None)) | Err(_) => return,
            };
            // The preview may have been closed while the chooser was open.
            this.update(cx, |this, cx| {
                this.problem = error;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn contents(&self, cx: &mut Context<Self>) -> Div {
        let mut list = v_flex().gap_1();
        let muted = cx.theme().muted_foreground;
        for (index, doc) in self.preview.documents().iter().enumerate() {
            let label = match doc.choice() {
                Some(Side::Local) => "Local chosen",
                Some(Side::Incoming) => "Incoming chosen",
                None if doc.conflict() => "Choose a version",
                None => "",
            };
            let mut row = v_flex()
                .id(("update-doc", index))
                .cursor_pointer()
                .py_1()
                .px_2()
                .rounded_sm()
                .child(div().child(doc.path.clone()))
                .child(div().text_xs().text_color(muted).child(format!("Local · {}", doc.local)))
                .child(div().text_xs().text_color(muted).child(format!("Incoming · {}", doc.incoming)))
                .on_click(cx.listener(move |this, _, _, cx| this.select(index, cx)));
            if index == self.selected {
                row = row.bg(cx.theme().accent);
            }
            if !label.is_empty() {
                row = row.child(div().font_semibold().child(label));
            }
            list = list.child(row);
        }
        for (name, commits) in [("Incoming", self.preview.incoming()), ("Local", self.preview.local())] {
            list = list.child(div().mt_2().font_semibold().child(format!("{name} commits · {}", commits.len())));
            for commit in commits {
                list = list.child(v_flex().py_1().child(commit.summary.clone()).child(
                    div().text_xs().text_color(muted).child(format!(
                        "{} · {}",
                        commit.author.name,
                        full_time(commit.time)
                    )),
                ));
            }
        }
        list
    }

    fn views(&self, cx: &mut Context<Self>) -> Div {
        let mut row = h_flex().flex_wrap().gap_1();
        for (name, view) in [
            ("Local → Incoming", View::Changes),
            ("Proposed result", View::Result),
            ("Local", View::Version(Side::Local)),
            ("Incoming", View::Version(Side::Incoming)),
        ] {
            let button = Button::new(name).small().label(name).on_click(cx.listener(move |this, _, _, cx| {
                this.view = view;
                cx.notify();
            }));
            row = row.child(if view == self.view { button.outline() } else { button.ghost() });
        }
        row
    }

    fn detail(&self, cx: &mut Context<Self>) -> Div {
        let body = v_flex().gap_2();
        let Some(versions) = &self.versions else { return body };
        match self.view {
            View::Changes => {
                body.child(diff_view::prose(&longhand_core::diff::lines(&versions.local, &versions.incoming), cx))
            }
            View::Result => body.child(versions.proposed.clone().unwrap_or_else(|| {
                "Choose which overlapping changes to keep. Independent edits stay in the result.".into()
            })),
            View::Version(side) => {
                let Some(doc) = self.preview.documents().get(self.selected).filter(|d| d.present(side)) else {
                    return body.child("Absent");
                };
                let text = match side {
                    Side::Local => &versions.local,
                    Side::Incoming => &versions.incoming,
                };
                body.child(
                    h_flex().child(
                        Button::new("copy-version")
                            .small()
                            .outline()
                            .label("Save a copy…")
                            .tooltip(doc.path.clone())
                            .on_click(cx.listener(move |this, _, _, cx| this.save_copy(side, cx))),
                    ),
                )
                .child(text.clone())
            }
        }
    }
}

impl Render for Review {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let height = window.viewport_size().height * 0.47;
        let muted = cx.theme().muted_foreground;
        let n = self.preview.unresolved();
        let (summary, button) = match self.preview.update() {
            Update::LocalOnly | Update::Current => ("No incoming commits. Push to send committed work.", None),
            Update::FastForward => ("Only origin has new commits. Update to that revision.", Some("Fast-forward")),
            Update::Merge => ("Both computers changed the project. Combine their work.", Some("Apply merge")),
        };
        let mut body = v_flex()
            .gap_2()
            .text_sm()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key))
            .debug_selector(|| "update-preview".into())
            .child(div().font_medium().child(format!(
                "{summary}   {} incoming · {} local",
                self.preview.incoming().len(),
                self.preview.local().len(),
            )));
        if self.preview.uncommitted() {
            body = body.child("The preview includes saved edits awaiting a commit.");
        }
        let mut detail = v_flex().flex_1().min_w_0().h_full().gap_2();
        if let Some(doc) = self.preview.documents().get(self.selected) {
            detail = detail.child(div().font_semibold().child(doc.path.clone()));
            if doc.conflict() {
                let mut choices = h_flex().flex_wrap().gap_2();
                for (label, side) in [("Keep local (L)", Side::Local), ("Take incoming (I)", Side::Incoming)] {
                    let button = Button::new(label)
                        .small()
                        .label(label)
                        .disabled(self.checking)
                        .on_click(cx.listener(move |this, _, _, cx| this.choose(side, cx)));
                    choices =
                        choices.child(if doc.choice() == Some(side) { button.primary() } else { button.outline() });
                }
                detail = detail.child(choices);
            }
            detail = detail.child(self.views(cx));
        }
        body = body.child(
            h_flex()
                .gap_3()
                .h(height)
                .items_start()
                .child(
                    div()
                        .w(relative(0.32))
                        .h_full()
                        .pr_3()
                        .child(self.contents(cx))
                        .overflow_y_scrollbar()
                        .id("update-list"),
                )
                .child(
                    detail.child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .pr_3()
                            .child(self.detail(cx))
                            .overflow_y_scrollbar()
                            .id(("update-detail", self.selected)),
                    ),
                ),
        );
        if let Some(problem) = &self.problem {
            body = body.child(div().text_color(cx.theme().danger).child(problem.clone()));
        } else if button.is_some() {
            body = body.child(div().text_xs().text_color(muted).child(
                "Applying saves both panes and keeps a local snapshot. Automatic pushes are paused during review.",
            ));
        }
        let mut actions = h_flex()
            .gap_2()
            .flex_wrap()
            .child(format!("{} to resolve · Arrows to move", n))
            .child(div().flex_1())
            .child(Button::new("cancel-update").ghost().label("Close").on_click(cx.listener(|this, _, window, cx| {
                this.pause = None;
                window.close_dialog(cx);
            })));
        if let Some(label) = button {
            actions = actions.child(
                Button::new("apply-update")
                    .primary()
                    .disabled(!self.ready())
                    .label(if self.checking { "Checking…" } else { label })
                    .tooltip("Ctrl+Enter")
                    .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
            );
        }
        body.child(actions)
    }
}
