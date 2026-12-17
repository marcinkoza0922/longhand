//! The reading page (`docs/design/ui/views/manuscript.md#reading`): a
//! chapter, a part or the whole manuscript, one scene after another as in
//! the editor, each under a quiet heading. The workspace supplies the editor
//! when the writer edits one scene in context.

pub mod blocks;
mod draft;
mod render;

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::{Project, Slug};

use self::blocks::Block;
use super::{MoveDown, MoveFirst, MoveLast, MovePageDown, MovePageUp, MoveUp, NextScene, OpenSelected, PreviousScene};
use crate::story::StoryEvent;
use crate::view_switcher::ManuscriptSwitcher;

pub const CONTEXT: &str = "ReadingPage";

/// How far a line's scroll moves.
const LINE: f32 = 56.;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Row {
    /// A part's or a chapter's title, so many sections in.
    Section { title: SharedString, depth: usize, style: Option<longhand_core::draft::Properties> },
    /// A scene's title.
    Scene { scene: usize, marker: Option<SharedString> },
    /// A paragraph of a scene.
    Text { scene: usize, block: usize },
}

impl Row {
    /// The scene it is part of, as an index.
    fn scene(&self) -> Option<usize> {
        match self {
            Self::Section { .. } => None,
            Self::Scene { scene, .. } | Self::Text { scene, .. } => Some(*scene),
        }
    }
}

struct Scene {
    id: Slug,
    title: SharedString,
    prose: String,
    blocks: Rc<Vec<Block>>,
}

pub struct ReadingView {
    focus: FocusHandle,
    switcher: Option<Entity<ManuscriptSwitcher>>,
    /// The section read; the whole manuscript if none.
    section: Option<Slug>,
    title: SharedString,
    words: usize,
    scenes: Vec<Scene>,
    styles: longhand_core::draft::Styles,
    rows: Vec<Row>,
    list: ListState,
    focus_mode: bool,
    /// A layout or focus change can rewrap paragraphs without resizing the pane.
    column: Pixels,
    spacing: crate::ui_state::Spacing,
}

impl EventEmitter<StoryEvent> for ReadingView {}

