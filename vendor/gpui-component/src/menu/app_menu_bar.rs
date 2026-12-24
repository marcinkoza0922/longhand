use crate::beyond_window::ExtendBeyondWindow as _;
use crate::{
    ElementExt as _, InteractiveElementExt as _, Selectable, Sizable,
    actions::{Cancel, SelectLeft, SelectRight},
    button::{Button, ButtonVariants},
    global_state::GlobalState,
    h_flex,
    input::AnyInputState,
    menu::PopupMenu,
    root::WindowState,
    scroll::ScrollableMask,
};
use gpui::{
    App, AppContext as _, ClickEvent, Context, DismissEvent, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, OwnedMenu, ParentElement,
    Pixels, Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Subscription,
    Window, anchored, deferred, div, prelude::FluentBuilder, px,
};
// longhand: menu names with an underlined mnemonic.
use gpui::{HighlightStyle, StyledText, UnderlineStyle};

const CONTEXT: &str = "AppMenuBar";
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
    ]);
}

/// The application menu bar, for Windows and Linux.
pub struct AppMenuBar {
    menus: Vec<Entity<AppMenu>>,
    selected_index: Option<usize>,
    action_context: Option<FocusHandle>,
    // longhand: keep the active input's selection highlighted while a menu is open.
    selection_input: Option<AnyInputState>,
    scroll_handle: ScrollHandle,
    // longhand: a menu opened from the keyboard starts on its first item.
    select_first: bool,
    // longhand: mnemonics are underlined only while Alt is held, or while a
    // menu opened from the keyboard is open, as on Windows.
    alt_held: bool,
    keyboard_open: bool,
}

impl AppMenuBar {
    /// Create a new app menu bar.
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let mut this = Self {
                selected_index: None,
                action_context: None,
                selection_input: None,
                menus: Vec::new(),
                scroll_handle: ScrollHandle::new(),
                select_first: false,
                alt_held: false,
                keyboard_open: false,
            };
            this.reload(cx);
            this
        })
    }

    /// Reload the menus from the app.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let menu_bar = cx.entity();
        let menus: Vec<OwnedMenu> = GlobalState::global(cx)
            .app_menus()
            .iter()
            .cloned()
            .collect();
        self.menus = menus
            .iter()
            .enumerate()
            .map(|(ix, menu)| AppMenu::new(ix, menu, menu_bar.clone(), cx))
            .collect();
        self.selected_index = None;
        self.action_context = None;
        // longhand: release selection focus when menus are reloaded.
        if let Some(input) = self.selection_input.take() {
            input.set_selection_focus(None, cx);
        }
        cx.notify();
    }

    // longhand: opening a menu from the keyboard (F10, Alt and a letter).
    /// Open the menu at `ix` (the first is 0) with its first item selected,
    /// as from the keyboard. The focus it takes from is where its items
    /// dispatch, and where it returns when the menu closes.
    pub fn open(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.menus.len() {
            self.select_first = true;
            self.keyboard_open = true;
            self.set_selected_index(Some(ix), window, cx);
        }
    }

    // longhand: closing it from the keyboard.
    /// Close the open menu, returning the focus to where it was.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_index.is_some() {
            self.set_selected_index(None, window, cx);
        }
    }

    // longhand: mnemonics underlined only while Alt is held.
    /// Say whether Alt is held: while it is (or a menu opened from the
    /// keyboard is open), each menu's mnemonic letter is underlined.
    pub fn set_alt_held(&mut self, held: bool, cx: &mut Context<Self>) {
        if self.alt_held != held {
            self.alt_held = held;
            self.notify_menus(cx);
        }
    }

    // longhand: mnemonics underlined only while Alt is held.
    /// Whether the menus' mnemonic letters are underlined now.
    pub fn shows_mnemonics(&self) -> bool {
        self.alt_held || (self.keyboard_open && self.selected_index.is_some())
    }

    // longhand: mnemonics underlined only while Alt is held.
    // Marked for redraw by id rather than updated: this runs inside a menu's
    // own update when it is clicked.
    fn notify_menus(&self, cx: &mut Context<Self>) {
        for menu in &self.menus {
            App::notify(cx, menu.entity_id());
        }
        cx.notify();
    }

    // longhand: so F10 can close it again.
    /// Whether a menu is open.
    pub fn is_open(&self) -> bool {
        self.selected_index.is_some()
    }

    // longhand: for an application's tests.
    /// The open menu's popup, once it has been drawn.
    #[doc(hidden)]
    pub fn open_popup(&self, cx: &App) -> Option<Entity<PopupMenu>> {
        let menu = self.menus.get(self.selected_index?)?;
        menu.read(cx).popup_menu.clone()
    }

    fn on_move_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        let Some(selected_index) = self.selected_index else {
            return;
        };
        // longhand: a menu opened from the keyboard starts on its first item.
        self.select_first = true;

        let new_ix = if selected_index == 0 {
            self.menus.len().saturating_sub(1)
        } else {
            selected_index.saturating_sub(1)
        };
        self.set_selected_index(Some(new_ix), window, cx);
    }

    fn on_move_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        let Some(selected_index) = self.selected_index else {
            return;
        };
        // longhand: a menu opened from the keyboard starts on its first item.
        self.select_first = true;

        let new_ix = if selected_index + 1 >= self.menus.len() {
            0
        } else {
            selected_index + 1
        };
        self.set_selected_index(Some(new_ix), window, cx);
    }

    fn on_cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        self.set_selected_index(None, window, cx);
    }

    fn set_selected_index(
        &mut self,
        ix: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_index.is_none() && ix.is_some() {
            self.action_context = window.focused(cx);
            // longhand: keep the focused input's selection highlighted while the menu is open.
            self.selection_input = WindowState::try_update(window, cx, |state, _, _| {
                state.focused_input.clone()
            })
            .flatten()
            .filter(|input| input.focus_handle(cx).is_focused(window));
        } else if ix.is_none() {
            // longhand: release selection focus when the menu bar closes.
            if let Some(input) = self.selection_input.take() {
                input.set_selection_focus(None, cx);
            }
            if let Some(action_context) = self.action_context.as_ref() {
                action_context.focus(window, cx);
            }
            self.action_context = None;
            // longhand: closed, a menu opened from the keyboard no longer
            // shows the mnemonics.
            self.keyboard_open = false;
        }

        self.selected_index = ix;
        // longhand: the menus redraw their names with or without mnemonics.
        self.notify_menus(cx);
    }

    #[inline]
    fn has_activated_menu(&self) -> bool {
        self.selected_index.is_some()
    }
}

