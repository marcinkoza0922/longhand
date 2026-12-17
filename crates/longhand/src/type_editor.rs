//! Codex-specific details in Project settings: name, folder, icon and groups.

use std::collections::HashMap;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{EntityType, RESERVED_FOLDERS};

use crate::sheet::{form_row, tab_moves_focus};

mod groups;
mod icons;

use groups::GroupRow;

pub const CONTEXT: &str = "TypeEditor";

/// The sheets that use a type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypeUsage {
    pub entities: usize,
    /// How many sheets name each group, by id.
    pub groups: HashMap<String, usize>,
}

pub struct TypeEditor {
    id: Slug,
    ty: EntityType,
    usage: TypeUsage,
    name: Entity<InputState>,
    plural: Entity<InputState>,
    groups: Vec<GroupRow>,
    next_uid: usize,
    _subscriptions: Vec<Subscription>,
}

impl TypeEditor {
    /// `usage` is how many sheets use the type, shown for context.
    pub fn new(id: Slug, ty: EntityType, usage: TypeUsage, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = |value: String, placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value));
            let subscription = cx.subscribe(&input, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
            (input, subscription)
        };
        let (name, s1) = input(ty.name.clone(), "Name", window, cx);
        let (plural, s2) = input(ty.plural.to_string(), "characters", window, cx);
        let mut this = Self {
            id,
            ty: ty.clone(),
            usage,
            name,
            plural,
            groups: Vec::new(),
            next_uid: 0,
            _subscriptions: vec![s1, s2],
        };
        for def in ty.groups {
            let row = this.build_group(Some(def), window, cx);
            this.groups.push(row);
        }
        this
    }

    pub fn entity_type(&self, cx: &App) -> Result<EntityType, String> {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
        let name = text(&self.name);
        if name.is_empty() {
            return Err("The type needs a name.".into());
        }
        let plural = text(&self.plural);
        if plural.is_empty() {
            return Err("The type needs a folder name (plural).".into());
        }
        let plural = Slug::new(plural.clone()).map_err(|_| {
            format!("“{plural}” can't be a folder name: use lowercase letters, digits and single dashes.")
        })?;
        if RESERVED_FOLDERS.contains(&plural.as_str()) {
            return Err(format!("“{plural}” is a folder of the Codex's own; choose another folder name."));
        }
        let icon = self.ty.icon.clone();

        let groups = self.group_defs(cx)?;
        let fields = self.ty.fields.clone();
        Ok(EntityType { id: self.ty.id.clone(), name, plural, icon, groups, fields, extra: self.ty.extra.clone() })
    }

    /// Focus the name field.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }

    /// Live draft `(name, plural, icon, group_names)` for tree and sheet previews.
    pub fn preview_snapshot(&self, cx: &App) -> (String, String, Option<String>, Vec<String>) {
        let name = self.name.read(cx).value().trim().to_owned();
        let plural = self.plural.read(cx).value().trim().to_owned();
        let groups = self.group_names(cx);
        (
            if name.is_empty() { self.ty.name.clone() } else { name },
            if plural.is_empty() { self.ty.plural.to_string() } else { plural },
            self.ty.icon.clone(),
            groups,
        )
    }
}

impl Render for TypeEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = self.entity_type(cx).err();
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let usage = match self.usage.entities {
            0 => "No entries use this type yet.".to_owned(),
            1 => "1 entry uses this type.".to_owned(),
            n => format!("{n} entries use this type."),
        };
        let header = v_flex()
            .gap_1p5()
            .child(
                h_flex()
                    .gap_2()
                    .items_baseline()
                    .child(div().font_semibold().child("Type details"))
                    .child(div().text_xs().text_color(muted).child(format!("codex/types/{}.toml", self.id)))
                    .child(div().text_xs().text_color(muted).child(usage)),
            )
            .child(form_row("Name", cx).child(div().flex_1().min_w_0().child(Input::new(&self.name).small())))
            .child(
                form_row("Plural", cx).child(
                    v_flex()
                        .gap_0p5()
                        .flex_1().min_w_0().child(Input::new(&self.plural).small())
                        .child(div().text_xs().text_color(muted).child(
                            "Folder under codex/. Use lowercase letters, digits and dashes.",
                        )),
                ),
            )
            .child(form_row("Icon", cx).child(self.icon_button(cx)));
        let column = v_flex()
            .w_full()
            .gap_2()
            .child(header)
            .children(error.map(|e| div().text_sm().text_color(danger).child(e)))
            .child(self.render_groups(cx));
        tab_moves_focus(div().id("type-editor").key_context(CONTEXT).child(column))
    }
}

#[cfg(test)]
mod tests;
