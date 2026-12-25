//! Editable font size input with preset dropdown for the scene editor toolbar.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::*;
use longhand_core::draft::{Properties, edit::Change};

use crate::editor::SceneEditor;

/// Total width of the font size input + dropdown caret so values up to
/// 4 digits plus a decimal point (e.g. `12.75`, `100.5`, `144`) fit without clipping.
const SIZE_INPUT_WIDTH: f32 = 86.;

/// State for the editor toolbar's editable font size control.
pub(crate) struct ToolbarFontSize {
    state: Entity<InputState>,
    synced: String,
    select_on_mouse_up: bool,
    _subscriptions: Vec<Subscription>,
}

impl SceneEditor {
    pub(super) fn sync_size_input(&mut self, current: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(picker) = &mut self.size_input {
            if picker.state.read(cx).focus_handle(cx).is_focused(window) {
                return;
            }
            if picker.synced != current {
                picker.synced = current.to_owned();
                let value = current.to_owned();
                picker.state.update(cx, |input, cx| input.set_value(value, window, cx));
            }
            return;
        }

        let state = cx.new(|cx| InputState::new(window, cx).default_value(current.to_owned()));
        let sub = cx.subscribe_in(&state, window, |this, input, event: &InputEvent, window, cx| match event {
            InputEvent::Focus => {
                this.keep_selection_with(Some(input.read(cx).focus_handle(cx)), cx);
                if let Some(picker) = this.size_input.as_mut() {
                    picker.select_on_mouse_up = true;
                }
                let input = input.clone();
                cx.defer_in(window, move |_, window, cx| {
                    if input.read(cx).focus_handle(cx).is_focused(window) {
                        input.update(cx, |state, cx| state.select_all(window, cx));
                    }
                });
            }
            InputEvent::PressEnter { .. } => {
                this.commit_size_input(window, cx, true);
            }
            InputEvent::Blur => {
                if let Some(picker) = this.size_input.as_mut() {
                    picker.select_on_mouse_up = false;
                }
                this.commit_size_input(window, cx, false);
            }
            InputEvent::Change => {}
        });
        self.size_input = Some(ToolbarFontSize {
            state,
            synced: current.to_owned(),
            select_on_mouse_up: false,
            _subscriptions: vec![sub],
        });
    }

    fn commit_size_input(&mut self, window: &mut Window, cx: &mut Context<Self>, refocus_prose: bool) {
        let Some(picker) = self.size_input.as_mut() else { return };
        let raw = picker.state.read(cx).value().trim().to_owned();
        if raw == picker.synced {
            if refocus_prose {
                self.focus(window, cx);
            }
            return;
        }
        if !raw.is_empty() && longhand_core::draft::valid("size", &raw) {
            let mut p = Properties::default();
            p.set("size", &raw);
            picker.synced = raw;
            self.format_draft(&Change::Character(p), window, cx);
        } else {
            let revert = picker.synced.clone();
            picker.state.update(cx, |input, cx| input.set_value(revert, window, cx));
        }
        if refocus_prose {
            self.focus(window, cx);
        }
    }

    fn cancel_size_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(picker) = self.size_input.as_ref() {
            let revert = picker.synced.clone();
            picker.state.update(cx, |input, cx| input.set_value(revert, window, cx));
        }
        self.focus(window, cx);
    }

    pub(super) fn render_size_input(
        &self,
        focus: FocusHandle,
        menu_builder: impl Fn(PopupMenu, &Entity<SceneEditor>, &App) -> PopupMenu + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(picker) = self.size_input.as_ref() else { return div().into_any_element() };
        let editor = cx.weak_entity();
        let caret = Button::new("fmt-size-menu")
            .ghost()
            .xsmall()
            .tab_stop(false)
            .icon(IconName::ChevronDown)
            .accessibility_label("Font size presets")
            .tooltip("Font size presets")
            .dropdown_menu(move |menu, _, cx| {
                let Some(editor) = editor.upgrade() else { return menu };
                let menu = menu.action_context(focus.clone()).scrollable(true).max_h(px(340.));
                let menu_focus = menu.focus_handle(cx);
                editor.update(cx, |e, cx| e.keep_selection_with(Some(menu_focus), cx));
                menu_builder(menu, &editor, cx)
            });
        div()
            .w(px(SIZE_INPUT_WIDTH))
            .capture_any_mouse_down(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                if event.button != MouseButton::Left {
                    return;
                }
                let Some(picker) = this.size_input.as_mut() else { return };
                if !picker.state.read(cx).focus_handle(cx).is_focused(window) {
                    picker.select_on_mouse_up = true;
                }
            }))
            .capture_any_mouse_up(cx.listener(|this, event: &MouseUpEvent, window, cx| {
                if event.button != MouseButton::Left {
                    return;
                }
                let Some(picker) = this.size_input.as_mut() else { return };
                if std::mem::take(&mut picker.select_on_mouse_up) {
                    let input = picker.state.clone();
                    cx.defer_in(window, move |this, window, cx| {
                        let focus = input.read(cx).focus_handle(cx);
                        if focus.is_focused(window) {
                            this.keep_selection_with(Some(focus), cx);
                            input.update(cx, |state, cx| state.select_all(window, cx));
                        }
                    });
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.cancel_size_input(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                Input::new(&picker.state)
                    .small()
                    .pr_0p5()
                    .suffix(
                        div()
                            .debug_selector(|| "fmt-size-menu".into())
                            .flex_none()
                            .text_color(cx.theme().muted_foreground)
                            .child(caret),
                    ),
            )
            .into_any_element()
    }
}
