//! Drawing the full-page History view: its header and scope switch, the
//! commits, and the selected commit's detail with Restore and Undo this agent
//! task.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime as Zoned};
use longhand_core::vcs::history::{ChangeKind, CommitInfo};

use super::{Compare, Detail, DiffKind, HistoryEvent, HistoryScope, HistoryView, LIMIT};
use crate::bottom_panel::{CONTEXT, Colors, ToggleHistoryCompare, ToggleHistoryScope, diff_view, empty, list_row};
use crate::empty_state::{Empty, Room};
use crate::workspace::{RestoreVersion, SaveSnapshot, ShowSnapshots, UndoAgentTask};

impl Render for HistoryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.load(cx);
        let c = Colors::new(cx);
        let focused = self.focus.contains_focused(window, cx);
        let switch = self.render_scope_switch(c, cx);
        let body = match (&self.scope, &self.doc, &self.log) {
            (HistoryScope::Document, None, _) => Empty::History.render(Room::View, cx),
            (_, _, None) => empty("Reading the history…", c),
            (_, _, Some(Err(e))) => div()
                .px_4()
                .py_3()
                .text_sm()
                .text_color(c.danger)
                .child(format!("The history can't be read: {e}"))
                .into_any_element(),
            (_, _, Some(Ok(log))) if log.commits.is_empty() => Empty::Commits.render(Room::View, cx),
            (_, _, Some(Ok(_))) => self.render_list(focused, c, cx),
        };
        let theme = cx.theme();
        v_flex()
            .id("history-view")
            .debug_selector(|| "history-view".into())
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .when(self.compact, |view| {
                view.on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "backspace" {
                        this.browsing = true;
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
            })
            .on_action(cx.listener(Self::on_select_next))
            .on_action(cx.listener(Self::on_select_previous))
            .on_action(cx.listener(Self::on_select_first))
            .on_action(cx.listener(Self::on_select_last))
            .on_action(cx.listener(Self::on_activate))
            .on_action(cx.listener(Self::on_toggle_scope))
            .on_action(cx.listener(Self::on_toggle_compare))
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(switch)
            .child(div().flex_1().min_h_0().child(body))
    }
}

