//! Codex-specific details in Project settings: name, folder and icon.

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{EntityType, RESERVED_FOLDERS, builtins};

use crate::sheet::{form_row, tab_moves_focus};

mod icons;

pub const CONTEXT: &str = "TypeEditor";

/// The sheets that use a type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypeUsage {
    pub entities: usize,
}

pub struct TypeEditor {
    id: Slug,
    ty: EntityType,
    usage: TypeUsage,
    name: Entity<InputState>,
    plural: Entity<InputState>,
    show_when_empty: bool,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl TypeEditor {
    /// `usage` is how many sheets use the type, shown for context.
    pub fn new(id: Slug, ty: EntityType, usage: TypeUsage, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = |value: String, placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value));
            let subscription = cx.subscribe(&input, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.error = None;
                    cx.notify();
                }
            });
            (input, subscription)
        };
        let (name, s1) = input(ty.name.clone(), "Name", window, cx);
        let (plural, s2) = input(ty.plural.to_string(), "characters", window, cx);
        let show_when_empty = ty.is_shown_when_empty(&id);
        Self {
            id,
            ty,
            usage,
            name,
            plural,
            show_when_empty,
            error: None,
            _subscriptions: vec![s1, s2],
        }
    }

    pub fn entity_type(&self, cx: &App) -> Result<EntityType, String> {
        let is_builtin = builtins::is_builtin_top_level(&self.id);
        let (name, plural) = if is_builtin {
            (self.ty.name.clone(), self.ty.plural.clone())
        } else {
            let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
            let name = text(&self.name);
            if name.is_empty() {
                return Err("The type needs a name.".into());
            }
            if Slug::from_title(&name).is_none() {
                return Err("A type name needs at least one letter or digit.".into());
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
            (name, plural)
        };
        let icon = self.ty.icon.clone();
        let default_shown = EntityType::default_shown_when_empty(&self.id, self.ty.parent.is_some());
        let show_when_empty = if self.ty.show_when_empty.is_none() && self.show_when_empty == default_shown {
            None
        } else {
            Some(self.show_when_empty)
        };
        Ok(EntityType {
            id: self.ty.id.clone(),
            name,
            plural,
            icon,
            parent: self.ty.parent.clone(),
            hidden_fields: self.ty.hidden_fields.clone(),
            shown_fields: self.ty.shown_fields.clone(),
            no_auto_link: self.ty.no_auto_link,
            show_when_empty,
            fields: self.ty.fields.clone(),
            extra: self.ty.extra.clone(),
        })
    }

    /// Focus the name field.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }

    /// Show or clear a save-time error inside the modal.
    pub fn set_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }
}

impl Render for TypeEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = self.entity_type(cx).err().or_else(|| self.error.clone());
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let usage = match self.usage.entities {
            0 => "No entries use this type yet.".to_owned(),
            1 => "1 entry uses this type.".to_owned(),
            n => format!("{n} entries use this type."),
        };
        let is_builtin = builtins::is_builtin_top_level(&self.id);
        let name_row = if is_builtin {
            form_row("Name", cx).child(div().flex_1().min_w_0().text_sm().child(self.ty.name.clone()))
        } else {
            form_row("Name", cx).child(div().flex_1().min_w_0().child(Input::new(&self.name).small()))
        };
        let plural_row = if is_builtin {
            form_row("Plural", cx).child(
                v_flex()
                    .gap_0p5()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().child(self.ty.plural.to_string()))
                    .child(div().text_xs().text_color(muted).child("Built-in type names and folders are fixed.")),
            )
        } else {
            form_row("Plural", cx).child(
                v_flex()
                    .gap_0p5()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.plural).small())
                    .child(div().text_xs().text_color(muted).child(
                        "Folder under codex/. Use lowercase letters, digits and dashes.",
                    )),
            )
        };
        let header = v_flex()
            .gap_1p5()
            .child(
                h_flex()
                    .gap_2()
                    .items_baseline()
                    .child(div().text_xs().text_color(muted).child(format!("codex/types/{}.toml", self.id)))
                    .child(div().text_xs().text_color(muted).child(usage)),
            )
            .child(name_row)
            .child(plural_row)
            .child(form_row("Icon", cx).child(self.icon_button(cx)))
            .child(
                form_row("Binder", cx).child(
                    Checkbox::new("type-show-when-empty")
                        .debug_selector(|| "type-show-when-empty".into())
                        .checked(self.show_when_empty)
                        .label("Show in binder even when empty")
                        .on_click(cx.listener(|this, on: &bool, _, cx| {
                            this.show_when_empty = *on;
                            cx.notify();
                        })),
                ),
            );
        let column = v_flex()
            .w_full()
            .gap_2()
            .child(header)
            .children(error.map(|e| div().text_sm().text_color(danger).child(e)));
        tab_moves_focus(div().id("type-editor").key_context(CONTEXT).child(column))
    }
}

#[cfg(test)]
mod tests;
