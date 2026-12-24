//! On-demand local rules and prose statistics. Capture live text from
//! both panes. A report can only act on the revision that was scanned.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::input::TextareaState;
use gpui_kit::*;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use longhand_core::rules::{self, Draft, Location, Report, Rules, Scope};

use super::{Doc, Workspace};
use crate::binder::{BinderRef, Editorial};
use crate::picker::{Picker, PickerItem};

mod editor;
mod live;
mod phrase;
mod results;

pub(super) use live::Live;

actions!(workspace, [OpenRules]);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Rules,
    Matches,
    Totals,
    Words,
    Phrases,
    Neighbours,
    Sentences,
}

enum Action {
    Open,
    Suggest(String),
    Finding,
}

struct Results {
    report: Report,
    settings: Rules,
    drafts: Vec<Draft>,
    /// Exact file as previewed, including unsaved changes.
    input: String,
    frequencies: Vec<String>,
    phrases: Vec<String>,
    neighbours: Vec<String>,
}

impl Results {
    fn new(drafts: Vec<Draft>, settings: Rules, input: String) -> Self {
        let report = rules::scan(&settings, &drafts);
        let (mut phrases, mut frequencies): (Vec<_>, Vec<_>) =
            report.frequency.keys().cloned().partition(|word| word.contains(' '));
        for words in [&mut frequencies, &mut phrases] {
            words.sort_by_key(|word| std::cmp::Reverse(report.frequency.get(word).map_or(0, Vec::len)));
        }
        let mut neighbours: Vec<_> = report.neighbours.keys().cloned().collect();
        neighbours.sort_by_key(|word| std::cmp::Reverse(report.neighbours.get(word).map_or(0, Vec::len)));
        Self { report, settings, drafts, input, frequencies, phrases, neighbours }
    }

    fn current(&self, drafts: &[Draft]) -> bool {
        drafts.len() == self.drafts.len()
            && self
                .drafts
                .iter()
                .zip(drafts)
                .all(|(a, b)| a.scene == b.scene && a.chapter == b.chapter && a.book == b.book && a.prose == b.prose)
    }
}

pub(super) struct Panel {
    workspace: WeakEntity<Workspace>,
    root: PathBuf,
    input: Entity<TextareaState>,
    before: Option<String>,
    blocked: bool,
    scope: Option<Scope>,
    phrase: phrase::Phrase,
    advanced: bool,
    running: Option<Task<()>>,
    focus: FocusHandle,
    results: Option<Rc<Results>>,
    tab: Tab,
    selected: usize,
    message: String,
}

impl Workspace {
    pub(super) fn rules_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Panel> {
        let root = self.project.root().to_path_buf();
        let workspace = cx.entity().downgrade();
        let scope = self.editorial_source(cx).map(Scope::Scene);
        let panel = cx.new(|cx| Panel::new(root, workspace, scope, window, cx));
        let restored = panel.clone();
        let ws = cx.entity();
        // During session restore the lead document opens before its neighbour.
        cx.defer(move |cx| {
            if restored.read(cx).scope.is_none()
                && let Some(id) = ws.read(cx).editorial_source(cx)
            {
                restored.update(cx, |p, cx| {
                    p.scope = Some(Scope::Scene(id));
                    cx.notify();
                });
            }
        });
        self.local_rules.panel = Some(panel.downgrade());
        panel
    }

    pub(super) fn rule_from_style(
        &mut self,
        selected: String,
        scene: Option<longhand_core::Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = BinderRef::Editorial(Editorial::Rules);
        self.open_to_side(target.clone(), window, cx);
        if self.is_open(&target)
            && let Some(panel) = self.local_rules.panel.as_ref().and_then(WeakEntity::upgrade)
        {
            panel.update(cx, |p, cx| {
                if p.scope.is_none() {
                    p.scope = scene.map(Scope::Scene);
                }
                p.seed(selected, window, cx);
            });
        }
    }

    fn rule_drafts(&self, scope: &Scope, cx: &App) -> Result<Vec<Draft>, String> {
        let mut drafts = scope.drafts(&self.project).map_err(|e| e.to_string())?;
        for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
            if let (Some(scene), Doc::Scene(editor)) = (open.scene_id(), &open.doc)
                && let Some(draft) = drafts.iter_mut().find(|d| &d.scene == scene)
            {
                draft.prose = editor.read(cx).text(cx);
            }
        }
        Ok(drafts)
    }

    fn open_local_match(&mut self, at: &Location, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        self.open_scene_at(&at.scene, at.range.start, window, cx);
        if self.open_scene_id() != Some(&at.scene) {
            return;
        }
        let Some(editor) = self.annotated_editor(cx) else { return };
        if !at.current(&editor.read(cx).text(cx)) {
            return self.report("The passage changed. Run the rules again.".into(), cx);
        }
        editor.update(cx, |e, cx| e.select_range(at.range.clone(), window, cx));
        match action {
            Action::Open => {}
            Action::Finding => self.on_new_finding(&super::findings::NewFinding, window, cx),
            Action::Suggest(value) => {
                let mut note = Annotation::new(Kind::Suggestion, AUTHOR_HUMAN);
                note.replacement = Some(value);
                editor.update(cx, |e, cx| e.add_annotation(note, Some(at.range.clone()), cx));
            }
        }
    }

    fn scopes(&self) -> Vec<(Scope, PickerItem)> {
        let mut items = vec![(Scope::Project, PickerItem::new("Project").detail("All placed scenes"))];
        for section in &self.project.structure.sections {
            items.push((
                Scope::Section(section.id.clone()),
                PickerItem::new(section.title.clone()).detail(self.project.level_name(section)),
            ));
        }
        for scene in self.project.structure.scenes().cloned().chain(self.project.unplaced_scenes().into_iter().cloned())
        {
            if let Some(file) = self.project.scene(&scene) {
                items.push((
                    Scope::Scene(scene.clone()),
                    PickerItem::new(file.meta().title.clone()).detail(format!("Scene · {scene}")),
                ));
            }
        }
        items
    }
}

