//! The split view (`docs/design/import-export/import.md`, "DOCX, ODT or Markdown"): a
//! manuscript read into blocks, the rules that split it on the left, and
//! the chapters and scenes they make on the right, split again whenever a
//! rule changes (`split::split` is fast, so there's no debounce).
//!
//! It opens on the welcome screen or in the editor area. The rules start
//! from `split::guess_rules`. **Import** and **Cancel** are events for the
//! app (a new novel) or the workspace (more chapters).
//!
//! Keyboard: Tab moves through the rules and the buttons; Enter imports
//! (a focused control gets it first), Ctrl+Enter imports from anywhere,
//! Escape cancels (in the pattern field, it leaves the field). Up and Down
//! scroll the result, Page Up and Page Down by a screen, Home and End to
//! the ends. Those bindings are the view's, so they'd win over a focused
//! checkbox's or radio's own keys: their handlers pass the key on
//! (`cx.propagate`) unless the view itself has focus, and Ctrl+Alt+F goes
//! to the pattern field, a step from the chapter rule's radios.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::import::ImportPlan;
use longhand_core::import::split::{self, ChapterRule, SourceDoc, SplitRules};
use longhand_core::levels::Levels;

use super::heading;
use crate::sheet::tab_moves_focus;
use crate::workspace::format_count;

mod batch;
mod result;
pub(crate) use batch::Source;
use batch::{Batch, Split};
use gpui_kit::prelude::FluentBuilder as _;

pub const CONTEXT: &str = "ImportView";

/// The pattern offered when the guess isn't one.
const DEFAULT_PATTERN: &str = "Chapter #";
/// Words of each scene shown.
const FIRST_WORDS: usize = 14;
const RULES_WIDTH: f32 = 320.;
const RESULT_WIDTH: f32 = 760.;
/// Scrolled by Up and Down.
const LINE: f32 = 40.;

actions!(
    import_view,
    [
        /// Add the chapters and scenes shown to the project.
        Import,
        /// Close the split view without importing.
        Cancel,
        /// Enter: import, unless a control (a checkbox, a button) has the
        /// keyboard, which then gets the key.
        Confirm,
        /// Go to the rules.
        FocusRules,
        /// Leave the pattern field for the view, so the view's keys apply.
        LeaveField,
        ScrollUp,
        ScrollDown,
        ScrollPageUp,
        ScrollPageDown,
        ScrollToTop,
        ScrollToBottom,
    ]
);

/// What starts a chapter, as the view offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChapterKind {
    Heading1,
    Heading2,
    Pattern,
}

impl ChapterKind {
    const ALL: [Self; 3] = [Self::Heading1, Self::Heading2, Self::Pattern];