impl ReadingView {
    pub fn new(project: &Project, section: Option<Slug>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            focus: cx.focus_handle(),
            switcher: None,
            section,
            title: SharedString::default(),
            words: 0,
            scenes: Vec::new(),
            styles: Default::default(),
            rows: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(800.)),
            focus_mode: false,
            column: px(0.),
            spacing: crate::ui_state::Spacing::get(cx),
        };
        this.load(project);
        this
    }

    pub fn set_switcher(&mut self, switcher: Entity<ManuscriptSwitcher>) {
        self.switcher = Some(switcher);
    }

    pub fn set_focus_mode(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.focus_mode != on {
            self.focus_mode = on;
            cx.notify();
        }
    }

    /// The section it reads has this id now.
    pub fn set_section(&mut self, section: Slug) {
        self.section = Some(section);
    }

    /// The scene at the top of the page, if it has come to one.
    pub fn top_scene(&self) -> Option<&Slug> {
        let top = self.list.logical_scroll_top().item_ix;
        let ix = self.rows.iter().skip(top).find_map(Row::scene)?;
        self.scenes.get(ix).map(|scene| &scene.id)
    }

    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        let top = self.list.logical_scroll_top();
        let was = self.rows.get(top.item_ix).cloned();
        let scene = was.as_ref().and_then(Row::scene).and_then(|ix| self.scenes.get(ix)).map(|scene| scene.id.clone());
        let before = std::mem::take(&mut self.rows);
        self.load(project);
        // The same paragraph at the top, if it is still there.
        if before != self.rows {
            let now = scene.and_then(|id| self.scenes.iter().position(|scene| scene.id == id));
            let row = match (was, now) {
                (Some(Row::Text { block, .. }), Some(scene)) => self.row_of(scene, Some(block)),
                (Some(Row::Scene { .. }), Some(scene)) => self.row_of(scene, None),
                (Some(Row::Section { .. } | Row::Text { .. } | Row::Scene { .. }) | None, _) => None,
            };
            let item_ix = row.unwrap_or_else(|| top.item_ix.min(self.rows.len().saturating_sub(1)));
            self.list.reset(self.rows.len());
            self.list.scroll_to(ListOffset { item_ix, offset_in_item: top.offset_in_item });
        } else {
            self.list.remeasure();
        }
        cx.notify();
    }

    /// The row of a scene's paragraph, or of its title.
    fn row_of(&self, scene: usize, block: Option<usize>) -> Option<usize> {
        let title = self.rows.iter().position(|row| matches!(row, Row::Scene { scene: ix, .. } if *ix == scene));
        let wanted = block.map(|block| Row::Text { scene, block });
        wanted.and_then(|wanted| self.rows.iter().position(|row| *row == wanted)).or(title)
    }

    /// Scroll to a scene, unless some of it is on the page.
    pub fn reveal(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        let Some(ix) = self.scenes.iter().position(|s| s.id == *scene) else { return };
        let page = self.list.viewport_bounds();
        let seen = |row: usize| self.list.bounds_for_item(row).is_some_and(|b| b.intersects(&page));
        let on_page = self.rows.iter().enumerate().any(|(row, r)| r.scene() == Some(ix) && seen(row));
        if let Some(row) = self.row_of(ix, None).filter(|_| !on_page) {
            // With the titles of the chapter and the part it opens.
            let above = self.rows.iter().take(row).rev().take_while(|r| matches!(r, Row::Section { .. })).count();
            self.scroll_to_row(row - above, cx);
        }
    }

    fn scroll_to_row(&mut self, item_ix: usize, cx: &mut Context<Self>) {
        self.list.scroll_to(ListOffset { item_ix, offset_in_item: px(0.) });
        cx.notify();
    }

    /// Keep the page still if the edited paragraph is already visible.
    /// A long edit or a jump to the adjoining scene may have left it behind.
    pub fn continue_at(&mut self, id: &Slug, cursor: usize, cx: &mut Context<Self>) {
        let Some(ix) = self.scenes.iter().position(|s| s.id == *id) else { return };
        let Some(scene) = self.scenes.get(ix) else { return };
        let block = scene.blocks.partition_point(|block| block.start <= cursor).checked_sub(1);
        let Some(row) = self.row_of(ix, block) else { return };
        let page = self.list.viewport_bounds();
        if !self.list.bounds_for_item(row).is_some_and(|b| b.intersects(&page)) {
            self.scroll_to_row(row, cx);
        }
    }

    fn load(&mut self, project: &Project) {
        let mut kept: HashMap<Slug, Scene> = self.scenes.drain(..).map(|scene| (scene.id.clone(), scene)).collect();
        if self.styles != project.manifest.styles {
            self.styles.clone_from(&project.manifest.styles);
            kept.clear();
        }
        let structure = &project.structure;
        let range = match &self.section {
            Some(id) => structure.subtree(id).unwrap_or_default(),
            None => 0..structure.sections.len(),
        };
        let read: Vec<_> =
            structure.sections.iter().zip(structure.depths()).skip(range.start).take(range.len()).collect();
        let outermost = read.first().map_or(0, |(_, depth)| *depth);
        self.title = match (&self.section, read.first()) {
            (Some(_), Some((section, _))) => section.title.clone().into(),
            (None, _) if project.levels().manuscript().is_some() => format!("Project · {}", project.title()).into(),
            (Some(_), None) | (None, _) => project.title().to_owned().into(),
        };
        self.words = 0;
        self.rows.clear();
        for (section, depth) in read {
            let chapter = project.levels().is_lowest(&section.level);
            let first = section.scenes.iter().find(|id| project.scene(id).is_some_and(|s| !s.prose().trim().is_empty()));
            let opening = chapter.then(|| project.chapter_opening(section, first, true)).flatten();
            let title = opening.as_ref().map_or(&section.title, |o| &o.text);
            let style = opening.as_ref().and_then(|o| o.style()).cloned();
            self.rows.push(Row::Section { title: title.clone().into(), depth: depth - outermost, style });
            let book = project.manuscript_of(&section.id).map(|s| &s.id);
            let template = project.chapter_template(section);
            let mut written = false;
            for id in &section.scenes {
                let Some(scene) = project.scene(id) else { continue };
                self.words += project.scene_word_count(id);
                let blocks = match kept.remove(id) {
                    Some(old) if old.prose == scene.prose() => old.blocks,
                    Some(_) | None => Rc::new(blocks::formatted(scene.prose(),&self.styles)),
                };
                let ix = self.scenes.len();
                let marker = (written && !blocks.is_empty()).then(|| {
                    project.scene_marker(template, book, scene.meta()).unwrap_or_else(|| project.project_marker()).to_owned().into()
                });
                written |= !blocks.is_empty();
                self.rows.push(Row::Scene { scene: ix, marker });
                self.rows.extend((0..blocks.len()).map(|block| Row::Text { scene: ix, block }));
                let title = scene.meta().title.clone().into();
                self.scenes.push(Scene { id: id.clone(), title, prose: scene.prose().to_owned(), blocks });
            }
        }
        if self.list.item_count() != self.rows.len() {
            self.list.reset(self.rows.len());
        }
    }

    // ---- Moving through it ------------------------------------------------------------

    fn scroll(&self, by: f32, cx: &mut Context<Self>) {
        self.list.scroll_by(px(by));
        cx.notify();
    }

    /// Most of a page, so that the last lines are still there.
    fn page(&self) -> f32 {
        (self.list.viewport_bounds().size.height.as_f32() * 0.9).max(LINE)
    }

    /// To the title of the scene after this one, or of this one and then the
    /// one before.
    fn step_scene(&mut self, forward: bool, cx: &mut Context<Self>) {
        let top = self.list.logical_scroll_top();
        let title = |(ix, row): (usize, &Row)| matches!(row, Row::Scene { .. }).then_some(ix);
        let mut titles = self.rows.iter().enumerate().filter_map(title);
        let at = if forward {
            titles.find(|ix| *ix > top.item_ix)
        } else {
            let into = top.offset_in_item > px(0.);
            titles.rfind(|ix| *ix < top.item_ix || (into && *ix == top.item_ix)).or(Some(0))
        };
        if let Some(row) = at {
            self.scroll_to_row(row, cx);
        }
    }

    /// Open a scene at a place in it.
    fn open(&self, scene: usize, at: usize, cx: &mut Context<Self>) {
        if let Some(scene) = self.scenes.get(scene) {
            cx.emit(StoryEvent::OpenScene { scene: scene.id.clone(), at });
        }
    }

    /// Open the scene at the top of the page, at the paragraph there.
    fn open_top(&self, cx: &mut Context<Self>) {
        let top = self.list.logical_scroll_top().item_ix;
        let Some(row) = self.rows.iter().skip(top).find(|row| row.scene().is_some()) else { return };
        match row {
            Row::Text { scene, block } => {
                let blocks = self.scenes.get(*scene).map(|scene| scene.blocks.clone());
                let at = blocks.and_then(|blocks| blocks.get(*block).map(|block| block.source(0)));
                self.open(*scene, at.unwrap_or(0), cx);
            }
            Row::Scene { scene, .. } => self.open(*scene, 0, cx),
            Row::Section { .. } => {}
        }
    }

    fn actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &MoveUp, _, cx| this.scroll(-LINE, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.scroll(LINE, cx)))
            .on_action(cx.listener(|this, _: &MovePageUp, _, cx| this.scroll(-this.page(), cx)))
            .on_action(cx.listener(|this, _: &MovePageDown, _, cx| this.scroll(this.page(), cx)))
            .on_action(cx.listener(|this, _: &MoveFirst, _, cx| this.scroll_to_row(0, cx)))
            .on_action(cx.listener(|this, _: &MoveLast, _, cx| {
                this.list.scroll_to_end();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NextScene, _, cx| this.step_scene(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousScene, _, cx| this.step_scene(false, cx)))
            .on_action(cx.listener(|this, _: &OpenSelected, _, cx| this.open_top(cx)))
    }

    /// How far through it the page is, from 0 to 1; none if it is all in view.
    fn progress(&self) -> Option<f32> {
        let (max, at) = (self.list.max_offset_for_scrollbar().y, -self.list.scroll_px_offset_for_scrollbar().y);
        (max > px(0.)).then(|| (at / max).clamp(0., 1.))
    }
}

