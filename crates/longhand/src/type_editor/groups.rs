//! The groups of an entity type in its editor: a name each, in the order
//! the binder shows them (`docs/design/sections/codex.md`, "Groups").
//!
//! Sheets name a group by its id, which the writer doesn't see here: it is
//! made from the name, and stays as it is once the group has been saved and
//! has entries, so renaming a group doesn't touch them.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{GroupDef, default_groups};

use super::TypeEditor;

/// One group, as edited.
pub(super) struct GroupRow {
    uid: usize,
    /// The group as loaded; `None` for one added here, whose id follows its
    /// name until entries use it.
    def: Option<GroupDef>,
    name: Entity<InputState>,
    _subscription: Subscription,
}

impl TypeEditor {
    pub(super) fn build_group(
        &mut self,
        def: Option<GroupDef>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> GroupRow {
        let uid = self.next_uid;
        self.next_uid += 1;
        let value = def.as_ref().map(|g| g.name.clone()).unwrap_or_default();
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name").default_value(value));
        let subscription = cx.subscribe(&name, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                Self::changed(cx);
            }
        });
        GroupRow { uid, def, name, _subscription: subscription }
    }

    /// The groups as edited, or why they can't be saved yet.
    pub(super) fn group_defs(&self, cx: &App) -> Result<Vec<GroupDef>, String> {
        let mut groups: Vec<GroupDef> = Vec::with_capacity(self.groups.len());
        for (n, row) in self.groups.iter().enumerate() {
            let name = row.name.read(cx).value().trim().to_owned();
            if name.is_empty() {
                return Err(format!("Group {} needs a name.", n + 1));
            }
            if groups.iter().any(|g| g.name.to_lowercase() == name.to_lowercase()) {
                return Err(format!("Two groups are called “{name}”."));
            }
            let mut group = match &row.def {
                Some(def) => def.clone(),
                None => {
                    let base = Slug::from_title(&name).unwrap_or_else(|| Slug::new("group").expect("valid"));
                    let id = Slug::unique(base, |id| {
                        groups.iter().any(|g| &g.id == id)
                            || self.groups.iter().any(|r| r.def.as_ref().is_some_and(|g| &g.id == id))
                    });
                    GroupDef::new(id, "")
                }
            };
            group.name = name;
            groups.push(group);
        }
        Ok(groups)
    }

    /// Entries have been put in a group added here: its id stays from now on.
    pub(super) fn keep_used_group_ids(&mut self, cx: &App) {
        let Ok(defs) = self.group_defs(cx) else { return };
        for (row, def) in self.groups.iter_mut().zip(defs) {
            if row.def.is_none() && self.usage.groups.contains_key(def.id.as_str()) {
                row.def = Some(def);
            }
        }
    }

    pub(super) fn add_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.build_group(None, window, cx);
        row.name.update(cx, |name, cx| name.focus(window, cx));
        self.groups.push(row);
        Self::changed(cx);
    }

    /// The groups a new novel's type has, for one that has none.
    fn add_default_groups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for def in default_groups(&self.id) {
            let row = self.build_group(Some(def), window, cx);
            self.groups.push(row);
        }
        Self::changed(cx);
    }

    pub(super) fn remove_group(&mut self, uid: usize, cx: &mut Context<Self>) {
        self.groups.retain(|r| r.uid != uid);
        Self::changed(cx);
    }

    /// Move a group up (`-1`) or down (`1`).
    pub(super) fn move_group(&mut self, uid: usize, by: isize, cx: &mut Context<Self>) {
        let Some(ix) = self.groups.iter().position(|r| r.uid == uid) else { return };
        let Some(to) = ix.checked_add_signed(by).filter(|to| *to < self.groups.len()) else { return };
        self.groups.swap(ix, to);
        Self::changed(cx);
    }

    #[cfg(test)]
    pub(super) fn group_rows(&self) -> Vec<(usize, Entity<InputState>)> {
        self.groups.iter().map(|r| (r.uid, r.name.clone())).collect()
    }

    fn render_group(&self, n: usize, row: &GroupRow, cx: &mut Context<Self>) -> impl IntoElement {
        let uid = row.uid;
        let count = row.def.as_ref().and_then(|g| self.usage.groups.get(g.id.as_str())).copied().unwrap_or(0);
        let usage = match count {
            0 => "empty".to_owned(),
            1 => "1 entry".to_owned(),
            n => format!("{n} entries"),
        };
        h_flex()
            .gap_2()
            .py_0p5()
            .child(div().w(px(320.)).flex_none().child(Input::new(&row.name).small()))
            .child(div().flex_1().text_xs().text_color(cx.theme().muted_foreground).child(usage))
            .child(
                Button::new(("group-up", uid))
                    .ghost()
                    .xsmall()
                    .icon(IconName::ArrowUp)
                    .tooltip(if n == 0 { "It is first already" } else { "Move up" })
                    .disabled(n == 0)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.move_group(uid, -1, cx))),
            )
            .child(
                Button::new(("group-down", uid))
                    .ghost()
                    .xsmall()
                    .icon(IconName::ArrowDown)
                    .tooltip(if n + 1 == self.groups.len() { "It is last already" } else { "Move down" })
                    .disabled(n + 1 == self.groups.len())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.move_group(uid, 1, cx))),
            )
            .child(
                Button::new(("group-remove", uid))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Delete)
                    .tooltip("Remove group; its entries are kept")
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_group(uid, cx))),
            )
    }

    pub(super) fn render_groups(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let rows: Vec<_> =
            self.groups.iter().enumerate().map(|(n, row)| self.render_group(n, row, cx).into_any_element()).collect();
        let offer_defaults = self.groups.is_empty() && !default_groups(&self.id).is_empty();
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .pt_3()
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().font_semibold().text_sm().child("Groups"))
                    .child(div().text_xs().text_color(muted).child("Optional. How the binder groups entries of this type.")),
            )
            .children(rows)
            .child(
                h_flex()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("add-group")
                            .small()
                            .outline()
                            .icon(IconName::Plus)
                            .label("Add group")
                            .tooltip("Add a group for entries of this type")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_group(window, cx))),
                    )
                    .when(offer_defaults, |this| {
                        this.child(
                            Button::new("add-default-groups")
                                .small()
                                .ghost()
                                .label("Add the default groups")
                                .tooltip("The groups this type has in a new novel")
                                .on_click(
                                    cx.listener(|this, _: &ClickEvent, window, cx| this.add_default_groups(window, cx)),
                                ),
                        )
                    }),
            )
    }
}