    fn label(self) -> &'static str {
        match self {
            Self::Heading1 => "A level-1 heading",
            Self::Heading2 => "A level-2 heading",
            Self::Pattern => "A line matching a pattern",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportViewEvent {
    Import,
    Cancel,
}

pub struct ImportView {
    /// The manuscript's file name, "Draft.docx".
    name: String,
    pub(crate) destination: Option<String>,
    batch: Batch,
    chapter: ChapterKind,
    pattern: Entity<InputState>,
    scene_at_breaks: bool,
    scene_at_headings: bool,
    scene_at_page_breaks: bool,
    /// What the rules make of the manuscript now.
    plan: ImportPlan,
    new_project: bool,
    levels: Levels,
    focus: FocusHandle,
    rules_scroll: ScrollHandle,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ImportViewEvent> for ImportView {}

impl ImportView {
    /// Without an open project's levels, preview a new novel with the defaults.
    pub fn new(
        name: String,
        doc: SourceDoc,
        levels: Option<Levels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::from_sources(name.clone(), vec![Source { name, result: Ok(doc) }], levels, true, window, cx)
    }

    pub(crate) fn from_sources(
        name: String,
        sources: Vec<Source>,
        levels: Option<Levels>,
        chapters: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let rules =
            sources.iter().find_map(|source| source.result.as_ref().ok()).map(split::guess_rules).unwrap_or_default();
        let batch = Batch::new(sources, if chapters { Split::Chapters } else { Split::Together }, window, cx);
        let pattern_text = match &rules.chapter {
            ChapterRule::Pattern(p) => p.clone(),
            ChapterRule::Heading(_) => DEFAULT_PATTERN.to_owned(),
        };
        let pattern = cx.new(|cx| InputState::new(window, cx).placeholder(DEFAULT_PATTERN).default_value(pattern_text));
        let subscription = cx.subscribe_in(&pattern, window, |this, input, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                // Typing a pattern chooses it.
                if input.read(cx).focus_handle(cx).is_focused(window) {
                    this.chapter = ChapterKind::Pattern;
                }
                this.resplit(cx);
            }
        });
        let mut this = Self {
            name,
            destination: None,
            batch,
            chapter: ChapterKind::Heading1,
            pattern,
            scene_at_breaks: rules.scene_at_breaks || !chapters,
            scene_at_headings: rules.scene_at_headings,
            scene_at_page_breaks: rules.scene_at_page_breaks,
            plan: ImportPlan::default(),
            new_project: levels.is_none(),
            levels: levels.unwrap_or_default(),
            focus: cx.focus_handle(),
            rules_scroll: ScrollHandle::new(),
            scroll: ScrollHandle::new(),
            _subscriptions: vec![subscription],
        };
        this.chapter = match rules.chapter {
            ChapterRule::Heading(2) => ChapterKind::Heading2,
            ChapterRule::Heading(_) => ChapterKind::Heading1,
            ChapterRule::Pattern(_) => ChapterKind::Pattern,
        };
        this.plan = this.batch.plan(&this.rules(cx), cx);
        this
    }

    /// What the rules make of the manuscript.
    pub fn plan(&self) -> &ImportPlan {
        &self.plan
    }

    /// The rules as set in the view.
    pub fn rules(&self, cx: &App) -> SplitRules {
        let chapter = match self.chapter {
            ChapterKind::Heading1 => ChapterRule::Heading(1),
            ChapterKind::Heading2 => ChapterRule::Heading(2),
            ChapterKind::Pattern => ChapterRule::Pattern(self.pattern.read(cx).value().trim().to_owned()),
        };
        SplitRules {
            chapter,
            scene_at_breaks: self.scene_at_breaks,
            scene_at_headings: self.scene_at_headings,
            scene_at_page_breaks: self.scene_at_page_breaks,
            parts: !self.levels.divisions().is_empty(),
        }
    }

    /// Set every rule, as the writer would in the view.
    #[cfg(test)]
    pub fn set_rules(&mut self, rules: &SplitRules, window: &mut Window, cx: &mut Context<Self>) {
        self.chapter = match &rules.chapter {
            ChapterRule::Heading(2) => ChapterKind::Heading2,
            ChapterRule::Heading(_) => ChapterKind::Heading1,
            ChapterRule::Pattern(p) => {
                let p = p.clone();
                self.pattern.update(cx, |input, cx| input.set_value(p, window, cx));
                ChapterKind::Pattern
            }
        };
        self.scene_at_breaks = rules.scene_at_breaks;
        self.scene_at_headings = rules.scene_at_headings;
        self.scene_at_page_breaks = rules.scene_at_page_breaks;
        self.resplit(cx);
    }

    fn set_chapter(&mut self, kind: ChapterKind, cx: &mut Context<Self>) {
        self.chapter = kind;
        self.resplit(cx);
    }

    /// Split the manuscript again by the rules as they are now.
    fn resplit(&mut self, cx: &mut Context<Self>) {
        self.plan = self.batch.plan(&self.rules(cx), cx);
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    // ---- Actions --------------------------------------------------------

    fn on_import(&mut self, _: &Import, _: &mut Window, cx: &mut Context<Self>) {
        if self.ready() {
            cx.emit(ImportViewEvent::Import);
        }
    }

    /// Whether the view itself has the keyboard, not one of its controls:
    /// a checkbox, a radio or a button handles Enter, Space and the arrows
    /// itself, so those keys are theirs when they have it.
    fn has_keys(&self, window: &Window, cx: &mut Context<Self>) -> bool {
        let own = self.focus.is_focused(window);
        if !own {
            cx.propagate();
        }
        own
    }

    fn on_confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_keys(window, cx) {
            self.on_import(&Import, window, cx);
        }
    }

    fn on_cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(ImportViewEvent::Cancel);
    }

