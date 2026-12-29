//! One background scan per open note body, with only the latest edit waiting.

use gpui_kit::component::{ActiveTheme as _, input::TextDecoration};
use gpui_kit::*;
use longhand_core::markdown::web::{self, Format, Occurrence};

use super::{ProseKind, SceneEditor};

type Origin = (WeakEntity<crate::workspace::Workspace>, std::rc::Rc<std::cell::Cell<u64>>);

#[derive(Default)]
pub(super) struct Analysis {
    pub(super) previous_prose: Option<super::derived::Prose>,
    editor: Option<EntityId>,
    workspace: Option<Origin>,
    pub(super) pointer: Option<Point<Pixels>>,
    revision: u64,
    running: bool,
    pending: Option<(SharedString, Option<web::Input>)>,
    hits: std::sync::Arc<[Occurrence]>,
    // A backspace or undo can return to an identical buffer. Keep only
    // completed scans and require byte equality before reusing any ranges.
    recent: std::collections::VecDeque<(SharedString, std::sync::Arc<[Occurrence]>)>,
    painted: std::ops::Range<usize>,
    viewport: Option<(usize, u64, u64, u64)>,
    #[cfg(test)]
    scans: usize,
}

impl Analysis {
    fn hit_at(&self, at: usize) -> Option<&Occurrence> {
        let index = self.hits.partition_point(|hit| hit.range.start <= at);
        self.hits.get(index.checked_sub(1)?)
    }

    pub(super) fn allows_actions(&self, at: usize) -> bool {
        self.hit_at(at).is_some_and(|hit| at <= hit.range.end)
    }
}

impl SceneEditor {
    pub(crate) fn bookmark_revision(&self) -> Option<u64> {
        let web = self.web.as_ref()?;
        (!self.read_only && !self.repairing_page).then_some(web.revision)
    }

    pub(crate) fn enable_web(&mut self, workspace: Option<Origin>, cx: &mut Context<Self>) {
        self.web.get_or_insert_default().workspace = workspace;
        self.web.get_or_insert_default().editor = Some(cx.entity_id());
        self.scan_web(None, cx);
    }

    pub(crate) fn suspend_web(&mut self, cx: &mut Context<Self>) {
        if let Some(web) = &mut self.web {
            web.revision += 1;
            web.pending = None;
            web.hits = Default::default();
            web.recent.clear();
            web.painted = 0..0;
            web.viewport = None;
            self.restyle(cx);
        }
    }

    pub(super) fn web_format(&self) -> Format {
        match self.kind {
            ProseKind::Formatted => Format::Markdown,
            ProseKind::PlainText => Format::Literal,
        }
    }

    pub(super) fn scan_web(&mut self, input: Option<web::Input>, cx: &mut Context<Self>) {
        if self.repairing_page {
            return;
        }
        let Some(web) = &mut self.web else { return };
        web.revision += 1;
        web.hits = Default::default();
        web.painted = 0..0;
        web.viewport = None;
        web.pending = None;
        if let Some((_, hits)) = web.recent.iter().find(|(text, _)| text == &self.text) {
            web.hits = hits.clone();
            self.update_web_window(cx);
            return;
        }
        web.pending = Some((self.text.clone(), input));
        self.start_web_scan(cx);
    }

    fn start_web_scan(&mut self, cx: &mut Context<Self>) {
        let Some(web) = &mut self.web else { return };
        if web.running {
            return;
        }
        let Some((text, input)) = web.pending.take() else { return };
        web.running = true;
        #[cfg(test)]
        {
            web.scans += 1;
        }
        let revision = web.revision;
        let format = self.web_format();
        let task = cx.background_spawn(async move {
            let hits = match input {
                Some(input) => input.resolve(&text),
                None => web::occurrences(&text, format),
            };
            (text, std::sync::Arc::<[Occurrence]>::from(hits))
        });
        cx.spawn(async move |this, cx| {
            let (text, hits) = task.await;
            // A closed editor no longer needs the result.
            this.update(cx, |editor, cx| {
                let Some(web) = &mut editor.web else { return };
                web.running = false;
                if revision == web.revision {
                    web.hits = hits.clone();
                    web.recent.push_front((text, hits));
                    web.recent.truncate(2);
                    if editor.update_web_window(cx) {
                        editor.restyle(cx);
                        cx.notify();
                    }
                }
                editor.start_web_scan(cx);
            }).ok();
        }).detach();
    }

    // GPUI normalizes every decoration against the rope. Keep the complete
    // hit index for actions, but only submit marks near the viewport.
    pub(super) fn update_web_window(&mut self, cx: &App) -> bool {
        let Some(web) = &mut self.web else { return false };
        let hits = &web.hits;
        let range = if hits.len() <= 512 {
            0..hits.len()
        } else {
            let state = self.state.read(cx);
            let map = state.display_map();
            let top = -state.scroll_y_f64();
            let height = state.text_bounds().map_or(0., |bounds| crate::navigation::pixels(bounds.size.height));
            let line = state.line_height().map_or(1., crate::navigation::pixels).max(1.);
            let viewport = (map.version(), top.to_bits(), height.to_bits(), line.to_bits());
            if web.viewport == Some(viewport) {
                return false;
            }
            web.viewport = Some(viewport);
            let top_row = map.display_row_at_y(top.max(0.) / line);
            let bottom = map.display_row_at_y((top + height).max(0.) / line);
            let start = map.display_row_column_to_offset(top_row, 0);
            let end = map.display_row_column_to_offset(bottom, usize::MAX);
            let first = hits.partition_point(|hit| hit.range.end <= start);
            let last = hits.partition_point(|hit| hit.range.start < end);
            let visible = first..last.max(first);
            if !web.painted.is_empty() && web.painted.start <= visible.start
                && visible.end <= web.painted.end {
                return false;
            }
            first.saturating_sub(1)..(visible.end + 1).min(hits.len())
        };
        if range == web.painted {
            return false;
        }
        web.painted = range;
        true
    }

