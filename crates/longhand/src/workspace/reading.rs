//! Edit one scene between the end and opening of its neighbours in Read.
//! Keep the reading list parked at its paragraph, and give the scene its
//! usual pane, editor, annotations, undo history and save checks.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::text::scene_edge;

use super::Workspace;
use super::pane::Pane;
use crate::binder::BinderRef;
use crate::editor::{TEXT_PADDING, prose_column_width, prose_font, prose_size};
use crate::manuscript::ManuscriptDoc;
use crate::manuscript::reading::blocks::{self, BlockKind};
use crate::story::toolbar::header;

actions!(workspace, [ContinueReading, EditPreviousScene, EditNextScene]);

impl Workspace {
    pub(super) fn reading_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(Self::on_continue_reading))
            .on_action(cx.listener(Self::on_reader))
            .on_action(cx.listener(|this, _: &EditPreviousScene, window, cx| this.edit_adjacent(false, window, cx)))
            .on_action(cx.listener(|this, _: &EditNextScene, window, cx| this.edit_adjacent(true, window, cx)))
    }

    pub(super) fn edit_while_reading(&mut self, scene: &Slug, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.pane.reading.clone().or_else(|| self.pane.target().cloned());
        let beside = self.is_beside(&BinderRef::Scene(scene.clone()));
        self.open_scene_at(scene, at, window, cx);
        // If the scene is already beside Read both are visible as they are.
        if !beside && self.open_scene_id() == Some(scene) {
            self.pane.reading = page;
            cx.notify();
        }
    }

    fn on_continue_reading(&mut self, _: &ContinueReading, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.pane.reading.clone() else {
            return self.report("Open a scene from Read first.".into(), cx);
        };
        let (Some(id), Some(editor)) = (self.open_scene_id().cloned(), self.annotated_editor()) else { return };
        let cursor = editor.read(cx).cursor(cx);
        if !self.exists(&page) {
            self.pane.reading = None;
            return self.report("The section you were reading is gone.".into(), cx);
        }
        self.open_item(page, true, window, cx);
        if let Some(ManuscriptDoc::Reading(view)) = self.manuscript() {
            view.update(cx, |view, cx| view.continue_at(&id, cursor, cx));
        }
    }

    fn adjacent<'a>(&'a self, pane: &Pane) -> Option<(Option<&'a Slug>, Option<&'a Slug>)> {
        let scene = pane.open.as_ref()?.scene_id()?;
        let order = &self.project.structure;
        let sections = if let BinderRef::Section(id) = pane.reading.as_ref()? {
            order.sections.get(order.subtree(id)?)?
        } else {
            order.sections.as_slice()
        };
        let mut scenes = sections.iter().flat_map(|section| &section.scenes);
        let mut previous = None;
        while let Some(id) = scenes.next() {
            if id == scene {
                return Some((previous, scenes.next()));
            }
            previous = Some(id);
        }
        None
    }

    fn edit_adjacent(&mut self, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane.reading.is_none() {
            return self.report("Open a scene from Read first.".into(), cx);
        }
        let adjacent = self.adjacent(&self.pane).and_then(|(before, after)| if next { after } else { before });
        let Some(id) = adjacent.cloned() else {
            let message = if next { "No next scene." } else { "No previous scene." };
            return self.report(message.into(), cx);
        };
        let Some(scene) = self.project.scene(&id) else { return };
        let at = scene_edge(scene.prose(), next).map_or(0, |range| if next { range.start } else { range.end });
        self.edit_while_reading(&id, at, window, cx);
    }

    pub(super) fn reading_context(
        &self, pane: &Pane, editor: AnyElement, window: &Window, cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(page) = &pane.reading else { return editor };
        let width = prose_column_width(self.in_focus_mode(), window, cx);
        let (before, after) = self.adjacent(pane).unwrap_or_default();
        let title = if let BinderRef::Section(_) = page {
            self.title_of(page).unwrap_or_default()
        } else {
            self.project.title().to_owned()
        };
        let header = header(cx)
            .items_center()
            .child(div().text_sm().flex_1().min_w_0().truncate().child(format!("Read · {title}")))
            .child(
                div().debug_selector(|| "continue-reading".into()).child(
                    Button::new("continue-reading")
                        .outline()
                        .small()
                        .label("Continue reading")
                        .tooltip(crate::keys::tooltip("Continue reading", &ContinueReading, cx))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.on_continue_reading(&ContinueReading, window, cx)),
                        ),
                ),
            );
        v_flex()
            .size_full()
            .child(header)
            .children(before.and_then(|id| self.adjoining_paragraph(id, false, width, cx)))
            .child(div().flex_1().min_h_0().child(editor))
            .children(after.and_then(|id| self.adjoining_paragraph(id, true, width, cx)))
            .into_any_element()
    }

    /// Clip a long paragraph at the far edge, away from the transition.
    fn adjoining_paragraph(&self, id: &Slug, next: bool, width: Pixels, cx: &mut Context<Self>) -> Option<AnyElement> {
        let scene = self.project.scene(id)?;
        let line = scene_edge(scene.prose(), next).and_then(|range| scene.prose().get(range));
        let block = blocks::formatted(line.unwrap_or_default(), &self.project.manifest.styles).pop();
        let label = if next { "reading-next" } else { "reading-previous" };
        let tip = if next { "Edit opening" } else { "Edit ending" };
        let (size, height) = prose_size(cx);
        let text = match block {
            Some(block) if block.kind == BlockKind::SceneBreak => StyledText::new("⁂"),
            Some(block) => block.styled(cx),
            None => StyledText::new(scene.meta().title.clone()),
        };
        let paragraph = v_flex()
            .id(label)
            .debug_selector(move || label.into())
            .flex_none()
            .relative()
            .w_full()
            .items_center()
            .cursor_pointer()
            .tooltip(crate::keys::tip(format!("{tip} · {}", scene.meta().title)))
            .text_color(cx.theme().muted_foreground)
            .hover(|s| s.text_color(cx.theme().foreground))
            .child(crate::page::backdrop(width, cx))
            .child(
                v_flex()
                    .w_full()
                    .max_w(width)
                    .px(px(TEXT_PADDING))
                    .my_2()
                    .max_h(size * height * 2.)
                    .overflow_hidden()
                    .when(!next, |this| this.justify_end())
                    .font_family(prose_font(cx))
                    .text_size(size)
                    .line_height(relative(height))
                    .child(div().flex_none().child(text)),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.edit_adjacent(next, window, cx)));
        Some(paragraph.into_any_element())
    }
}