    /// Focus a visible input without changing the selected split.
    fn on_focus_rules(&mut self, _: &FocusRules, window: &mut Window, cx: &mut Context<Self>) {
        let input = if self.plan.flat { self.batch.title() } else { Some(&self.pattern) };
        if let Some(input) = input {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
    }

    fn on_leave_field(&mut self, _: &LeaveField, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }

    fn scroll_by(&mut self, dy: f32, cx: &mut Context<Self>) {
        let max = self.scroll.max_offset().y.as_f32();
        let y = (self.scroll.offset().y.as_f32() - dy).clamp(-max, 0.);
        self.scroll.set_offset(point(px(0.), px(y)));
        cx.notify();
    }

    fn page(&self) -> f32 {
        (self.scroll.bounds().size.height.as_f32() - LINE).max(LINE)
    }

    fn on_scroll_up(&mut self, _: &ScrollUp, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_keys(window, cx) {
            self.scroll_by(-LINE, cx);
        }
    }

    fn on_scroll_down(&mut self, _: &ScrollDown, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_keys(window, cx) {
            self.scroll_by(LINE, cx);
        }
    }

    fn on_page_up(&mut self, _: &ScrollPageUp, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_keys(window, cx) {
            self.scroll_by(-self.page(), cx);
        }
    }

    fn on_page_down(&mut self, _: &ScrollPageDown, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_keys(window, cx) {
            self.scroll_by(self.page(), cx);
        }
    }

    fn on_top(&mut self, _: &ScrollToTop, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_keys(window, cx) {
            self.scroll_by(f32::NEG_INFINITY, cx);
        }
    }

    fn on_bottom(&mut self, _: &ScrollToBottom, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_keys(window, cx) {
            self.scroll_by(f32::INFINITY, cx);
        }
    }

    // ---- Rendering ------------------------------------------------------

    fn render_rules(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let note = |text: &'static str| div().text_xs().text_color(muted).child(text);
        let selected = ChapterKind::ALL.iter().position(|k| *k == self.chapter);
        let chapters = RadioGroup::vertical("import-chapter")
            .selected_index(selected)
            .children(
                ChapterKind::ALL
                    .map(|kind| Radio::new(SharedString::from(format!("import-chapter-{kind:?}"))).label(kind.label())),
            )
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                if let Some(kind) = ChapterKind::ALL.get(*ix) {
                    this.set_chapter(*kind, cx);
                }
            }));
        let pattern = v_flex()
            .pl(px(26.))
            .gap_1()
            .child(Input::new(&self.pattern).small())
            .child(note("# stands for a number: “Chapter #” finds Chapter 12, Chapter XII and Chapter Twelve."));
        let heading_rule = if self.plan.flat {
            "A heading"
        } else {
            match self.chapter {
                ChapterKind::Heading1 => "A level-2 heading",
                ChapterKind::Heading2 => "A level-3 heading",
                ChapterKind::Pattern => "A heading",
            }
        };
        let check = |id: &'static str, label: &'static str, checked: bool, set: fn(&mut Self, bool)| {
            Checkbox::new(id).label(label).checked(checked).on_click(cx.listener(move |this, checked: &bool, _, cx| {
                set(this, *checked);
                this.resplit(cx);
            }))
        };
        let scenes = v_flex()
            .gap_2()
            .child(check("import-breaks", "A scene-break line", self.scene_at_breaks, |this, on| {
                this.scene_at_breaks = on
            }))
            .child(div().pl(px(26.)).child(note("***, * * *, # or a short centered line of symbols")))
            .child(check("import-headings", heading_rule, self.scene_at_headings, |this, on| {
                this.scene_at_headings = on
            }))
            .child(div().pl(px(26.)).child(note("Its text is the scene's title")))
            .child(check("import-page-breaks", "A page break", self.scene_at_page_breaks, |this, on| {
                this.scene_at_page_breaks = on
            }));
        let scenes_count = self.plan.scene_count();
        let import_label = match scenes_count {
            _ if self.new_project => "Create project…".to_owned(),
            _ if self.plan.flat => "Import".to_owned(),
            0 => "Import".to_owned(),
            1 => "Import 1 scene".to_owned(),
            n => format!("Import {} scenes", format_count(n)),
        };
        let buttons = h_flex()
            .gap_2()
            .justify_end()
            .child(
                Button::new("import-cancel")
                    .label("Cancel")
                    .tooltip(crate::keys::tooltip("Close without importing", &Cancel, cx))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ImportViewEvent::Cancel))),
            )
            .child(
                Button::new("import-ok")
                    .primary()
                    .label(import_label)
                    .disabled(!self.ready())
                    .tooltip(match scenes_count {
                        _ if !self.batch.valid() => "Remove unreadable files before importing".into(),
                        0 => "There are no scenes to import yet".into(),
                        _ if self.new_project => {
                            crate::keys::tooltip("Choose a folder for the new project", &Import, cx)
                        }
                        _ => crate::keys::tooltip("Add the documents shown", &Import, cx),
                    })
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ImportViewEvent::Import))),
            );
        let rules = v_flex()
            .gap_4()
            .when(!self.new_project, |v| v.child(self.file_controls(cx)))
            .when(!self.plan.flat, |v| v.child(v_flex().gap_2().child(heading("Chapters start at", cx)).child(chapters).child(pattern)))
            .when(self.batch.split != Split::Together, |v| v.child(v_flex().gap_2().child(heading("Scenes start at", cx)).child(scenes)))
            .child(note(if self.plan.flat {
                "Your original files stay unchanged."
            } else if self.new_project {
                "Choose where to save the new project once the chapters look right. Your original file stays as it is."
            } else {
                "Chapter titles come from the line that starts them. A scene without a heading is called after its chapter."
            }));
        v_flex()
            .w(px(RULES_WIDTH))
            .flex_none()
            .h_full()
            .p_4()
            .gap_4()
            .border_r_1()
            .border_color(border)
            .child(
                div()
                    .id("import-rules")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.rules_scroll)
                    .child(rules.pr_3())
                    .vertical_scrollbar(&self.rules_scroll),
            )
            .child(buttons.flex_none().debug_selector(|| "import-buttons".into()))
    }

    fn render_result(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("import-result")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(h_flex().w_full().justify_center().child(result::column(self, cx)))
            .vertical_scrollbar(&self.scroll)
    }
}

impl Focusable for ImportView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ImportView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        tab_moves_focus(
            h_flex()
                .id("import-view")
                .key_context(CONTEXT)
                // A tab stop, so Tab goes from the view into the rules.
                .track_focus(&self.focus.clone().tab_stop(true))
                .size_full()
                .on_action(cx.listener(Self::on_import))
                .on_action(cx.listener(Self::on_confirm))
                .on_action(cx.listener(Self::on_cancel))
                .on_action(cx.listener(Self::on_focus_rules))
                .on_action(cx.listener(Self::on_leave_field))
                .on_action(cx.listener(Self::on_scroll_up))
                .on_action(cx.listener(Self::on_scroll_down))
                .on_action(cx.listener(Self::on_page_up))
                .on_action(cx.listener(Self::on_page_down))
                .on_action(cx.listener(Self::on_top))
                .on_action(cx.listener(Self::on_bottom))
                .child(self.render_rules(cx))
                .child(self.render_result(cx)),
        )
    }
}