impl Render for AppMenuBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(
                h_flex()
                    .id("app-menu-bar")
                    .role(Role::MenuBar)
                    .key_context(CONTEXT)
                    .on_action(cx.listener(Self::on_move_left))
                    .on_action(cx.listener(Self::on_move_right))
                    .on_action(cx.listener(Self::on_cancel))
                    .size_full()
                    .gap_x_1()
                    .overflow_x_scroll()
                    .lock_scroll_axis()
                    .track_scroll(&self.scroll_handle)
                    .children(self.menus.clone()),
            )
            .child(ScrollableMask::vertical_wheel(&self.scroll_handle))
    }
}

/// A menu in the menu bar.
pub(super) struct AppMenu {
    menu_bar: Entity<AppMenuBar>,
    ix: usize,
    name: SharedString,
    menu: OwnedMenu,
    popup_menu: Option<Entity<PopupMenu>>,
    // longhand: where its name ends, for how tall its menu may be.
    bottom: Pixels,

    _subscription: Option<Subscription>,
}

impl AppMenu {
    pub(super) fn new(
        ix: usize,
        menu: &OwnedMenu,
        menu_bar: Entity<AppMenuBar>,
        cx: &mut App,
    ) -> Entity<Self> {
        let name = menu.name.clone();
        cx.new(|_| Self {
            ix,
            menu_bar,
            name,
            menu: menu.clone(),
            popup_menu: None,
            bottom: px(0.),
            _subscription: None,
        })
    }

    /// Whether this menu's popup is the one the menu bar currently has open.
    fn is_open(&self, cx: &App) -> bool {
        self.menu_bar.read(cx).selected_index == Some(self.ix)
    }

