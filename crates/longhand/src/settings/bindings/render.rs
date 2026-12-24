//! Drawing the Key bindings page: the preset selector, the filter with its
//! "Press keys" toggle and Reset all on top; then one row per command, with
//! its title, description and name, its bindings (keys, where they work,
//! whose they are), Add and Reset, and the recorder when keys are being
//! recorded for it.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::record::{Recording, Target};
use super::{CONTEXT, FILTER_CONTEXT, KeyBindingsEvent, KeyBindingsView, REVIEW_CONTEXT, ROW_CONTEXT};
use crate::config::Preset;
use crate::keymap::describe::describe;
use crate::keymap::layers::Origin;
use crate::keymap::table::{Conflict, Shown, State};
use crate::{commands, fuzzy, keys};

/// The width of the rows' column.
const MEASURE: f32 = 860.;

/// A preset's name: "Helix".
fn preset_name(preset: Preset) -> &'static str {
    match preset {
        Preset::Standard => "Standard",
        Preset::Helix => "Helix",
        Preset::Vim => "Vim",
    }
}

/// Whose a binding is, for its tooltip.
fn origin_label(origin: Origin) -> String {
    match origin {
        Origin::Preset(preset) => format!("from the {} keymap", preset_name(preset)),
        Origin::Mine(Some(preset)) => format!("yours, in the {} keymap", preset_name(preset)),
        Origin::Mine(None) => "yours, in every keymap".to_owned(),
    }
}

/// A conflict, in words.
fn conflict_text(conflict: &Conflict, keys: &str) -> String {
    match conflict {
        Conflict::Takes { command, place } => {
            format!("Takes {keys} from “{}” {place}.", commands::title(command))
        }
        Conflict::HiddenBy { command, place } => {
            format!("Won't work {place}: “{}” has {keys} there.", commands::title(command))
        }
    }
}

