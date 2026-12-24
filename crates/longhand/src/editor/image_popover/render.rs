//! Rendering the floating Image popover card.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::manuscript::{FitMode, ImageAlign, Placement, SpineMode, SpreadSpine};

use super::super::SceneEditor;
use super::{Role, seg_btn};

impl SceneEditor {
    /// Render the floating Image popover card when open.
    pub(crate) fn render_image_popover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (border, bg, muted_fg) = {
            let theme = cx.theme();
            (theme.border, theme.background, theme.muted_foreground)
        };
        let pop = self.images.popover.as_ref()?;
        let filename = pop.path.rsplit('/').next().unwrap_or(&pop.path).to_owned();
        let dims = pop.dimensions.map(|(w, h)| format!("{w} × {h} px"));
        let role = pop.role;
        let remove_range = pop.range.clone();
        let roles = [
            Role::Inline,
            Role::Figure,
            Role::Plate,
            Role::PanoramicSpread,
            Role::PairedSpread,
        ];
        let alt_input = pop.alt.clone();
        let cap_input = pop.caption.clone();
        let height_em = pop.height_em;
        let width_pct = pop.width_pct;
        let align = pop.align;
        let fit = pop.fit;
        let bleed = pop.bleed;
        let placement = pop.placement;
        let facing_opening = pop.facing_opening;
        let spine = pop.spine;

