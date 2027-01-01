//! Pane titles and their enclosing binder sections.

use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Pane, Workspace};
use crate::binder::BinderRef;
use crate::manuscript::ManuscriptDoc;
use crate::workspace::Doc;

impl Workspace {
    pub(super) fn header_title(&self, pane: &Pane, prose: bool, cx: &App) -> Stateful<Div> {
        let scene = pane.open.as_ref().and_then(|open| {
            let Doc::Manuscript(ManuscriptDoc::Reading(view)) = &open.doc else { return None };
            view.read(cx).top_document().cloned().map(BinderRef::Document)
        });
        let target = scene.as_ref().or_else(|| pane.target());
        let title = match target {
            Some(BinderRef::Document(id)) => self.document_label(id),
            Some(BinderRef::Manuscript(_)) | None => "Manuscript".to_owned(),
            Some(item) => self.title_of(item).unwrap_or_default(),
        };
        let path = target.map_or_else(Vec::new, |item| self.parents(item));
        header_label(&path, title, prose, cx)
    }

    pub(super) fn parents(&self, target: &BinderRef) -> Vec<String> {
        let project = &self.project;
        let structure = &project.structure;
        let sections = match target {
            BinderRef::Document(id) => project.document_parent(id).map(|parent| {
                let mut sections = structure.ancestors(&parent.id);
                sections.push(parent);
                sections
            }),
            BinderRef::Section(id) => Some(structure.ancestors(id)),
            BinderRef::Note(path) | BinderRef::NoteFolder(path) => return folders(path.as_str()),
            BinderRef::Research(path) | BinderRef::ResearchFolder(path) => {
                return folders(path).into_iter().skip(1).collect();
            }
            BinderRef::Entity(id) => {
                let Some(entity) = project.entity(id) else {
                    return Vec::new();
                };
                let kind = &entity.meta().kind;
                let mut types = project.entity_type_ancestors(kind);
                types.reverse();
                types.push(kind.clone());
                return types.iter().filter_map(|id| project.entity_type(id).map(|ty| ty.name.clone())).collect();
            }
            BinderRef::Group(_)
            | BinderRef::EntityType(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Calendar(_)
            | BinderRef::Event(_)
            | BinderRef::Fact(_)
            | BinderRef::Thread(_)
            | BinderRef::Issue(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import => None,
        };
        sections.into_iter().flatten().map(|section| section.title.clone()).collect()
    }
}

fn header_label(path: &[String], title: String, prose: bool, cx: &App) -> Stateful<Div> {
    let tooltip = path.iter().chain([&title]).cloned().collect::<Vec<_>>().join(" › ");
    h_flex()
        .id("pane-title")
        .min_w_0()
        .pl_1()
        .when(!prose, |row| row.flex_1())
        .tooltip(crate::keys::tip(tooltip))
        .children(Breadcrumbs::for_path(path, cx))
        .child(div().debug_selector(|| "pane-file-title".into()).flex_shrink_0().max_w_full().truncate().child(title))
}

fn folders(path: &str) -> Vec<String> {
    path.rsplit_once('/').map_or_else(Vec::new, |(folders, _)| folders.split('/').map(str::to_owned).collect())
}

/// Only the path shrinks. Pick the longest version that fits its resolved
/// width, including the trailing separator, so it can disappear completely.
struct Breadcrumbs(Vec<AnyElement>);

impl Breadcrumbs {
    fn for_path(path: &[String], cx: &App) -> Option<Self> {
        let (parent, outer) = path.split_last()?;
        let mut labels = vec![path.join(" › ")];
        if !outer.is_empty() {
            labels.push(format!("… › {parent}"));
            labels.push(parent.clone());
        }
        let prefix = parent.chars().take(12).collect::<String>();
        if prefix.len() < parent.len() {
            labels.push(format!("{prefix}…"));
        }
        Some(Self(
            labels
                .into_iter()
                .map(|label| {
                    div()
                        .debug_selector(|| "pane-breadcrumbs".into())
                        .whitespace_nowrap()
                        .pr_1()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{label} ›"))
                        .into_any_element()
                })
                .collect(),
        ))
    }
}

impl Element for Breadcrumbs {
    type RequestLayoutState = Vec<Size<Pixels>>;
    type PrepaintState = Option<usize>;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let space = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        let sizes: Vec<_> = self.0.iter_mut().map(|item| item.layout_as_root(space, window, cx)).collect();
        let mut style = Style::default();
        let limit = rems(24.).to_pixels(window.rem_size());
        style.size.width = sizes.iter().find(|size| size.width <= limit).map_or(px(0.), |size| size.width).into();
        style.size.height = sizes.first().map_or(px(0.), |size| size.height).into();
        style.flex_shrink = 1.;
        (window.request_layout(style, [], cx), sizes)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        sizes: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<usize> {
        let index = sizes.iter().position(|size| size.width <= bounds.size.width)?;
        self.0.get_mut(index)?.prepaint_at(bounds.origin, window, cx);
        Some(index)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        index: &mut Option<usize>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(item) = index.and_then(|index| self.0.get_mut(index)) {
            item.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::header_label;
    use gpui_kit::{
        App, Context, IntoElement, ParentElement as _, Pixels, Render, Styled as _, TestAppContext, Window, div, px,
    };

    struct Row(Pixels);

    impl Render for Row {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let path = ["Part One".into(), "The Crossing".into()];
            div().flex().w(self.0).child(header_label(&path, "Harbour".into(), true, cx))
        }
    }

    #[gpui::test]
    fn breadcrumbs_yield_before_the_file_title(cx: &mut TestAppContext) {
        crate::workspace::tests::init(cx);
        let (row, cx) = cx.add_window_view(|_, _| Row(px(500.)));
        let draw = |cx: &mut gpui_kit::VisualTestContext| {
            cx.update(|window, cx: &mut App| window.draw(cx).clear(cx));
            cx.debug_bounds("pane-file-title").unwrap().size.width
        };
        let title = draw(cx);
        let breadcrumbs = cx.debug_bounds("pane-breadcrumbs").unwrap();
        let full = breadcrumbs.size.width;
        let padding = breadcrumbs.left();
        for room in [full - px(10.), px(0.), -px(10.)] {
            row.update(cx, |row, cx| {
                row.0 = title + room + padding;
                cx.notify();
            });
            let width = draw(cx);
            let path = cx.debug_bounds("pane-breadcrumbs");
            if room > px(0.) {
                assert!(path.unwrap().size.width < full);
            } else {
                assert!(path.is_none());
            }
            assert_eq!(width < title, room < px(0.));
        }
    }
}
