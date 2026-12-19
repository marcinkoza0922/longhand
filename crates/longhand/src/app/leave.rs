//! Leaving a project whose open document has edits that can't be saved:
//! quitting, closing the window and closing or replacing the project ask
//! first (`workspace/leave.rs` has the question).

use gpui_kit::*;

use super::{LonghandApp, Quit, Screen};

/// What to do once nothing unsaved is left, or the writer gave it up.
type AfterLeaving = Box<dyn FnOnce(&mut LonghandApp, &mut Window, &mut Context<LonghandApp>)>;

impl LonghandApp {
    /// Save the open project's document. `false` if it has edits that
    /// couldn't be saved; [`Self::ask_to_leave`] then asks about them.
    pub(super) fn save_to_leave(&self, cx: &mut Context<Self>) -> bool {
        match &self.screen {
            Screen::Workspace(workspace) => workspace.update(cx, |ws, cx| ws.save_all_to_leave(cx)),
            Screen::Welcome => true,
        }
    }

    /// Ask whether to give up the unsaved edits, and run `then` if so. With
    /// two panes there can be a document each to ask about.
    pub(super) fn ask_to_leave(
        &self,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_about_each(Box::new(then), window, cx);
    }

    fn ask_about_each(&self, then: AfterLeaving, window: &mut Window, cx: &mut Context<Self>) {
        let Screen::Workspace(workspace) = &self.screen else { return };
        let this = cx.entity().downgrade();
        let then = move |window: &mut Window, cx: &mut App| {
            // Once the dialog that asked has closed: closing it closes
            // whichever is on top.
            window.defer(cx, move |window, cx| {
                this.update(cx, |this, cx| match this.save_to_leave(cx) {
                    true => then(this, window, cx),
                    false => this.ask_about_each(then, window, cx),
                })
                .ok();
            });
        };
        workspace.update(cx, |ws, cx| ws.ask_to_leave(then, window, cx));
    }

    /// Quit, from a menu, a key or the palette. (The system ending the
    /// session can't be held up to ask.)
    pub(super) fn on_quit(&mut self, _: &Quit, window: &mut Window, cx: &mut Context<Self>) {
        if cx.has_global::<super::WatchFiles>() {
            crate::window_state::save_window(window);
        }
        if self.save_to_leave(cx) {
            cx.quit();
        } else {
            self.ask_to_leave(|_, _, cx| cx.quit(), window, cx);
        }
    }

    /// The window's close button asks too; closing the window quits.
    pub(super) fn ask_before_closing(window: &Window, cx: &Context<Self>) {
        let this = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            if cx.has_global::<super::WatchFiles>() {
                crate::window_state::save_window(window);
            }
            this.update(cx, |this, cx| {
                let close = this.save_to_leave(cx);
                if !close {
                    this.ask_to_leave(|_, window, _| window.remove_window(), window, cx);
                }
                close
            })
            .unwrap_or(true)
        });
    }
}
