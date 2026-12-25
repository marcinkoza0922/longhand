//! Prepare an external tool for this project and hand it off to the desktop.
//! Only an explicit Open may start a process.

use std::path::Path;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, IconName, Sizable as _, h_flex};
use gpui_kit::*;
use longhand_core::generated::AgentSetup;

use super::{SaveState, Workspace};
use crate::config::Config;
use crate::launcher::{self, Preferences, Programs, Target};
use crate::settings::{ConfigSource, SettingsSource as _};

mod dialog;
#[cfg(test)]
mod tests;

actions!(workspace, [OpenAgent, ChooseAgent, OpenAgentInstructions]);

fn preferences(cx: &App) -> Preferences {
    cx.try_global::<Config>().map(|c| c.agents.clone()).unwrap_or_default()
}

struct Selection {
    target: Target,
    prefs: Preferences,
    plan: Result<AgentSetup, String>,
}

impl Selection {
    fn new(target: Target, root: &Path, prefs: Preferences) -> Self {
        let plan = AgentSetup::preview(root, target.client(&prefs)).map_err(|e| e.to_string());
        Self { target, prefs, plan }
    }
}

impl Workspace {
    pub(super) fn agent_button(&self, window: &Window, cx: &App) -> Option<impl IntoElement + use<>> {
        let prefs = cx.try_global::<Config>().map(|config| &config.agents);
        if prefs.is_some_and(|p| p.hide_button)
            || matches!(self.pane.save_state, SaveState::Conflict | SaveState::Failed(_))
            || window.viewport_size().width < window.rem_size() * 42.
        {
            return None;
        }
        let label = prefs
            .and_then(|p| p.default.as_deref())
            .and_then(Target::find)
            .map_or_else(|| "Choose an agent".to_owned(), |t| format!("Open {}", t.label));
        let tip = format!("{label} in {}", self.project.title());
        Some(
            h_flex()
                .flex_none()
                .child(
                    div().debug_selector(|| "open-agent".into()).child(
                        Button::new("open-agent")
                            .ghost()
                            .xsmall()
                            .label("Open agent")
                            .disabled(self.agent_launching)
                            .tooltip(crate::keys::tooltip(&tip, &OpenAgent, cx))
                            .on_click(|_, window, cx| window.dispatch_action(OpenAgent.boxed_clone(), cx)),
                    ),
                )
                .child(
                    div().debug_selector(|| "choose-agent".into()).child(
                        Button::new("choose-agent")
                            .ghost()
                            .xsmall()
                            .icon(IconName::ChevronDown)
                            .accessibility_label("Choose agent")
                            .disabled(self.agent_launching)
                            .tooltip(crate::keys::tooltip("Choose agent…", &ChooseAgent, cx))
                            .on_click(|_, window, cx| window.dispatch_action(ChooseAgent.boxed_clone(), cx)),
                    ),
                ),
        )
    }

    pub(super) fn on_open_agent_instructions(
        &mut self,
        _: &OpenAgentInstructions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_novel_settings(Some("Agent instructions"), None, window, cx);
    }

    pub(super) fn on_choose_agent(&mut self, _: &ChooseAgent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.agent_launching {
            self.choose_agent(None, window, cx);
        }
    }

    pub(super) fn on_open_agent(&mut self, _: &OpenAgent, window: &mut Window, cx: &mut Context<Self>) {
        if self.agent_launching {
            return;
        }
        let prefs = preferences(cx);
        let Some(target) = prefs.default.as_deref().and_then(Target::find) else {
            self.choose_agent(None, window, cx);
            return;
        };
        let choice = Selection::new(target, self.project.root(), prefs);
        if let Err(message) = self.prepare_agent(&choice, true, false, cx) {
            self.choose_agent(Some(message), window, cx);
        }
    }

    fn prepare_agent(
        &mut self,
        choice: &Selection,
        open: bool,
        remember: bool,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.agent_launching {
            return Err("An agent is already starting.".into());
        }
        let plan = choice.plan.as_ref().map_err(Clone::clone)?;
        if !plan.matches_project(&self.project) || choice.prefs != preferences(cx) {
            return Err("The project or agent settings changed. Close this dialog and choose again.".into());
        }
        let target = choice.target;
        let command = open
            .then(|| target.command(&Programs::discover(&choice.prefs), &choice.prefs, self.project.root()))
            .transpose()?;
        self.save_both(cx)?;
        let result = plan.apply();
        if plan.changes().next().is_some() {
            self.schedule_commit(cx);
        }
        result.map_err(|e| e.to_string())?;
        let Some(command) = command else {
            self.report_info(format!("Prepared files for {}", target.label).into(), None, cx);
            return Ok(());
        };
        let mut child = launcher::spawn(command)?;
        self.agent_launching = true;
        cx.notify();
        let initial = choice.prefs.default.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(350)).await;
            let result = child.try_wait();
            if !matches!(result, Ok(Some(_))) {
                std::thread::spawn(move || {
                    // The external session may outlive this project.
                    child.wait().ok();
                });
            }
            this.update(cx, |ws, cx| {
                ws.agent_launching = false;
                cx.notify();
                match result {
                    Ok(Some(status)) if !status.success() => ws.report(
                        format!("{} stopped ({status}). Use Choose agent… to try again.", target.label).into(),
                        cx,
                    ),
                    Err(error) => ws.report(format!("Couldn’t check {}. {error}", target.label).into(), cx),
                    Ok(_) => {
                        if remember
                            && preferences(cx).default == initial
                            && let Err(error) = ConfigSource.write("agents.default", Some(target.id.into()), cx)
                        {
                            ws.report(format!("Couldn’t save the default agent. {error}").into(), cx);
                        }
                    }
                }
            })
            .ok();
        })
        .detach();
        Ok(())
    }
}