impl Panel {
    fn scopes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(choices) = self.workspace.update(cx, |ws, _| ws.scopes()) else {
            return;
        };
        let (scopes, items): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
        let this = cx.entity().downgrade();
        Picker::open(
            "Check a scene, section, book or project",
            items,
            move |index, window, cx| {
                let Some(scope) = scopes.get(index) else { return };
                // The panel may have closed with its picker.
                this.update(cx, |this, cx| {
                    this.scope = Some(scope.clone());
                    this.run(window, cx);
                })
                .ok();
            },
            window,
            cx,
        );
    }

    fn drafts(&self, cx: &mut App) -> Result<Vec<Draft>, String> {
        let scope = self.scope.as_ref().ok_or("Choose a scope before running the check.")?;
        self.workspace.update(cx, |ws, cx| ws.rule_drafts(scope, cx)).map_err(|e| e.to_string())?
    }

    fn run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.message.clear();
        self.selected = 0;
        self.results = None;
        self.running = None;
        self.tab = Tab::Rules;
        cx.notify();
        if self.blocked {
            self.message = "Couldn’t read the rules. Reopen Rules after checking the file.".into();
            return;
        }
        let input = match self.composed(cx) {
            Ok(text) => text,
            Err(error) => {
                self.message = error;
                return;
            }
        };
        let settings = match Rules::parse(&input) {
            Ok(rules) => rules,
            Err(e) => {
                self.message = e.to_string();
                return;
            }
        };
        let drafts = match self.drafts(cx) {
            Ok(drafts) => drafts,
            Err(e) => {
                self.message = e;
                return;
            }
        };
        let task = cx.background_spawn(async move { Results::new(drafts, settings, input) });
        self.focus.focus(window, cx);
        self.running = Some(cx.spawn(async move |this, cx| {
            let results = task.await;
            // Leaving the view drops the scan.
            this.update(cx, |this, cx| {
                this.running = None;
                if let Err(message) = this.verify(&results, cx) {
                    this.message = message;
                } else {
                    this.tab = if results.settings.rules.is_empty() { Tab::Totals } else { Tab::Matches };
                    this.message = results.report.problems.join("\n");
                    this.results = Some(Rc::new(results));
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn verify(&self, results: &Results, cx: &mut App) -> Result<(), String> {
        if self.composed(cx)? != results.input
            || !results.current(&self.drafts(cx)?)
            || rules::read(&self.root).map_err(|e| e.to_string())? != self.before
        {
            return Err("The draft or rules changed. Reopen and run the check again.".into());
        }
        Ok(())
    }

    /// A file could have changed in the watcher's debounce interval.
    fn verify_action(&self, results: &Results, window: &mut Window, cx: &mut App) -> Result<(), String> {
        self.workspace.update(cx, |ws, cx| ws.refresh_from_disk(window, cx)).map_err(|e| e.to_string())?;
        self.verify(results, cx)
    }

    fn go(&mut self, at: Location, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let Some(results) = &self.results else { return };
        if self.changed(cx) {
            self.message = "Save your rule edits before leaving for a scene.".into();
            return cx.notify();
        }
        if let Err(e) = self.verify_action(results, window, cx) {
            self.message = e;
            return cx.notify();
        }
        // The project may have closed.
        self.workspace.update(cx, |ws, cx| ws.open_local_match(&at, action, window, cx)).ok();
    }

    fn ignore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(results) = &self.results else { return };
        let Some(hit) = results.report.hits.get(self.selected) else {
            return;
        };
        if self.changed(cx) {
            self.message = "Save the rules first, then ignore the exception.".into();
            return cx.notify();
        }
        let Some(draft) = results.drafts.iter().find(|d| d.scene == hit.location.scene) else {
            return;
        };
        let result = self
            .verify_action(results, window, cx)
            .and_then(|()| Rules::with_exception(&results.input, hit, &draft.prose).map_err(|e| e.to_string()));
        match result {
            Ok(text) => {
                if self.write(&text, cx) {
                    self.input.update(cx, |input, cx| input.set_value(text, window, cx));
                    self.run(window, cx);
                }
            }
            Err(e) => self.message = e,
        }
        cx.notify();
    }
}