impl HistoryView {
    fn render_scope_switch(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let scope = self.scope;
        let button = |id: &'static str, label: &'static str, this_scope: HistoryScope, cx: &mut Context<Self>| {
            let active = scope == this_scope;
            crate::choice_button::choice(id, label, active, cx)
                .tooltip(crate::keys::tooltip("Switch between the open document and the whole project", &ToggleHistoryScope, cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_scope(this_scope, cx);
                    this.focus(window, cx);
                }))
        };
        let doc = match (scope, &self.doc) {
            (HistoryScope::Document, Some(doc)) => Some(doc.label.clone()),
            (HistoryScope::Document, None) | (HistoryScope::Project, _) => None,
        };
        let bar = h_flex()
            .flex_none()
            .px_4()
            .py_2()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(c.border)
            .child(crate::choice_button::segments(c.border)
                .child(button("history-scope-document", "This document", HistoryScope::Document, cx))
                .child(button("history-scope-project", "Whole project", HistoryScope::Project, cx)));
        if self.compact {
            let focus = self.focus.clone();
            return bar
                .child(div().flex_1())
                .child(
                    Button::new("history-actions")
                        .xsmall()
                        .ghost()
                        .label("Snapshots")
                        .dropdown_caret(true)
                        .dropdown_menu(move |menu, _, _| {
                            menu.action_context(focus.clone())
                                .menu("Save snapshot…", SaveSnapshot.boxed_clone())
                                .menu("Snapshots and backups…", ShowSnapshots.boxed_clone())
                        }),
                )
                .into_any_element();
        }
        bar.children(doc.map(|label| div().ml_1().text_xs().text_color(c.muted).truncate().child(label)))
            .child(div().flex_1())
            .child(
                Button::new("history-save-snapshot")
                    .xsmall()
                    .ghost()
                    .label("Save snapshot…")
                    .on_click(|_, window, cx| window.dispatch_action(SaveSnapshot.boxed_clone(), cx)),
            )
            .child(
                Button::new("history-snapshots")
                    .xsmall()
                    .ghost()
                    .label("Snapshots and backups…")
                    .on_click(|_, window, cx| window.dispatch_action(ShowSnapshots.boxed_clone(), cx)),
            )
            .into_any_element()
    }

    fn render_list(&mut self, focused: bool, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let now = Timestamp::now().to_zoned_datetime(TimeZone::system());
        let truncated = matches!(&self.log, Some(Ok(log)) if log.truncated);
        let rows: Vec<AnyElement> = self
            .commits()
            .iter()
            .enumerate()
            .map(|(ix, commit)| {
                let selected = ix == self.selected;
                list_row(("history-row", ix), selected, focused, c)
                    .debug_selector(move || format!("history-row-{ix}"))
                    .child(commit_row(commit, &now, c))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.focus(window, cx);
                        this.browsing = false;
                        this.select(ix, cx);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let more = truncated.then(|| {
            div()
                .px_2()
                .py_1()
                .text_xs()
                .text_color(c.muted)
                .child(format!("Only the latest {LIMIT} commits are listed."))
        });
        let list = div()
            .id("history-list")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .py_1()
            .children(rows)
            .children(more)
            .vertical_scrollbar(&self.list_scroll);
        let detail = match self.selected_commit().cloned() {
            Some(commit) => self.render_commit(&commit, c, cx),
            None => empty("", c),
        };
        let content = div()
            .id("comparison")
            .debug_selector(|| "comparison".into())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.detail_scroll)
            .child(detail)
            .vertical_scrollbar(&self.detail_scroll);
        let len = self.commits().len();
        let browse = self.compact && (self.browsing || len == 0);
        let row = h_flex().size_full().items_start();
        let list = (!self.compact || browse).then(|| {
            let width = self.reflow.width;
            let column = if browse { width } else { (width * 0.32).clamp(px(260.), px(460.)) };
            div().flex_none().h_full().w(column)
                .when(!self.compact, |d| d.border_r_1().border_color(c.border))
                .child(list).into_any_element()
        });
        let row = row.child(self.reflow.column(crate::page::reflow::Side::Leading, list));
        if browse {
            return row.into_any_element();
        }
        if !self.compact {
            return row.child(div().h_full().flex_1().min_w_0().child(content)).into_any_element();
        }
        let back = Button::new("back-to-list")
            .xsmall()
            .ghost()
            .label("← Back to list")
            .tooltip("Show the list (Backspace)")
            .on_click(cx.listener(|this, _, window, cx| {
                this.browsing = true;
                this.focus(window, cx);
                cx.notify();
            }));
        let bar = h_flex()
            .flex_none()
            .px_2()
            .gap_2()
            .text_xs()
            .text_color(c.muted)
            .child(div().debug_selector(|| "back-to-list".into()).child(back))
            .child(format!("{} of {len}", self.selected + 1));
        row.child(v_flex().flex_1().min_w_0().h_full()
            .child(bar).child(div().flex_1().min_h_0().child(content))).into_any_element()
    }

    fn render_commit(&self, commit: &CommitInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let doc = self.listed_doc().cloned();
        let byline = format!("{} · {} · {}", commit.author.name, full_time(commit.time), short_id(&commit.id));
        let restore = doc.as_ref().map(|_| {
            div().debug_selector(|| "history-restore".into()).child(
                Button::new("history-restore")
                    .xsmall()
                    .label("Restore this version")
                    .tooltip(crate::keys::tooltip("Save the current version in History and restore this one", &RestoreVersion, cx))
                    .on_click(|_, window, cx| window.dispatch_action(RestoreVersion.boxed_clone(), cx)),
            )
        });
        let undo = commit.agent.as_ref().map(|_| {
            div().debug_selector(|| "history-undo-task".into()).child(
                Button::new("history-undo-task")
                    .xsmall()
                    .label("Undo this agent task")
                    .tooltip(crate::keys::tooltip("Reverse this commit's changes, keeping what was written since", &UndoAgentTask, cx))
                    .on_click(|_, window, cx| window.dispatch_action(UndoAgentTask.boxed_clone(), cx)),
            )
        });
        let path = commit.version.as_ref().map(|version| {
            let mut text = match &version.moved_from {
                Some(from) => format!("{from} → {}", version.path),
                None => version.path.clone(),
            };
            if version.ambiguous {
                text.push_str("   ·   History stops here because more than one file matched.");
            }
            div().text_xs().text_color(c.muted).child(text)
        });
        let revision = commit.id.clone();
        let header = v_flex()
            .gap_1()
            .child(div().text_sm().font_semibold().child(commit.summary.clone()))
            .child(h_flex().flex_wrap().gap_2().children(restore).children(undo).child(Button::new("revision-copy").xsmall().label("Open as a copy…").on_click(cx.listener(move |_,_,_,cx| cx.emit(HistoryEvent::CopyRevision(revision.clone()))))))
            .child(div().text_xs().text_color(c.muted).child(byline))
            .children(path);
        let compare = doc.as_ref().map(|_| self.render_compare_switch(c, cx));
        let body = match self.detail.as_ref().map(|(_, d)| d) {
            None => empty("Reading…", c),
            Some(Detail::Failed(e)) => div().text_sm().text_color(c.danger).child(e.clone()).into_any_element(),
            Some(Detail::File(changes)) => div().text_sm().child(changes.clone()).into_any_element(),
            Some(Detail::Missing(message)) => div().text_sm().text_color(c.muted).child(*message).into_any_element(),
            Some(Detail::Diff(diff, note)) => {
                let is_lines = doc.as_ref().is_some_and(|d| d.kind == DiffKind::Lines);
                let no_changes = match self.compare {
                    Compare::Commit => "This commit didn't change the document's text.",
                    Compare::Now => "No changes: the document is as it was in this version.",
                };
                v_flex()
                    .gap_2()
                    .children(note.map(|n| div().text_sm().text_color(c.muted).child(n)))
                    .child(diff_view::render(diff, is_lines, no_changes, c, cx.theme().mono_font_family.clone()))
                    .into_any_element()
            }
            Some(Detail::Changes(changes)) => {
                let files = changes.iter().map(|change| {
                    let (marker, label) = match change.kind {
                        ChangeKind::Added => ("+", "added"),
                        ChangeKind::Modified => ("~", "changed"),
                        ChangeKind::Deleted => ("−", "deleted"),
                    };
                    let path = change.path.clone();
                    h_flex()
                        .id(SharedString::from(format!("history-file-{path}")))
                        .gap_2()
                        .px_1()
                        .rounded_sm()
                        .text_xs()
                        .cursor_pointer()
                        .hover(|s| s.bg(c.hover))
                        .child(div().w(px(10.)).text_color(c.muted).child(marker))
                        .child(div().flex_1().min_w_0().truncate().child(change.path.clone()))
                        .child(div().text_color(c.muted).child(label))
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(HistoryEvent::OpenFile(path.clone()))))
                });
                v_flex()
                    .gap_2()
                    .child(div().text_xs().font_semibold().text_color(c.muted).child(format!("FILES · {}", changes.len())))
                    .child(v_flex().children(files.collect::<Vec<_>>()))
                    .into_any_element()
            }
        };
        v_flex().p_4().gap_3().child(header).children(compare).child(body).into_any_element()
    }

    fn render_compare_switch(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let current = self.compare;
        let button = |id: &'static str, label: &'static str, compare: Compare, cx: &mut Context<Self>| {
            let active = current == compare;
            crate::choice_button::choice(id, label, active, cx)
                .tooltip(crate::keys::tooltip("Switch what the diff compares", &ToggleHistoryCompare, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.compare != compare {
                        this.toggle_compare(cx);
                    }
                }))
        };
        h_flex()
            .debug_selector(|| "history-compare".into())
            .flex_wrap()
            .gap_1()
            .child(crate::choice_button::segments(c.border).flex_wrap()
                .child(button("history-compare-commit", "Changes in this commit", Compare::Commit, cx))
                .child(button("history-compare-now", "Compared with now", Compare::Now, cx)))
            .child(div().text_xs().text_color(c.muted).ml_1().child(match current {
                Compare::Commit => "before → this version",
                Compare::Now => "this version → now",
            }))
            .into_any_element()
    }
}

