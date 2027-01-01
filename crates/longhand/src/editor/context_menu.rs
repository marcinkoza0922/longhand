//! The prose editor's context menu (`docs/design/ui/menus.md`, "Smaller
//! additions"), on right-click and on the Menu key (Shift+F10 too): the fixes
//! for the spelling or grammar issue under the cursor, then the annotation
//! and link commands, then Cut, Copy and Paste. Items that don't apply where
//! the cursor is are left out.
//!
//! A right-click puts the cursor where it was clicked (unless it was inside
//! the selection), so "under the cursor" is also "under the pointer". The
//! menu is GPUI Kit's `NativeMenu`: the system's menu on macOS and Windows,
//! a drawn popup elsewhere. Its items dispatch commands to the editor, which
//! keeps the focus, so they show their keys.

use gpui_base::input as text_input;
use gpui_kit::component::native_menu::NativeMenu;
use gpui_kit::*;
use longhand_core::annotation::Kind;
use longhand_core::language::{DiagnosticKind, Fix};
use crate::workspace::drafting::DraftPosition;

use super::annotations::{
    AddComment, AddProvisionalText, AddTodoText, ClearDraftMark, DontLinkHere, LinkSelectionToEntity,
    MarkAsProvisional, MarkAsTodo,
};
use super::diagnostics::{AddWordToDictionary, AddWordToLanguageLexicon, IgnoreDiagnostic};
use super::{GoToEntity, GoToEntityToSide, ProseEditor};
use super::to_codex::{AddAlias, AddToCodex};
use crate::workspace::NewEntity;

actions!(
    scene_editor,
    [
        /// Show the editor's context menu at the cursor.
        ShowContextMenu,
    ]
);

/// Apply one fix for diagnostic `index`: a context menu item. Not a command
/// (it needs its fix), so neither listed nor bindable.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = scene_editor, no_json, no_register)]
pub struct ApplyFix {
    index: usize,
    fix: Fix,
}

/// One group of the menu: labels and the commands they run.
type Group = Vec<(SharedString, Box<dyn Action>)>;

impl ProseEditor {
    pub(crate) fn can_draft(&self) -> bool {
        self.drafting.is_some() && !self.read_only && !self.suggesting()
    }

    pub(crate) fn draft_position(&self, selection: &std::ops::Range<usize>) -> DraftPosition {
        if !self.can_draft() {
            return DraftPosition::Unavailable;
        }
        if !selection.is_empty() || selection.start == 0 && !self.text.is_empty() {
            return DraftPosition::New;
        }
        if selection.start == self.text.len() {
            return DraftPosition::End;
        }
        if longhand_core::scene::can_split_with_spans(&self.text, selection.start, &self.spans) {
            return DraftPosition::Cut;
        }
        DraftPosition::New
    }