    fn build_popup_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<PopupMenu> {
        let action_context = self.menu_bar.read(cx).action_context.clone();
        // longhand: a menu opened from the keyboard starts on its first item.
        let select_first = self.menu_bar.read(cx).select_first;
        if select_first {
            self.menu_bar.update(cx, |bar, _| bar.select_first = false);
        }
        let popup_menu = match self.popup_menu.as_ref() {
            None => {
                let items = self.menu.items.clone();
                // longhand: the name without its mnemonic marker.
                let name: SharedString = split_mnemonic(&self.name).0.into();
                let popup_menu = PopupMenu::build(window, cx, |menu, window, cx| {
                    menu.accessibility_label(name)
                        .with_menu_items(items, window, cx)
                });
                popup_menu.update(cx, |menu, cx| {
                    // Like a context menu, a menu bar menu holds commands, and
                    // its checks are toggles: keep the first command in view.
                    menu.set_opens_on_checked_item(false);
                    menu.set_action_context(action_context.clone(), cx);
                    // longhand: grey out what can't run where the menu dispatches.
                    menu.disable_unavailable(action_context.as_ref(), window, cx);
                    if select_first {
                        menu.select_first_item(cx);
                    }
                });
                self._subscription =
                    Some(cx.subscribe_in(&popup_menu, window, Self::handle_dismiss));
                self.popup_menu = Some(popup_menu.clone());

                popup_menu
            }
            Some(menu) => {
                menu.update(cx, |menu, cx| {
                    menu.set_action_context(action_context.clone(), cx);
                    // longhand: a menu opened from the keyboard starts on its first item.
                    if select_first {
                        menu.select_first_item(cx);
                    }
                });
                menu.clone()
            }
        };

        // longhand: below the menu bar, down to the margin at the window's edge.
        let height = window.viewport_size().height - self.bottom - px(12.);
        popup_menu.update(cx, |menu, _| menu.set_max_height(height));

        let focus_handle = popup_menu.read(cx).focus_handle(cx);
        // longhand: keep the active input's selection highlighted while this menu is open.
        if let Some(input) = self.menu_bar.read(cx).selection_input.clone() {
            input.set_selection_focus(Some(focus_handle.clone()), cx);
        }
        if !focus_handle.contains_focused(window, cx) {
            focus_handle.focus(window, cx);
        }

        popup_menu
    }

    fn handle_dismiss(
        &mut self,
        _: &Entity<PopupMenu>,
        _: &DismissEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self._subscription.take();
        self.popup_menu.take();
        self.menu_bar.update(cx, |state, cx| {
            // longhand: PopupMenu::dismiss already restored focus. By the
            // time this event arrives the action may have moved it again
            // (for example, away from a panel it just hid).
            state.action_context = None;
            state.on_cancel(&Cancel, window, cx);
        });
    }

    fn handle_trigger_click(
        &mut self,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, ClickEvent::Mouse(_)) {
            return;
        }

        self.toggle(window, cx);
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_open = self.is_open(cx);
        _ = self.menu_bar.update(cx, |state, cx| {
            let new_ix = if is_open { None } else { Some(self.ix) };
            state.set_selected_index(new_ix, window, cx);
        });
    }

    fn handle_hover(&mut self, hovered: &bool, window: &mut Window, cx: &mut Context<Self>) {
        if !*hovered {
            return;
        }

        let has_activated_menu = self.menu_bar.read(cx).has_activated_menu();
        if !has_activated_menu {
            return;
        }

        _ = self.menu_bar.update(cx, |state, cx| {
            state.set_selected_index(Some(self.ix), window, cx);
        });
    }
}