        let mut body = v_flex()
            .id("image-popover")
            .debug_selector(|| "image-popover".into())
            .absolute()
            .top_12()
            .right_6()
            .w(px(360.))
            .p_3()
            .gap_2p5()
            .rounded(px(8.))
            .border_1()
            .border_color(border)
            .bg(bg)
            .shadow_md()
            .on_key_down(cx.listener(|ed, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => {
                        cx.stop_propagation();
                        ed.close_image_popover(cx);
                    }
                    "enter" => {
                        cx.stop_propagation();
                        ed.save_image_popover(window, cx);
                    }
                    _ => {}
                }
            }))
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(div().text_sm().font_semibold().child("Image"))
                    .child(
                        Button::new("img-pop-close")
                            .xsmall()
                            .ghost()
                            .label("Close")
                            .on_click(cx.listener(|ed, _, _, cx| ed.close_image_popover(cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap_1()
                    .flex_wrap()
                    .children(roles.into_iter().map(|r| {
                        seg_btn(
                            format!("img-role-{}", r.label()),
                            r.label(),
                            role == r,
                            move |ed, cx| {
                                if let Some(p) = &mut ed.images.popover {
                                    p.switch_role(r, cx);
                                }
                            },
                            cx,
                        )
                    })),
            )
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        v_flex()
                            .min_w_0()
                            .flex_1()
                            .child(div().text_xs().font_medium().truncate().child(filename))
                            .when_some(dims, |col, d| {
                                col.child(div().text_xs().text_color(muted_fg).child(d))
                            }),
                    )
                    .child(
                        Button::new("img-pop-replace")
                            .xsmall()
                            .label("Replace…")
                            .on_click(cx.listener(|ed, _, window, cx| ed.replace_popover_image(window, cx))),
                    ),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().text_color(muted_fg).child("Alt text"))
                    .child(Input::new(&alt_input).small()),
            )
            .when(role != Role::Inline, |col| {
                col.child(
                    v_flex()
                        .gap_1()
                        .child(div().text_xs().text_color(muted_fg).child("Caption"))
                        .child(Input::new(&cap_input).small()),
                )
            });

        match role {
            Role::Inline => {
                let heights = [
                    ("0.8em", 0.8f32),
                    ("1em", 1.0),
                    ("1.2em", 1.2),
                    ("1.5em", 1.5),
                    ("2em", 2.0),
                ];
                body = body.child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(div().text_xs().text_color(muted_fg).mr_1().child("Height"))
                        .children(heights.into_iter().map(|(label, val)| {
                            seg_btn(
                                format!("img-h-{label}"),
                                label,
                                (height_em - val).abs() < 0.05,
                                move |ed, _| {
                                    if let Some(p) = &mut ed.images.popover {
                                        p.height_em = val;
                                    }
                                },
                                cx,
                            )
                        })),
                );
            }
            Role::Figure => {
                let widths = [("Narrow", 40u8), ("Medium", 70), ("Full", 100)];
                let aligns = [
                    ("Left", ImageAlign::Left),
                    ("Center", ImageAlign::Center),
                    ("Right", ImageAlign::Right),
                ];
                body = body
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(div().text_xs().text_color(muted_fg).mr_1().child("Width"))
                            .children(widths.into_iter().map(|(label, pct)| {
                                seg_btn(
                                    format!("img-w-{label}"),
                                    label,
                                    width_pct == pct,
                                    move |ed, _| {
                                        if let Some(p) = &mut ed.images.popover {
                                            p.width_pct = pct;
                                        }
                                    },
                                    cx,
                                )
                            })),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(div().text_xs().text_color(muted_fg).mr_1().child("Align"))
                            .children(aligns.into_iter().map(|(label, a)| {
                                seg_btn(
                                    format!("img-a-{label}"),
                                    label,
                                    align == a,
                                    move |ed, _| {
                                        if let Some(p) = &mut ed.images.popover {
                                            p.align = a;
                                        }
                                    },
                                    cx,
                                )
                            })),
                    );
            }
            Role::Plate | Role::PanoramicSpread => {
                let fits = [("Contain", FitMode::Contain), ("Cover", FitMode::Cover)];
                let placements = [("Float", Placement::Float), ("Break", Placement::Break)];
                body = body
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(div().text_xs().text_color(muted_fg).mr_1().child("Fit"))
                            .children(fits.into_iter().map(|(label, f)| {
                                seg_btn(
                                    format!("img-fit-{label}"),
                                    label,
                                    fit == f,
                                    move |ed, _| {
                                        if let Some(p) = &mut ed.images.popover {
                                            p.fit = f;
                                        }
                                    },
                                    cx,
                                )
                            }))
                            .child(seg_btn(
                                "img-bleed",
                                "Bleed",
                                bleed,
                                |ed, _| {
                                    if let Some(p) = &mut ed.images.popover {
                                        p.bleed = !p.bleed;
                                    }
                                },
                                cx,
                            )),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(div().text_xs().text_color(muted_fg).mr_1().child("Placement"))
                            .children(placements.into_iter().map(|(label, pl)| {
                                seg_btn(
                                    format!("img-pl-{label}"),
                                    label,
                                    placement == pl,
                                    move |ed, _| {
                                        if let Some(p) = &mut ed.images.popover {
                                            p.placement = pl;
                                        }
                                    },
                                    cx,
                                )
                            }))
                            .when(role == Role::Plate, |row| {
                                row.child(seg_btn(
                                    "img-facing",
                                    "Face opening",
                                    facing_opening,
                                    |ed, _| {
                                        if let Some(p) = &mut ed.images.popover {
                                            p.facing_opening = !p.facing_opening;
                                        }
                                    },
                                    cx,
                                ))
                            }),
                    )
                    .when(role == Role::PanoramicSpread, |col| {
                        let spines = [
                            ("Edition", SpreadSpine::Edition),
                            ("Continuous", SpreadSpine::Override(SpineMode::Continuous)),
                            ("Gutter", SpreadSpine::Override(SpineMode::Gutter)),
                            ("Overlap", SpreadSpine::Override(SpineMode::Overlap)),
                        ];
                        col.child(
                            h_flex()
                                .gap_1()
                                .flex_wrap()
                                .items_center()
                                .child(div().text_xs().text_color(muted_fg).mr_1().child("Spine"))
                                .children(spines.into_iter().map(|(label, sp)| {
                                    seg_btn(
                                        format!("img-sp-{label}"),
                                        label,
                                        spine == sp,
                                        move |ed, _| {
                                            if let Some(p) = &mut ed.images.popover {
                                                p.spine = sp;
                                            }
                                        },
                                        cx,
                                    )
                                })),
                        )
                    });
            }
            Role::PairedSpread => {
                let placements = [("Float", Placement::Float), ("Break", Placement::Break)];
                body = body.child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(div().text_xs().text_color(muted_fg).mr_1().child("Placement"))
                        .children(placements.into_iter().map(|(label, pl)| {
                            seg_btn(
                                format!("img-paired-pl-{label}"),
                                label,
                                placement == pl,
                                move |ed, _| {
                                    if let Some(p) = &mut ed.images.popover {
                                        p.placement = pl;
                                    }
                                },
                                cx,
                            )
                        }))
                        .child(
                            Button::new("img-paired-swap")
                                .xsmall()
                                .ghost()
                                .label("Swap sides")
                                .on_click(cx.listener(|ed, _, _, cx| {
                                    if let Some(p) = &mut ed.images.popover {
                                        std::mem::swap(&mut p.verso, &mut p.recto);
                                    }
                                    cx.notify();
                                })),
                        ),
                );
            }
        }

        body = body.child(
            h_flex()
                .pt_1()
                .justify_between()
                .items_center()
                .child(
                    Button::new("img-pop-remove")
                        .xsmall()
                        .ghost()
                        .label("Remove")
                        .on_click(cx.listener(move |ed, _, window, cx| {
                            ed.remove_image_at(remove_range.clone(), window, cx);
                        })),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(
                            Button::new("img-pop-cancel")
                                .xsmall()
                                .ghost()
                                .label("Cancel")
                                .on_click(cx.listener(|ed, _, _, cx| ed.close_image_popover(cx))),
                        )
                        .child(
                            Button::new("img-pop-save")
                                .xsmall()
                                .primary()
                                .label("Save")
                                .on_click(cx.listener(|ed, _, window, cx| ed.save_image_popover(window, cx))),
                        ),
                ),
        );

        Some(body.into_any_element())
    }
}