    /// The menu's groups, in order; separators go between the ones that
    /// aren't empty.
    pub(super) fn context_menu_groups(&self, cx: &App) -> Vec<Group> {
        let selection = self.state.read(cx).selected_range();
        let at = selection.start;

        let mut fixes: Group = Vec::new();
        let diagnostic = self.diagnostics.index_at(at).and_then(|ix| Some((ix, self.diagnostics.diagnostics.get(ix)?)));
        if let Some((index, diagnostic)) = diagnostic {
            for fix in &diagnostic.fixes {
                fixes.push((fix.label.clone().into(), Box::new(ApplyFix { index, fix: fix.clone() })));
            }
            fixes.push(("Ignore here".into(), Box::new(super::diagnostics::IgnoreHere)));
            if diagnostic.kind == DiagnosticKind::Spelling
                && let Some(_word) = self.text.get(diagnostic.range.clone())
            {
                fixes.push(("Add to dictionary".into(), Box::new(AddWordToDictionary)));
                if self.diagnostics.has_languages {
                    fixes.push((
                        "Add to language lexicon…".into(),
                        Box::new(AddWordToLanguageLexicon),
                    ));
                }
            } else if diagnostic.kind != DiagnosticKind::Spelling && !diagnostic.rule.is_empty() {
                fixes.push(("Ignore in this project".into(), Box::new(IgnoreDiagnostic)));
            }
        }

        let mut notes: Group = Vec::new();
        let annotations = self.annotations.enabled();
        // A linked (or ambiguous) name under the cursor.
        let name = (self.links.as_ref())
            .and_then(|_| self.target_at(at))
            .is_some_and(|t| t.is_name());
        let prose = self.selected_prose(cx);
        let clear_draft = annotations
            .then(|| self.annotations.at(at, |a| a.status.is_open() && a.is_draft_mark()))
            .flatten()
            .map(|(draft, _)| draft.kind.clone());
        let has_draft_mark = clear_draft.is_some()
            || (annotations
                && !selection.is_empty()
                && self.annotations.annotations.iter().any(|(a, r)| {
                    a.status.is_open()
                        && a.is_draft_mark()
                        && r.is_some_and(|r| r.start < selection.end && selection.start < r.end)
                }));
        let (enabled, current) = self.highlight_target(cx);
        if enabled {
            let label = if current.is_some() { "Remove highlight" } else { "Highlight" };
            notes.push((label.into(), Box::new(super::highlight::ToggleHighlight)));
            notes.push(("Highlight color…".into(), Box::new(super::highlight::ChooseHighlightColor)));
        }
        if prose.comment && !self.suggesting() {
            notes.push(("Add comment…".into(), Box::new(AddComment)));
        }
        if prose.scene {
            if !has_draft_mark {
                notes.push(("Mark as TODO…".into(), Box::new(MarkAsTodo)));
                notes.push(("Mark as provisional…".into(), Box::new(MarkAsProvisional)));
            }
        } else if annotations && !has_draft_mark {
            notes.push(("Add TODO text…".into(), Box::new(AddTodoText)));
            notes.push(("Add provisional text…".into(), Box::new(AddProvisionalText)));
        }
        if let Some(kind) = clear_draft {
            let label = if kind == Kind::Todo {
                "Clear TODO mark"
            } else {
                "Clear provisional mark"
            };
            notes.push((label.into(), Box::new(ClearDraftMark)));
        }
        let mut codex: Group = Vec::new();
        if let Some(name) = self.name_for_codex(cx) {
            // With a selection New entry… does it, and has a key to show.
            let add: Box<dyn Action> = if selection.is_empty() { Box::new(AddToCodex) } else { Box::new(NewEntity) };
            codex.push((format!("Add “{name}” to Codex…").into(), add));
            codex.push(("Another name for…".into(), Box::new(AddAlias)));
        }
        if annotations && self.entity_cards().is_some() && self.link_override_range(cx).is_some() {
            codex.push(("Link to entry…".into(), Box::new(LinkSelectionToEntity)));
        }
        if annotations && self.links.is_some() && (name || !selection.is_empty()) {
            codex.push(("Don't link here".into(), Box::new(DontLinkHere)));
        }
        if name {
            codex.push(("Go to entry".into(), Box::new(GoToEntity)));
            codex.push(("Open entry to the side".into(), Box::new(GoToEntityToSide)));
        }

        let mut edit: Group = Vec::new();
        if !selection.is_empty() {
            edit.push(("Cut".into(), Box::new(text_input::Cut)));
            edit.push(("Copy".into(), Box::new(text_input::Copy)));
        }
        if prose.nonblank {
            edit.push(("Send selection to notes".into(), Box::new(crate::workspace::SendSelectionToNotes)));
            if annotations {
                edit.push(("Move selection to cuts".into(), Box::new(crate::workspace::MoveToCuts)));
            }
        }
        edit.push(("Paste".into(), Box::new(text_input::Paste)));
        let mut document: Group = Vec::new();
        if annotations {
            document.push(("Reminder…".into(), Box::new(crate::workspace::NextTime)));
        }
        let mut groups = vec![fixes];
        if self.focus_mode() {
            groups.insert(0, vec![("Leave focus mode".into(), Box::new(crate::workspace::ToggleFocusMode))]);
        }
        if self.web_at(at).is_some() {
            groups.push(self.web_menu());
        }
        if self.suggesting() && !self.read_only {
            groups.push(self.feedback_menu(prose));
        }
        groups.extend([notes, codex, edit, document]);
        groups
    }

    /// The menu for where the cursor is.
    pub(crate) fn context_items(&self, cx: &App) -> Menu {
        let mut items = Vec::new();
        for (ix, group) in self.context_menu_groups(cx).into_iter().filter(|g| !g.is_empty()).enumerate() {
            if ix > 0 {
                items.push(MenuItem::Separator);
            }
            for (name, action) in group {
                items.push(MenuItem::Action { name, action, os_action: None, checked: false, disabled: false });
            }
        }
        if self.can_draft()
            && let Some((workspace, editor)) = &self.drafting
            && let Some(workspace) = workspace.upgrade()
            && let Some(choices) = workspace.read(cx).context_draft_choices(
                *editor, self.draft_position(&self.selection(cx)), cx,
            )
        {
            items.extend(choices.context_menu().items);
        }
        Menu::new("").items(items)
    }

    pub(super) fn context_menu(&self, cx: &App) -> NativeMenu {
        self.context_items(cx).into()
    }

    /// The Menu key: the context menu just below the cursor (at the pointer
    /// if the cursor is scrolled out of sight).
    fn on_show_context_menu(&mut self, _: &ShowContextMenu, window: &mut Window, cx: &mut Context<Self>) {
        self.hide_card(cx);
        let state = self.state.read(cx);
        let at = state.cursor();
        let position = state.range_to_bounds(&(at..at)).map_or_else(|| window.mouse_position(), |b| b.bottom_left());
        let previous = window.focused(cx);
        self.context_menu(cx).show(position, window, cx);
        // Keep the selection drawn while the menu has the keyboard.
        let menu = window.focused(cx).filter(|f| Some(f) != previous.as_ref());
        if menu.is_some() {
            self.state.update(cx, |state, cx| state.set_selection_focus(menu, cx));
        }
    }

    /// A fix chosen from the menu, if the issue is still there.
    fn on_apply_fix(&mut self, action: &ApplyFix, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.diagnostics.diagnostics.get(action.index).is_some_and(|d| d.fixes.contains(&action.fix));
        if current {
            self.apply_fix(&action.fix, window, cx);
        }
    }

    /// Handlers for the menu's own commands.
    pub(super) fn context_menu_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div.on_action(cx.listener(Self::on_web_action)).on_action(cx.listener(Self::on_show_context_menu)).on_action(cx.listener(Self::on_apply_fix))
    }
}
