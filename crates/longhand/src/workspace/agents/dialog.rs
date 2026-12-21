//! The external tool chooser. Discovery and preview run on selection or
//! explicit retry, never while drawing.

use std::cell::Cell;
use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Programs, Selection, Target, Workspace, preferences};
use crate::choice_select::{ChoiceDelegate, ChoiceItem, ChoiceValue};
use crate::launcher::TARGETS;

type Tools = ChoiceDelegate<&'static str>;

struct Chooser {
    workspace: WeakEntity<Workspace>,
    root: PathBuf,
    title: SharedString,
    select: Entity<SelectState<Tools>>,
    choice: Selection,
    unavailable: Option<String>,
    remember: bool,
    error: Option<String>,
    copied: Option<&'static str>,
}

impl Workspace {
    pub(super) fn choose_agent(&self, error: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let root = self
            .project
            .root()
            .canonicalize()
            .unwrap_or_else(|_| self.project.root().to_owned());
        let workspace = cx.entity().downgrade();
        let title = self.project.title().to_owned().into();
        let view = cx.new(|cx| {
            let prefs = preferences(cx);
            let programs = Programs::discover(&prefs);
            let mut choices = TARGETS
                .iter()
                .copied()
                .map(|tool| (tool, tool.command(&programs, &prefs, &root).err()))
                .collect::<Vec<_>>();
            choices.sort_by_key(|(_, error)| error.is_some());
            let items = choices
                .iter()
                .map(|(tool, error)| {
                    let detail = error.as_ref().map(|_| "Setup only".into());
                    ChoiceItem::item(tool.label, detail, tool.id)
                })
                .collect();
            let default = prefs.default.as_deref().and_then(Target::find);
            let (target, unavailable) = choices
                .iter()
                .find(|(tool, _)| default == Some(*tool))
                .or_else(|| choices.first())
                .expect("the registry includes custom commands")
                .clone();
            let select = cx.new(|cx| {
                let mut state = SelectState::new(Tools::new(items, None), None, window, cx).searchable(true);
                state.set_selected_value(&ChoiceValue::Item(target.id), window, cx);
                state
            });
            cx.subscribe_in(
                &select,
                window,
                |this: &mut Chooser, _, event: &SelectEvent<Tools>, _, cx| {
                    if let SelectEvent::Confirm(Some(ChoiceValue::Item(id))) = event
                        && let Some(tool) = Target::find(id)
                    {
                        this.refresh(tool, cx);
                    }
                },
            )
            .detach();
            let choice = Selection::new(target, &root, prefs);
            Chooser {
                workspace,
                root,
                title,
                select,
                choice,
                unavailable,
                remember: default.is_none(),
                error,
                copied: None,
            }
        });
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                view.read(cx).select.focus_handle(cx).focus(window, cx);
            }
            dialog
                .title("Choose agent")
                .w((window.rem_size() * 32.).min(window.viewport_size().width - px(32.)))
                .child(view.clone())
                .on_ok(|_, _, cx| {
                    cx.propagate();
                    false
                })
        });
    }
}

impl Chooser {
    fn refresh(&mut self, tool: Target, cx: &mut Context<Self>) {
        let prefs = preferences(cx);
        self.unavailable = tool.command(&Programs::discover(&prefs), &prefs, &self.root).err();
        self.choice = Selection::new(tool, &self.root, prefs);
        self.error = None;
        self.copied = None;
        cx.notify();
    }

    fn submit(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let result = self
            .workspace
            .update(cx, |ws, cx| ws.prepare_agent(&self.choice, open, self.remember, cx));
        match result {
            Ok(Ok(())) => window.close_dialog(cx),
            Ok(Err(message)) => {
                self.refresh(self.choice.target, cx);
                self.error = Some(message);
            }
            Err(_) => window.close_dialog(cx),
        }
    }