impl KeyBindingsView {
    fn render_header(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let active = super::active_preset(cx);
        let preset_label = if self.preset == active {
            format!("{} keymap (in use)", preset_name(self.preset))
        } else {
            format!("{} keymap", preset_name(self.preset))
        };
        let finding = self.recording_find();
        let find_label = match (&self.find_keys, finding) {
            (_, true) => "Press keys…".to_owned(),
            (Some(strokes), false) => format!("Keys: {}", keys::format_written(&strokes.join(" "))),
            (None, false) => "Press keys".to_owned(),
        };
        let find_focus = self.recording.as_ref().filter(|r| r.target == Target::Find).map(|r| r.focus.clone());
        let changed = self.changed_count();
        let reset_all = (changed > 0 && !self.read_only()).then(|| {
            if self.confirm_reset_all {
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("bindings-reset-all-confirm")
                            .small()
                            .danger()
                            .label(match changed {
                                1 => "Reset 1 command".to_owned(),
                                n => format!("Reset {n} commands"),
                            })
                            .tooltip(format!(
                                "Remove custom bindings for {} and bindings shared by all keymaps",
                                preset_name(self.preset)
                            ))
                            .on_click(cx.listener(|this, _, _, cx| this.reset_all(cx))),
                    )
                    .child(Button::new("bindings-reset-all-cancel").small().ghost().label("Cancel").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.confirm_reset_all = false;
                            cx.notify();
                        }),
                    ))
                    .into_any_element()
            } else {
                Button::new("bindings-reset-all")
                    .small()
                    .ghost()
                    .label("Reset all")
                    .tooltip(format!("Reset {} and shared bindings to their defaults", preset_name(self.preset)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.confirm_reset_all = true;
                        cx.notify();
                    }))
                    .into_any_element()
            }
        });
        let recording_find = find_focus.as_ref().is_some_and(|f| f.is_focused(window));
        v_flex()
            .gap_2()
            .pb_2()
            .child(
                h_flex()
                    .gap_2()
                    .child({
                        let current_preset = self.preset;
                        let view = cx.entity().downgrade();
                        Button::new("bindings-preset")
                            .outline()
                            .small()
                            .label(preset_label)
                            .dropdown_caret(true)
                            .tooltip("Choose a keymap to edit")
                            .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                                for preset in [Preset::Standard, Preset::Helix, Preset::Vim] {
                                    let v = view.clone();
                                    let label = if preset == active {
                                        format!("{} keymap (in use)", preset_name(preset))
                                    } else {
                                        format!("{} keymap", preset_name(preset))
                                    };
                                    menu = menu.item(
                                        PopupMenuItem::new(label)
                                            .checked(preset == current_preset)
                                            .on_click(move |_, _, cx| {
                                                v.update(cx, |view, cx| view.set_preset(preset, cx)).ok();
                                            }),
                                    );
                                }
                                menu
                            })
                    })
                    .child(div().flex_1().key_context(FILTER_CONTEXT).child(Input::new(&self.filter).small().cleanable(true)))
                    .child(
                        div()
                            .id("bindings-find")
                            .when_some(find_focus, |this, focus| this.track_focus(&focus))
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .border_1()
                            .border_color(if recording_find || self.find_keys.is_some() { theme.ring } else { theme.input })
                            .text_sm()
                            .cursor_pointer()
                            .child(find_label)
                            .tooltip(keys::tip("Find the commands bound to keys: press them"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.find_keys.is_some() {
                                    this.stop_finding(window, cx);
                                } else {
                                    this.start_recording(Target::Find, window, cx);
                                }
                            })),
                    )
                    .children(reset_all),
            )
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(match changed {
                        0 => "No custom bindings.".to_owned(),
                        1 => "1 command customized.".to_owned(),
                        n => format!("{n} commands customized."),
                    })
                    .child(
                        h_flex()
                            .id("bindings-manual")
                            .items_center()
                            .gap_1()
                            .text_color(theme.link)
                            .cursor_pointer()
                            .hover(|this| this.underline())
                            .child("Manual: Changing keys")
                            .child(Icon::empty().path(IconName::ArrowUpRight.path()).xsmall())
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(KeyBindingsEvent::OpenManual("keyboard.md#changing-keys"));
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_binding(&self, ix: usize, command: &'static str, shown: &Shown, read_only: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, accent) = (theme.muted_foreground, theme.blue);
        let active = shown.state == State::Active;
        let place = describe(shown.context.as_deref());
        let note = match &shown.state {
            State::Active => None,
            State::Removed => Some("removed".to_owned()),
            State::Taken(command) => Some(format!("now “{}”", commands::title(command))),
        };
        let mine = shown.origin.is_mine();
        let tooltip = format!("{}, {place}: {}", shown.keys, origin_label(shown.origin));
        let entry = shown.entry;
        h_flex()
            .id(("binding", ix))
            .gap_1p5()
            .pl_1p5()
            .pr_0p5()
            .py_0p5()
            .rounded_md()
            .border_1()
            .border_color(if mine { accent } else { theme.border })
            .text_sm()
            .tooltip(keys::tip(tooltip))
            .child(
                div()
                    .font_semibold()
                    .when(!active, |this| this.line_through().text_color(muted))
                    .child(shown.keys.clone()),
            )
            .child(div().text_xs().text_color(muted).child(place))
            .children(note.map(|n| div().text_xs().text_color(theme.warning).child(n)))
            .when(active && !read_only, |this| {
                this.child(
                    Button::new(("binding-edit", ix))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Pencil)
                        .tooltip("Change the keys: record others")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.start_recording(Target::Binding { command, replacing: Some(entry) }, window, cx);
                        })),
                )
                .child(
                    Button::new(("binding-remove", ix))
                        .ghost()
                        .xsmall()
                        .icon(IconName::X)
                        .tooltip(if mine { "Delete your binding" } else { "Unbind these keys from the command" })
                        .on_click(cx.listener(move |this, _, _, cx| this.remove(entry, cx))),
                )
            })
            .into_any_element()
    }

    fn render_recorder(&self, recording: &Recording, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let Some(review) = &recording.review else {
            let keys = keys::format_written(&recording.strokes.join(" "));
            let recording_now = recording.focus.is_focused(window);
            return h_flex()
                .id("binding-recorder")
                .track_focus(&recording.focus)
                .gap_2()
                .mt_1()
                .px_2()
                .py_1()
                .rounded_md()
                .border_1()
                .border_color(if recording_now { theme.ring } else { theme.input })
                .text_sm()
                .child(div().font_semibold().child(if keys.is_empty() { "Press the keys…".to_owned() } else { keys }))
                .child(div().text_xs().text_color(theme.muted_foreground).child(if recording_now {
                    "Enter when done, Escape to cancel"
                } else {
                    "Click here to go on recording"
                }))
                .on_click(cx.listener(|this, _, window, cx| {
                    if let Some(r) = &this.recording {
                        r.focus.clone().focus(window, cx);
                        cx.notify();
                    }
                }))
                .into_any_element();
        };
        let keys = keys::format_written(&crate::keymap::expand_leader(&review.keys, &self.table.leader));
        let conflicts: Vec<String> = review.conflicts.iter().map(|c| conflict_text(c, &keys)).collect();
        v_flex()
            .id("binding-review")
            .key_context(REVIEW_CONTEXT)
            .track_focus(&recording.review_focus)
            .gap_1()
            .mt_1()
            .px_2()
            .py_1p5()
            .rounded_md()
            .border_1()
            .border_color(theme.ring)
            .child(
                h_flex()
                    .gap_2()
                    .child(div().font_semibold().child(keys))
                    .child(
                        Button::new("binding-context")
                            .outline()
                            .xsmall()
                            .label(describe(review.context.as_deref()))
                            .dropdown_caret(true)
                            .tooltip(review.context.clone().unwrap_or_else(|| "Everywhere".into()))
                            .dropdown_menu(self.context_menu(review.context.clone(), cx)),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("binding-save")
                            .primary()
                            .xsmall()
                            .label(if conflicts.is_empty() { "Save" } else { "Save anyway" })
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                    )
                    .child(Button::new("binding-again").ghost().xsmall().label("Record again").on_click(cx.listener(
                        |this, _, window, cx| {
                            let target = this.recording.as_ref().map(|r| r.target);
                            if let Some(target) = target {
                                this.start_recording(target, window, cx);
                            }
                        },
                    )))
                    .child(
                        Button::new("binding-cancel")
                            .ghost()
                            .xsmall()
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, window, cx| this.cancel(window, cx))),
                    ),
            )
            .children(conflicts.into_iter().map(|c| div().text_sm().text_color(theme.warning).child(c)))
            .into_any_element()
    }

    fn render_row(&mut self, ix: usize, positions: &[usize], window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let command = self.visible().get(ix).map(|c| (*c).clone())?;
        let focus = self.rows.entry(command.name).or_insert_with(|| cx.focus_handle()).clone();
        let read_only = self.read_only();
        let changed = self.table.is_changed(command.name);
        let shown = self.table.bindings_of(command.name);
        let bindings: Vec<AnyElement> =
            shown.iter().enumerate().map(|(i, s)| self.render_binding(i, command.name, s, read_only, cx)).collect();
        let recorder = match self.recording_for(command.name).is_some().then(|| self.recording.take()).flatten() {
            Some(recording) => {
                let element = self.render_recorder(&recording, window, cx);
                self.recording = Some(recording);
                Some(element)
            }
            None => None,
        };
        let theme = cx.theme();
        let (muted, accent) = (theme.muted_foreground, theme.blue);
        let style = HighlightStyle { color: Some(accent), font_weight: Some(FontWeight::BOLD), ..Default::default() };
        let title_len = command.title.len();
        let ranges = fuzzy::highlight_ranges(&command.title, positions, title_len);
        let title = StyledText::new(command.title.clone()).with_highlights(ranges.into_iter().map(|r| (r, style)));
        let name = command.name;
        Some(
            div()
                .id(("command-row", ix))
                .key_context(ROW_CONTEXT)
                .track_focus(&focus)
                .px_3()
                .py_1p5()
                .rounded_md()
                .when(focus.contains_focused(window, cx), |this| this.bg(theme.list_hover))
                .when(focus.is_focused(window), |this| this.bg(theme.list_active))
                .child(
                    h_flex()
                        .gap_2()
                        .items_start()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .min_w_0()
                                        .child(div().flex_none().font_semibold().child(title))
                                        .child(div().min_w_0().truncate().text_xs().text_color(muted).child(name))
                                        .when(changed, |this| this.child(div().text_xs().text_color(accent).child("Changed"))),
                                )
                                .children(command.description.map(|d| div().text_sm().text_color(muted).child(d))),
                        )
                        .when(!read_only, |this| {
                            this.child(
                                Button::new(("binding-add", ix))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Plus)
                                    .label("Add keys")
                                    .tooltip("Record keys for this command")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.start_recording(Target::Binding { command: name, replacing: None }, window, cx);
                                    })),
                            )
                        })
                        .when(changed && !read_only, |this| {
                            this.child(
                                Button::new(("binding-reset", ix))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::RotateCcw)
                                    .label("Reset")
                                    .tooltip("Restore this command's default bindings")
                                    .on_click(cx.listener(move |this, _, _, cx| this.reset(name, cx))),
                            )
                        }),
                )
                .when(!bindings.is_empty(), |this| this.child(h_flex().flex_wrap().gap_1().pt_1().children(bindings)))
                .children(recorder)
                .into_any_element(),
        )
    }
}