impl Render for AppMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_open = self.is_open(cx);
        // longhand: `&` marks the mnemonic letter, drawn underlined while
        // Alt is held or a menu opened from the keyboard is open.
        let (name, mnemonic) = split_mnemonic(&self.name);
        let mnemonic = mnemonic.filter(|_| self.menu_bar.read(cx).shows_mnemonics());

        // longhand: for how tall the menu may be.
        let this = cx.entity();
        div()
            .id(self.ix)
            // longhand: let window tests click a menu by name across fonts.
            .debug_selector(|| format!("app-menu-{name}"))
            .relative()
            .on_prepaint(move |bounds, _, cx| this.update(cx, |this, _| this.bottom = bounds.bottom()))
            .child(
                Button::new("menu")
                    .small()
                    .py_0p5()
                    .compact()
                    .ghost()
                    .map(|button| match mnemonic {
                        None => button.label(name),
                        Some(range) => {
                            let underline = HighlightStyle {
                                underline: Some(UnderlineStyle {
                                    thickness: px(1.),
                                    ..Default::default()
                                }),
                                ..Default::default()
                            };
                            button.child(StyledText::new(name).with_highlights([(range, underline)]))
                        }
                    })
                    .open(is_open)
                    .on_mouse_down(
                        MouseButton::Left,
                        window.listener_for(&cx.entity(), move |this, _, window, cx| {
                            // Stop propagation to avoid dragging the window.
                            window.prevent_default();
                            cx.stop_propagation();
                            this.toggle(window, cx);
                        }),
                    )
                    .on_click(cx.listener(Self::handle_trigger_click)),
            )
            .on_hover(cx.listener(Self::handle_hover))
            .when(is_open, |this| {
                this.child(
                    deferred(
                        anchored()
                            .anchor(gpui::Anchor::TopLeft)
                            .snap_to_window_with_margin(px(8.))
                            .child(
                                div()
                                    .size_full()
                                    .occlude()
                                    .top_1()
                                    .child(self.build_popup_menu(window, cx)),
                            ),
                    )
                    .extend_beyond_window(cx),
                )
            })
    }
}

// longhand: menu names with a mnemonic.
/// A menu's name without its `&` mnemonic marker, and the byte range of the
/// letter that follows the marker: `"&File"` is `File`, with `F` underlined.
/// `&&` is a literal `&`.
fn split_mnemonic(name: &str) -> (String, Option<std::ops::Range<usize>>) {
    let mut plain = String::with_capacity(name.len());
    let mut mnemonic = None;
    let mut chars = name.chars();
    while let Some(c) = chars.next() {
        if c != '&' {
            plain.push(c);
            continue;
        }
        match chars.next() {
            Some('&') => plain.push('&'),
            Some(letter) => {
                if mnemonic.is_none() {
                    mnemonic = Some(plain.len()..plain.len() + letter.len_utf8());
                }
                plain.push(letter);
            }
            None => {}
        }
    }
    (plain, mnemonic)
}

#[cfg(test)]
mod tests {
    use super::*;

    use gpui::TestAppContext;

    struct TestRoot {
        menu_bar: Entity<AppMenuBar>,
        first_focus: FocusHandle,
        second_focus: FocusHandle,
    }

    impl Render for TestRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(div().id("first").track_focus(&self.first_focus))
                .child(div().id("second").track_focus(&self.second_focus))
                .child(self.menu_bar.clone())
        }
    }

    #[gpui::test]
    fn preserves_action_context_while_switching_menus(cx: &mut TestAppContext) {
        let (root, cx) = cx.add_window_view(|window, cx| {
            let first_focus = cx.focus_handle();
            let second_focus = cx.focus_handle();
            first_focus.focus(window, cx);

            TestRoot {
                menu_bar: cx.new(|_| AppMenuBar {
                    menus: Vec::new(),
                    selected_index: None,
                    action_context: None,
                    scroll_handle: ScrollHandle::new(),
                    select_first: false,
                }),
                first_focus,
                second_focus,
            }
        });

        let (menu_bar, first_focus, second_focus) = root.read_with(cx, |root, _| {
            (
                root.menu_bar.clone(),
                root.first_focus.clone(),
                root.second_focus.clone(),
            )
        });

        menu_bar.update_in(cx, |menu_bar, window, cx| {
            menu_bar.set_selected_index(Some(0), window, cx);
            assert_eq!(menu_bar.action_context.as_ref(), Some(&first_focus));

            second_focus.focus(window, cx);
            menu_bar.set_selected_index(Some(1), window, cx);
            assert_eq!(menu_bar.action_context.as_ref(), Some(&first_focus));

            menu_bar.set_selected_index(None, window, cx);
            assert!(menu_bar.action_context.is_none());
            assert_eq!(window.focused(cx).as_ref(), Some(&first_focus));

            second_focus.focus(window, cx);
            menu_bar.set_selected_index(Some(0), window, cx);
            assert_eq!(menu_bar.action_context.as_ref(), Some(&second_focus));
        });
    }
}