/// A commit's row: its summary, then when and who.
fn commit_row(commit: &CommitInfo, now: &Zoned, c: Colors) -> AnyElement {
    let badge = commit.agent.as_ref().map(|_| {
        h_flex()
            .gap_0p5()
            .px_1()
            .rounded_sm()
            .border_1()
            .border_color(c.border)
            .text_color(c.muted)
            .child(Icon::new(IconName::Bot).xsmall())
            .child("agent")
    });
        v_flex()
        .min_w_0()
        .child(div().text_sm().truncate().child(commit.summary.clone()))
        .child(
            h_flex()
                .gap_1p5()
                .text_xs()
                .text_color(c.muted)
                .child(when(commit.time, now))
                .child("·")
                .child(div().min_w_0().truncate().child(commit.author.name.clone()))
                .children(badge)
                .children(commit.version.as_ref().filter(|v| v.ambiguous).map(|_| "· Ambiguous move")),
        )
        .into_any_element()
}

fn zoned(seconds: i64) -> Option<Zoned> {
    Timestamp::from_second(seconds).ok().map(|t| t.to_zoned_datetime(TimeZone::system()))
}

/// "5 min ago" or "14:03" today, "12 Dec, 14:03" this year, else
/// "12 Dec 2025".
fn when(seconds: i64, now: &Zoned) -> String {
    let Some(at) = zoned(seconds) else { return String::new() };
    let ago = now.timestamp().as_second() - seconds;
    if at.date() == now.date() {
        if (0..60).contains(&ago) {
            "just now".to_owned()
        } else if (60..3600).contains(&ago) {
            format!("{} min ago", ago / 60)
        } else {
            at.strftime("%H:%M").to_string()
        }
    } else if at.year() == now.year() {
        at.strftime("%-d %b, %H:%M").to_string()
    } else {
        at.strftime("%-d %b %Y").to_string()
    }
}

/// "12 Dec 2026, 14:03".
pub fn full_time(seconds: i64) -> String {
    zoned(seconds).map(|at| at.strftime("%-d %b %Y, %H:%M").to_string()).unwrap_or_default()
}

fn short_id(id: &str) -> &str {
    id.get(..7).unwrap_or(id)
}