impl Render for KeyBindingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = self.render_header(window, cx);
        let found: Vec<(usize, Vec<usize>)> = self.found.iter().enumerate().map(|(ix, f)| (ix, f.positions.clone())).collect();
        let mut rows: Vec<AnyElement> = Vec::new();
        for (ix, positions) in found {
            if let Some(row) = self.render_row(ix, &positions, window, cx) {
                rows.push(row);
            }
        }
        let theme = cx.theme();
        let empty = rows.is_empty().then(|| {
            let text = match &self.find_keys {
                Some(strokes) => format!("No command is bound to {}.", keys::format_written(&strokes.join(" "))),
                None => "No command matches.".to_owned(),
            };
            div().px_3().py_2().text_color(theme.muted_foreground).child(text)
        });
        let problem = self.problem.clone().map(|p| {
            v_flex()
                .gap_1()
                .p_3()
                .mb_2()
                .rounded_md()
                .border_1()
                .border_color(theme.danger)
                .child(div().font_semibold().child("Key bindings can't be changed until keymap.toml is fixed."))
                .child(div().text_sm().text_color(theme.danger).child(p))
        });
        let error = self.error.clone().map(|e| div().pb_2().text_sm().text_color(theme.danger).child(e));
        v_flex()
            .id("key-bindings")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_select_next))
            .on_action(cx.listener(Self::on_select_previous))
            .on_action(cx.listener(Self::on_add))
            .on_action(cx.listener(Self::on_back))
            .on_action(cx.listener(Self::on_confirm))
            .on_action(cx.listener(Self::on_cancel))
            .size_full()
            .child(div().flex_none().px_4().pt_3().w_full().max_w(px(MEASURE)).child(header).children(problem).children(error))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_flex()
                            .id("key-bindings-list")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .px_4()
                            .pb_3()
                            .gap_0p5()
                            .children(rows.into_iter().map(|row| div().w_full().max_w(px(MEASURE)).child(row)))
                            .children(empty),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
    }
}