impl Focusable for ReadingView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{Project, ReadingView, Row, Slug};
    use gpui::{AppContext as _, TestAppContext};
    use longhand_core::templates::{Heading, Kind, Template};

    #[gpui::test]
    fn read_uses_the_opening_and_the_incoming_scene_even_after_a_gap(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Project::create(dir.path(), "Letters").unwrap();
        let chapter = p.structure.sections[0].id.clone();
        let start = p.structure.sections[0].scenes[0].clone();
        p.save_scene_prose(&start, "First.").unwrap();
        let template = Template { heading: Heading::Number, marker: Some("Wrong".into()), ..Default::default() };
        p.save_template(Kind::Chapter, Some(template), None, vec![]).unwrap();
        p.create_scene(&chapter, "Empty").unwrap();
        let id = Slug::new("emma").unwrap();
        let t = Template { id: id.clone(), name: "Emma".into(), marker: Some("◆".into()), ..Default::default() };
        p.save_template(Kind::Scene, Some(t), None, vec![]).unwrap();
        let last = p.create_scene_from_template(&chapter, 2, Some(id)).unwrap();
        p.save_scene_prose(&last, "Last.").unwrap();
        let view = cx.new(|cx| ReadingView::new(&p, Some(chapter), cx));
        view.read_with(cx, |view, _| {
            assert!(matches!(&view.rows[0], Row::Section { title, .. } if title == "1"));
            let marks: Vec<_> = view.rows.iter().filter_map(|r| match r {
                Row::Scene { marker: Some(m), .. } => Some(m.as_ref()),
                _ => None,
            }).collect();
            assert_eq!(marks, ["◆"]);
        });
    }
}
