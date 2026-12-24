//! Optional, debounced scene checks. Keep only the count in memory.
//! Opening it runs a fresh check over the current scene.

use std::time::Duration;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::rules::{self, Rules, Scope};

use super::{Panel, Workspace};

const SETTING: &str = "local-rules";

#[derive(Default)]
pub(in crate::workspace) struct Live {
    pub(super) panel: Option<WeakEntity<Panel>>,
    scheduled: Option<Task<()>>,
    status: Option<(Slug, String)>,
}

impl Workspace {
    pub(in crate::workspace) fn schedule_rules(&mut self, cx: &mut Context<Self>) {
        self.local_rules.status = None;
        self.local_rules.scheduled = None;
        if !self.check_on_pause() {
            return;
        }
        let Some(scene) = self.open_scene_id().cloned() else {
            return;
        };
        let root = self.project.root().to_path_buf();
        self.local_rules.scheduled = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(600)).await;
            let scope = Scope::Scene(scene.clone());
            let Ok(Ok(drafts)) = this.update(cx, |ws, cx| ws.rule_drafts(&scope, cx)) else {
                return;
            };
            let task = cx.background_spawn(async move {
                let result = rules::read(&root).and_then(|text| Rules::parse(&text.unwrap_or_default()));
                let label = match result {
                    Ok(rules) => {
                        let report = rules::matches(&rules, &drafts);
                        if report.problems.is_empty() {
                            match report.hits.len() {
                                1 => "Scene · 1 match".into(),
                                n => format!("Scene · {n} matches"),
                            }
                        } else {
                            "Scene · check rules".into()
                        }
                    }
                    Err(_) => "Scene · check rules".into(),
                };
                (drafts, label)
            });
            let (drafts, label) = task.await;
            // A replaced task is cancelled. Also check the actual document
            // in case the other pane now leads or a file changed on disk.
            this.update(cx, |ws, cx| {
                if ws.open_scene_id() == Some(&scene)
                    && let Some(editor) = ws.annotated_editor(cx)
                    && drafts.first().is_some_and(|d| d.prose == editor.read(cx).text(cx))
                {
                    ws.local_rules.status = Some((scene, label));
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    pub(in crate::workspace) fn refresh_rules(&mut self, cx: &mut Context<Self>) {
        self.schedule_rules(cx);
        if let Some(panel) = self.local_rules.panel.as_ref().and_then(WeakEntity::upgrade) {
            // Defer until the workspace is available for comparison.
            cx.defer(move |cx| {
                panel.update(cx, |panel, cx| {
                    if let Some(results) = &panel.results
                        && let Err(e) = panel.verify(results, cx)
                    {
                        panel.results = None;
                        panel.message = e;
                        panel.tab = super::Tab::Rules;
                        cx.notify();
                    }
                })
            });
        }
    }

    pub(in crate::workspace) fn rule_status(&self, cx: &Context<Self>) -> Option<Button> {
        if self.marks.clean_page || self.marks.hide_diagnostics {
            return None;
        }
        let (scene, label) = self.local_rules.status.as_ref()?;
        if self.open_scene_id() != Some(scene) {
            return None;
        }
        Some(
            Button::new("live-rules")
                .ghost()
                .xsmall()
                .label(label.clone())
                .tooltip("Local rules · Current scene only")
                .on_click(cx.listener(|ws, _, window, cx| {
                    let scope = ws.open_scene_id().cloned().map(Scope::Scene);
                    ws.open_editorial(crate::binder::Editorial::Rules, true, window, cx);
                    if let Some(panel) = ws.local_rules.panel.as_ref().and_then(WeakEntity::upgrade) {
                        window.defer(cx, move |window, cx| {
                            panel.update(cx, |p, cx| {
                                p.scope = scope;
                                p.run(window, cx);
                            })
                        });
                    }
                })),
        )
    }

    pub(super) fn check_on_pause(&self) -> bool {
        self.view_states.get(SETTING).and_then(|t| t.get("on-pause")).and_then(toml::Value::as_bool).unwrap_or(false)
    }

    pub(super) fn toggle_on_pause(&mut self, cx: &mut Context<Self>) {
        let enabled = !self.check_on_pause();
        self.view_states.entry(SETTING.into()).or_default().insert("on-pause".into(), enabled.into());
        self.persist_ui_state(cx);
        self.schedule_rules(cx);
        cx.notify();
    }
}
