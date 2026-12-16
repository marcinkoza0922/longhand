//! Lay out the controls at their natural widths. Lose key hints first,
//! then labels, then put the whole summary behind an information icon.
//! A very narrow split pane can scroll the remaining controls horizontally.

use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex};
use gpui_kit::*;

use super::ChipColors;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Control,
    Key,
    Label,
    Step,
    Summary,
    Info,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Room {
    Full,
    NoKeys,
    NoLabels,
    StepAndTooltip,
    Tooltip,
}

impl Room {
    fn shows(self, part: Part) -> bool {
        match part {
            Part::Control => true,
            Part::Key => self == Self::Full,
            Part::Label => matches!(self, Self::Full | Self::NoKeys),
            Part::Step => self != Self::Tooltip,
            Part::Summary => !matches!(self, Self::StepAndTooltip | Self::Tooltip),
            Part::Info => matches!(self, Self::StepAndTooltip | Self::Tooltip),
        }
    }
}

#[derive(Default)]
pub struct Controls {
    parts: Vec<(Part, AnyElement)>,
}

impl Controls {
    fn part(mut self, part: Part, element: impl IntoElement) -> Self {
        self.parts.push((part, element.into_any_element()));
        self
    }

    pub fn control(self, element: impl IntoElement) -> Self {
        self.part(Part::Control, element)
    }

    pub fn label(self, element: impl IntoElement) -> Self {
        self.part(Part::Label, element)
    }

    pub fn segmented(
        self,
        label: &'static str,
        key: Option<Kbd>,
        chips: impl IntoIterator<Item = AnyElement>,
        c: ChipColors,
    ) -> Self {
        let controls = self
            .label(div().text_xs().text_color(c.muted).child(label))
            .control(h_flex().p(px(2.)).gap(px(2.)).rounded_md().border_1().border_color(c.border).children(chips));
        match key {
            Some(key) => controls.part(Part::Key, key.outline()),
            None => controls,
        }
    }

    pub fn step(self, title: String, details: String, color: Hsla) -> Self {
        let tooltip = if details.is_empty() { title.clone() } else { format!("{title} · {details}") };
        self.part(
            Part::Step,
            div()
                .debug_selector(|| "knowledge-step-title".into())
                .whitespace_nowrap()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .part(Part::Summary, div().whitespace_nowrap().text_xs().text_color(color).child(details))
        .info(tooltip, color, IconName::Info)
    }

    pub fn summary(self, text: String, color: Hsla, icon: IconName) -> Self {
        self.part(
            Part::Summary,
            div()
                .debug_selector(|| "story-summary".into())
                .whitespace_nowrap()
                .text_xs()
                .text_color(color)
                .child(text.clone()),
        )
        .info(text, color, icon)
    }

    fn info(self, text: String, color: Hsla, icon: IconName) -> Self {
        self.part(
            Part::Info,
            div()
                .id("story-info")
                .debug_selector(|| "story-info".into())
                .child(Icon::new(icon).small().text_color(color))
                .tooltip(crate::keys::tip(text)),
        )
    }

    fn width(&self, room: Room, sizes: &[Size<Pixels>]) -> Pixels {
        let mut width = px(0.);
        for ((part, _), size) in self.parts.iter().zip(sizes) {
            if room.shows(*part) {
                if width > px(0.) {
                    width += GAP;
                }
                width += size.width;
            }
        }
        width
    }
}

const GAP: Pixels = px(6.);

impl Element for Controls {
    type RequestLayoutState = Vec<Size<Pixels>>;
    type PrepaintState = Room;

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
        let sizes: Vec<_> = self.parts.iter_mut().map(|(_, e)| e.layout_as_root(space, window, cx)).collect();
        let mut style = Style::default();
        style.min_size.width = self.width(Room::Tooltip, &sizes).into();
        style.flex_grow = 1.;
        style.size.height = relative(1.).into();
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
    ) -> Room {
        let room = [Room::Full, Room::NoKeys, Room::NoLabels, Room::StepAndTooltip]
            .into_iter()
            .find(|room| self.width(*room, sizes) <= bounds.size.width)
            .unwrap_or(Room::Tooltip);
        let mut x = bounds.left();
        for ((part, element), size) in self.parts.iter_mut().zip(sizes) {
            if !room.shows(*part) {
                continue;
            }
            if matches!(part, Part::Summary | Part::Info) {
                x = bounds.right() - size.width;
            }
            element.prepaint_at(point(x, bounds.center().y - size.height / 2.), window, cx);
            x += size.width + GAP;
        }
        room
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        room: &mut Room,
        window: &mut Window,
        cx: &mut App,
    ) {
        for (part, element) in &mut self.parts {
            if room.shows(*part) {
                element.paint(window, cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Controls, Part};
    use gpui::{App, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px};

    struct Row(f32);

    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut controls = Controls::default();
            for (kind, selector) in [
                (Part::Control, "control"),
                (Part::Label, "label"),
                (Part::Key, "key"),
                (Part::Summary, "summary"),
                (Part::Info, "info"),
            ] {
                let width = if kind == Part::Info { 10. } else { 40. };
                controls = controls.part(kind, div().debug_selector(move || selector.into()).w(px(width)).h(px(20.)));
            }
            div().flex().w(px(self.0)).h(px(36.)).child(controls)
        }
    }

    #[gpui::test]
    fn the_header_yields_keys_then_labels_then_the_summary(cx: &mut TestAppContext) {
        let (row, cx) = cx.add_window_view(|_, _| Row(200.));
        for (width, keys, labels, summary) in
            [(200., true, true, true), (140., false, true, true), (100., false, false, true), (60., false, false, false)]
        {
            row.update(cx, |row, cx| {
                row.0 = width;
                cx.notify();
            });
            cx.update(|window, cx: &mut App| window.draw(cx).clear(cx));
            assert!(cx.debug_bounds("control").is_some());
            assert_eq!(cx.debug_bounds("key").is_some(), keys);
            assert_eq!(cx.debug_bounds("label").is_some(), labels);
            assert_eq!(cx.debug_bounds("summary").is_some(), summary);
            assert_eq!(cx.debug_bounds("info").is_some(), !summary);
        }
    }
}