    pub(super) fn decorate_web(&self, decorations: &mut Vec<TextDecoration>, cx: &App) {
        let Some(web) = &self.web else { return };
        let style = HighlightStyle {
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                color: Some(cx.theme().blue.opacity(0.5)),
                wavy: false,
            }),
            ..Default::default()
        };
        let Some(hits) = web.hits.get(web.painted.clone()) else { return };
        decorations.extend(hits.iter().map(|hit| {
            let range = if hit.display.is_empty() { &hit.target.destination } else { &hit.display };
            TextDecoration::new(range.clone(), style)
        }));
    }

    #[cfg(test)]
    pub(crate) fn web_stats(&self) -> (usize, usize) {
        self.web.as_ref().map_or((0, 0), |web| (web.scans, web.hits.len()))
    }
}

use gpui_base::input::InputHitArea;
use super::links::{next_boundary, prev_boundary};

pub(crate) mod review;
mod edit;

actions!(scene_editor, [CopyWebAddress, OpenInBrowser, EditWebAddress]);

/// A menu can outlive its selection, editor or project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WebTarget {
    editor: EntityId,
    generation: u64,
    revision: u64,
    selection: (std::ops::Range<usize>, bool),
    occurrence: Occurrence,
}

#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = scene_editor, no_json, no_register)]
pub(super) struct CopyFromMenu(pub WebTarget);

#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = scene_editor, no_json, no_register)]
pub(super) struct OpenFromMenu(pub WebTarget);

#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = scene_editor, no_json, no_register)]
pub(super) struct EditFromMenu(pub WebTarget);

impl SceneEditor {
    fn character_at(&self, position: Point<Pixels>, cx: &App) -> Option<usize> {
        let state = self.state.read(cx);
        let hit = state.hit_test(position)?;
        let InputHitArea::Text { offset, .. } = hit.area else { return None };
        if hit.spacer {
            return None;
        }
        let before = prev_boundary(&self.text, offset)..offset;
        let after = offset..next_boundary(&self.text, offset);
        [after, before].into_iter().find_map(|range| {
            let bounds = state.range_to_bounds(&range)?;
            (!range.is_empty() && bounds.contains(&position) && position.x < bounds.right())
                .then_some(range.start)
        })
    }

    pub(crate) fn web_target(&self, pointer: Option<Point<Pixels>>, cx: &App) -> Option<WebTarget> {
        let at = match pointer {
            Some(position) => self.character_at(position, cx)?,
            None => self.selection(cx).start,
        };
        self.web_target_at(at, pointer.is_some(), cx)
    }

    fn web_target_at(&self, at: usize, character: bool, cx: &App) -> Option<WebTarget> {
        let web = self.web.as_ref()?;
        if self.read_only { return None; }
        let selections = self.state.read(cx).selections();
        let [selection] = selections.as_slice() else { return None };
        let range = &selection.0;
        let hit = web.hit_at(at)?;
        if range.start < hit.range.start || range.end > hit.range.end
            || (character && !hit.range.contains(&at)) {
            return None;
        }
        let generation = match &web.workspace {
            Some((_, generation)) => generation.get(),
            None => 0,
        };
        Some(WebTarget {
            editor: web.editor?,
            generation,
            revision: web.revision,
            selection: selection.clone(),
            occurrence: hit.clone(),
        })
    }

    fn live_address(&self, target: &WebTarget, cx: &App) -> Option<longhand_core::web::WebAddress> {
        let (ws, _) = self.web.as_ref()?.workspace.as_ref()?;
        let ws = ws.upgrade()?;
        let ws = ws.read(cx);
        if !ws.is_web_page(target.editor, target.generation, cx) {
            return None;
        }
        let path = ws.open_note_path()?;
        let hit = self.web_target_at(target.occurrence.range.start, true, cx)?;
        if &hit != target
            || self.text.as_ref() != self.text(cx)
            || ws.project.check_note_on_disk(path).is_err() {
            return None;
        }
        longhand_core::web::WebAddress::parse(hit.occurrence.target.address.supplied()).ok()
    }

    pub(crate) fn copy_web(&self, target: &WebTarget, cx: &mut App) {
        if let Some(address) = self.live_address(target, cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(address.supplied().to_owned()));
        }
    }

    pub(super) fn web_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div.on_action(cx.listener(|this, _: &OpenInBrowser, window, cx| {
            if this.text_focused(window, cx) && let Some(target) = this.web_target(None, cx) {
                this.review_web(&target, window, cx);
            }
        })).on_action(cx.listener(|this, action: &OpenFromMenu, window, cx| {
            this.review_web(&action.0, window, cx);
        })).on_action(cx.listener(|this, _: &CopyWebAddress, window, cx| {
            if this.text_focused(window, cx) && let Some(target) = this.web_target(None, cx) {
                this.copy_web(&target, cx);
            }
        })).on_action(cx.listener(|this, action: &CopyFromMenu, _, cx| {
            this.copy_web(&action.0, cx);
        })).on_action(cx.listener(|this, _: &EditWebAddress, window, cx| {
            if this.text_focused(window, cx) && let Some(target) = this.web_target(None, cx) {
                this.edit_web(&target, window, cx);
            }
        })).on_action(cx.listener(|this, action: &EditFromMenu, window, cx| {
            this.edit_web(&action.0, window, cx);
        }))
    }
}
