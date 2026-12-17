//! Per-layout overrides for the three spacing controls in Appearance.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::num::LossyFrom as _;

use super::{LayoutSpacing, Spacing, Workspace};
use crate::config::Config;
use crate::settings::registry::{self, Control, NumberRange, Scope};

struct Field {
    name: &'static str,
    range: &'static NumberRange,
    input: Entity<InputState>,
}

impl Field {
    fn new(key: &str, value: Option<f32>, inherited: Option<f32>, window: &mut Window, cx: &mut App) -> Option<Self> {
        let setting = registry::find(Scope::Config, key)?;
        let Control::Number(range) = &setting.control else { return None };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(inherited.map_or_else(|| "Auto".to_owned(), |n| n.to_string()))
                .default_value(value.map(|n| n.to_string()).unwrap_or_default())
        });
        Some(Self { name: setting.name, range, input })
    }

    fn value(&self, cx: &App) -> Result<Option<f32>, ()> {
        let text = self.input.read(cx).value();
        if text.trim().is_empty() {
            return Ok(None);
        }
        let n = text.trim().parse::<f64>().map_err(|_| ())?;
        if !(self.range.min..=self.range.max).contains(&n) {
            return Err(());
        }
        Ok(Some(f32::lossy_from(n)))
    }

    fn row(&self, cx: &App) -> impl IntoElement + use<> {
        let range = self.range;
        let valid = self.value(cx).is_ok();
        let hint = if valid {
            format!("{}–{} {}", range.min, range.max, range.unit)
        } else {
            format!("Enter {} to {}", range.min, range.max)
        };
        h_flex()
            .gap_3()
            .child(div().flex_1().child(self.name))
            .child(div().w(px(90.)).child(Input::new(&self.input)))
            .child(
                div()
                    .w(px(132.))
                    .text_xs()
                    .text_color(if valid { cx.theme().muted_foreground } else { cx.theme().danger })
                    .child(hint),
            )
    }
}

fn read_spacing<'a>(fields: &'a [Field; 3], cx: &App) -> Result<Spacing, &'a Field> {
    let [width, height, gap] = fields;
    Ok(Spacing {
        measure: width.value(cx).map_err(|()| width)?,
        line_height: height.value(cx).map_err(|()| height)?,
        paragraph_spacing: gap.value(cx).map_err(|()| gap)?,
    })
}

impl Workspace {
    pub(super) fn on_layout_spacing(&mut self, _: &LayoutSpacing, window: &mut Window, cx: &mut Context<Self>) {
        let spacing = Spacing::get(cx);
        let prose = cx.global::<Config>().prose.clone();
        let fields = [
            ("prose.measure", spacing.measure, prose.measure),
            ("prose.line_height", spacing.line_height, Some(prose.line_height)),
            ("prose.paragraph_spacing", spacing.paragraph_spacing, Some(prose.paragraph_spacing)),
        ]
        .map(|(key, value, inherited)| Field::new(key, value, inherited, window, cx));
        let [Some(width), Some(height), Some(gap)] = fields else {
            return self.report("The prose settings are unavailable.".into(), cx);
        };
        let fields = Rc::new([width, height, gap]);
        let title = format!("{} layout", self.layout.label());
        let this = cx.entity().downgrade();
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            let [width, ..] = fields.as_ref();
            if first.replace(false) {
                width.input.update(cx, |input, cx| {
                    input.focus(window, cx);
                    input.set_selected_range(0..input.text().len(), cx);
                });
            }
            let (this, apply, reset) = (this.clone(), fields.clone(), fields.clone());
            let defaults = Button::new("layout-defaults")
                .ghost()
                .label("Use settings")
                .tooltip("Clear all three fields to follow Settings › Appearance")
                .on_click(move |_, window, cx| {
                    for field in reset.iter() {
                        field.input.update(cx, |input, cx| input.set_value("", window, cx));
                    }
                });
            let hint = "These values apply to this layout in this novel. Leave a field empty to follow Settings › Appearance.";
            dialog
                .title(title.clone())
                .w(px(510.))
                .child(
                    v_flex()
                        .gap_3()
                        .text_sm()
                        .child(div().text_color(cx.theme().muted_foreground).child(hint))
                        .children(fields.iter().map(|field| field.row(cx))),
                )
                .footer(
                    DialogFooter::new()
                        .child(div().debug_selector(|| "layout-defaults".into()).child(defaults))
                        .child(div().flex_1())
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("layout-apply").primary().label("Apply"))),
                )
                .on_ok(move |_, window, cx| {
                    let spacing = match read_spacing(&apply, cx) {
                        Ok(spacing) => spacing,
                        Err(field) => {
                            field.input.update(cx, |input, cx| input.focus(window, cx));
                            window.refresh();
                            return false;
                        }
                    };
                    // Closing the project can also close the dialog.
                    this.update(cx, |ws, cx| ws.set_layout_spacing(spacing, cx)).ok();
                    true
                })
        });
    }
}