    fn copy(&mut self, settings: bool, cx: &mut Context<Self>) {
        let folder = self.root.to_string_lossy();
        let text = if settings {
            let executable = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("longhand"));
            self.choice
                .target
                .client(&self.choice.prefs)
                .snippet(&executable.to_string_lossy(), &folder)
        } else {
            folder.into_owned()
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = Some(if settings { "settings" } else { "path" });
        cx.notify();
    }

    fn settings(&self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = self.workspace.clone();
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| {
            workspace
                .update(cx, |ws, cx| ws.open_settings(Some("agents."), true, window, cx))
                .ok();
        });
    }
}

impl Render for Chooser {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let plan = &self.choice.plan;
        let tool = self.choice.target;
        let message = self
            .error
            .as_ref()
            .or_else(|| plan.as_ref().err())
            .or_else(|| self.unavailable.as_ref().filter(|_| tool.launchable()));
        let ready = self.unavailable.is_none() && plan.is_ok();
        v_flex().gap_3().text_sm()
            .child(v_flex().child(div().truncate().font_semibold().child(self.title.clone()))
                .child(div().text_xs().text_color(muted).truncate().child(self.root.display().to_string())))
            .child(h_flex().gap_2()
                .child(div().flex_1().min_w_0().debug_selector(|| "agent-target".into()).child(Select::new(&self.select)))
                .child(Button::new("agent-settings").small().ghost().label("Agent settings…")
                    .on_click(cx.listener(|this, _, w, cx| this.settings(w, cx)))))
            .when(ready, |body| body.child(
                Checkbox::new("agent-default").label("Make default").checked(self.remember)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| { this.remember = *checked; cx.notify(); }))))
            .when_some(plan.as_ref().ok(), |body, plan| {
                let changes = plan.changes().collect::<Vec<_>>();
                body.child(v_flex().gap_1().rounded_md().p_3().bg(cx.theme().muted)
                    .child(div().font_semibold().child(if changes.is_empty() { "Project files are ready" } else { "Files to add or update" }))
                    .children(changes.into_iter().map(|path| div().text_xs().child(path.to_owned())))
                    .when(!plan.customized_skills().is_empty(), |list| list.child("Your customized skills will stay as they are.")))
            })
            .child(tool.guidance(&self.choice.prefs))
            .when_some(message, |body, message| body.child(h_flex().gap_2()
                .child(div().flex_1().min_w_0().text_color(danger).child(message.clone()))
                .child(Button::new("agent-retry").small().label("Retry")
                    .on_click(cx.listener(move |this, _, _, cx| this.refresh(tool, cx))))))
            .child(h_flex().gap_1().flex_wrap()
                .child(div().debug_selector(|| "copy-agent-settings".into()).child(Button::new("copy-agent-settings").small().ghost()
                    .label(if self.copied == Some("settings") { "Settings copied" } else { "Copy MCP settings" })
                    .on_click(cx.listener(|this, _, _, cx| this.copy(true, cx)))))
                .child(Button::new("copy-agent-folder").small().ghost()
                    .label(if self.copied == Some("path") { "Path copied" } else { "Copy project path" })
                    .on_click(cx.listener(|this, _, _, cx| this.copy(false, cx)))))
            .child(div().text_xs().text_color(muted).child(
                "Open agent prepares the default tool in each project where you use it. External tools can edit files directly and may send text to their provider."))
            .child(h_flex().pt_2().gap_2().justify_end().flex_wrap()
                .child(Button::new("cancel-agent").ghost().label("Cancel").on_click(|_, window, cx| window.close_dialog(cx)))
                .child(div().debug_selector(|| "setup-agent".into()).child(
                    Button::new("setup-agent").label("Set up only").disabled(plan.is_err())
                        .on_click(cx.listener(|this, _, w, cx| this.submit(false, w, cx)))))
                .child(div().debug_selector(|| "launch-agent".into()).child(
                    Button::new("launch-agent").primary().label("Open").disabled(!ready)
                        .on_click(cx.listener(|this, _, w, cx| this.submit(true, w, cx))))))
    }
}
