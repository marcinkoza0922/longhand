//! Rendering for Project settings › Units & Travel (`super::Page`).

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::world::{TravelModel, audit_travel, check_geometry};

use super::Page;

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, warning, danger) = (theme.muted_foreground, theme.border, theme.warning, theme.danger);
        let Some(ws) = self.workspace.upgrade() else {
            return div().into_any_element();
        };
        let (custom_units, frames, custom_modes, geo_warnings, audit) = {
            let p = &ws.read(cx).project;
            (
                p.units().custom().to_vec(),
                p.frames().to_vec(),
                p.travel_modes().custom().to_vec(),
                check_geometry(p, None),
                audit_travel(p, None, None, true),
            )
        };

        let unit_rows = custom_units.iter().enumerate().map(|(ix, u)| {
            let id = u.id.clone();
            let detail = if u.base {
                format!("base of {}", u.dimension)
            } else {
                format!("= {} {} ({})", u.value.unwrap_or(1.0), u.in_unit.as_deref().unwrap_or("?"), u.dimension)
            };
            h_flex()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .rounded(px(4.))
                .border_1()
                .border_color(border)
                .child(div().text_xs().font_medium().child(u.id.clone()))
                .child(div().text_xs().text_color(muted).child(detail))
                .child(
                    div().ml_auto().child(
                        Button::new(("world-unit-del", ix))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .on_click(cx.listener(move |this, _, _, cx| this.delete_unit(id.clone(), cx))),
                    ),
                )
        });

        let frame_rows = frames.iter().enumerate().map(|(ix, f)| {
            let id = f.id.clone();
            h_flex()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .rounded(px(4.))
                .border_1()
                .border_color(border)
                .child(div().text_xs().font_medium().child(format!("{} ({})", f.name, f.id)))
                .child(div().text_xs().text_color(muted).child(format!("{} · {}", f.kind.label(), f.axis_unit())))
                .child(
                    div().ml_auto().child(
                        Button::new(("world-frame-del", ix))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .on_click(cx.listener(move |this, _, _, cx| this.delete_frame(id.clone(), cx))),
                    ),
                )
        });

        let mode_rows = custom_modes.iter().enumerate().map(|(ix, m)| {
            let id = m.id.clone();
            let desc = match m.model {
                TravelModel::ConstantSpeed => m
                    .max_speed
                    .as_ref()
                    .map_or_else(|| "constant speed".into(), |q| format!("max {}", q.format_plain())),
                TravelModel::Brachistochrone => m
                    .accel
                    .as_ref()
                    .map_or_else(|| "brachistochrone".into(), |q| format!("accel {}", q.format_plain())),
                TravelModel::NonEuclidean => format!(
                    "{} ({}/unit)",
                    m.dimension.as_deref().unwrap_or("?"),
                    m.min_time_per_unit.as_deref().unwrap_or("?")
                ),
            };
            h_flex()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .rounded(px(4.))
                .border_1()
                .border_color(border)
                .child(div().text_xs().font_medium().child(format!("{} ({})", m.name, m.medium.key())))
                .child(div().text_xs().text_color(muted).child(desc))
                .child(
                    div().ml_auto().child(
                        Button::new(("world-mode-del", ix))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .on_click(cx.listener(move |this, _, _, cx| this.delete_mode(id.clone(), cx))),
                    ),
                )
        });

        let adv_chevron = if self.advanced_open { IconName::ChevronDown } else { IconName::ChevronRight };
        v_flex()
            .w_full()
            .gap_4()
            .when_some(self.error.clone(), |el, err| {
                el.child(div().text_xs().text_color(danger).child(err))
            })
            .child(
                v_flex()
                    .gap_1p5()
                    .child(div().text_sm().font_semibold().child("Custom units & currencies"))
                    .child(div().text_xs().text_color(muted).child(
                        "Built-in metric, imperial, nautical, astronomical (au, ly, pc), mass, speed and acceleration units are always available.",
                    ))
                    .children(unit_rows)
                    .child(
                        h_flex()
                            .gap_1()
                            .child(div().w(px(120.)).child(Input::new(&self.unit_id).small()))
                            .child(div().w(px(120.)).child(Input::new(&self.unit_singular).small()))
                            .child(div().w(px(120.)).child(Input::new(&self.unit_plural).small()))
                            .child(div().flex_1().child(Input::new(&self.unit_dim).small())),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                Checkbox::new("world-unit-base")
                                    .checked(self.unit_base)
                                    .label("Base unit of new dimension")
                                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                                        this.unit_base = *on;
                                        cx.notify();
                                    })),
                            )
                            .when(!self.unit_base, |el| {
                                el.child(div().w(px(110.)).child(Input::new(&self.unit_value).small()))
                                    .child(div().w(px(120.)).child(Input::new(&self.unit_in).small()))
                            })
                            .child(
                                Button::new("world-unit-add")
                                    .primary()
                                    .xsmall()
                                    .label("Add unit")
                                    .on_click(cx.listener(|this, _, window, cx| this.add_unit(window, cx))),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(div().text_sm().font_semibold().child("Coordinate frames"))
                    .child(div().text_xs().text_color(muted).child(
                        "Earth (lat, lon) is built in. Add 2D map, custom globe, or 3D space frames to compute raw distances automatically.",
                    ))
                    .children(frame_rows)
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(div().flex_1().child(Input::new(&self.frame_name).small()))
                            .child(div().w(px(150.)).child(Select::new(&self.frame_kind).small()))
                            .child(div().w(px(110.)).child(Input::new(&self.frame_unit).small()))
                            .child(
                                Button::new("world-frame-add")
                                    .primary()
                                    .xsmall()
                                    .label("Add frame")
                                    .on_click(cx.listener(|this, _, window, cx| this.add_frame(window, cx))),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(div().text_sm().font_semibold().child("Custom travel modes"))
                    .child(div().text_xs().text_color(muted).child(
                        "Built-in presets (walking, horse, carriage, sailing ship, train, car, jet, 1g sublight) and Vehicle Codex entries are included automatically.",
                    ))
                    .children(mode_rows)
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(div().flex_1().child(Input::new(&self.mode_name).small()))
                            .child(div().w(px(100.)).child(Select::new(&self.mode_medium).small()))
                            .child(div().w(px(160.)).child(Input::new(&self.mode_max_speed).small())),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(div().flex_1().child(Input::new(&self.mode_typical_speed).small()))
                            .child(div().w(px(130.)).child(Input::new(&self.mode_hours).small()))
                            .child(div().w(px(120.)).child(Input::new(&self.mode_overhead).small())),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("world-mode-advanced-toggle")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(adv_chevron))
                                    .label("Advanced (brachistochrone & non-Euclidean)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.advanced_open = !this.advanced_open;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div().ml_auto().child(
                                    Button::new("world-mode-add")
                                        .primary()
                                        .xsmall()
                                        .label("Add travel mode")
                                        .on_click(cx.listener(|this, _, window, cx| this.add_mode(window, cx))),
                                ),
                            ),
                    )
                    .when(self.advanced_open, |el| {
                        el.child(
                            v_flex()
                                .p_2()
                                .gap_1()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(border)
                                .child(Select::new(&self.mode_model).small())
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .child(div().flex_1().child(Input::new(&self.mode_accel).small()))
                                        .child(div().flex_1().child(Input::new(&self.mode_dim).small()))
                                        .child(div().flex_1().child(Input::new(&self.mode_rate).small())),
                                ),
                        )
                    }),
            )
            .when(!geo_warnings.is_empty() || !audit.entries.is_empty(), |el| {
                el.child(
                    v_flex()
                        .gap_1()
                        .child(div().text_sm().font_semibold().child("Travel & geometry checks"))
                        .children(geo_warnings.into_iter().map(|w| {
                            div().text_xs().text_color(warning).child(format!("⚠ {}", w.message))
                        }))
                        .children(audit.entries.into_iter().map(|e| {
                            div()
                                .text_xs()
                                .text_color(danger)
                                .child(format!("• {} — {}", e.character_name, e.summary))
                        })),
                )
            })
            .into_any_element()
    }
}
