//! Putting a name in the prose in the Codex without leaving the prose
//! (`docs/design/editor/entity-links.md`, "From the prose to the Codex"):
//! **Add to Codex…** makes an entry of it and **Another name for…** adds it
//! to an entry's other names. Either way the name is linked at once.

use gpui_kit::*;

use super::diagnostics::word_at;
use super::{SceneEditor, SceneEditorEvent};
use crate::create::{Create, What};
use crate::picker::{Picked, Picker, PickerItem};
use crate::workspace::NewEntity;

actions!(
    scene_editor,
    [
        /// Make an entry of the selected text, or of the word under the
        /// cursor, and stay here.
        AddToCodex,
        /// Make the selected text, or the word under the cursor, another
        /// name of an entry.
        AddAlias,
    ]
);

/// The longest text taken for a name, in characters.
const LONGEST: usize = 80;

/// The name in a piece of text: without the punctuation and emphasis around
/// it or a possessive ending. `None` if it can't be one: there are no
/// letters, or it is more than a line or too long.
fn name_in(text: &str) -> Option<String> {
    let text = text.trim_matches(|c: char| !c.is_alphanumeric());
    let text = text.strip_suffix("'s").or_else(|| text.strip_suffix("’s")).unwrap_or(text);
    let name = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let one_line = !text.contains('\n');
    (one_line && name.chars().any(char::is_alphabetic) && name.chars().count() <= LONGEST).then_some(name)
}

impl SceneEditor {
    /// The name that could go in the Codex: the selection's, or the word's
    /// under the cursor. `None` where that is a link, or a name an entry
    /// has already.
    pub(super) fn name_for_codex(&self, cx: &App) -> Option<String> {
        let cards = self.entity_cards()?;
        let selection = self.selection(cx);
        let range = if selection.is_empty() {
            if self.links.as_ref()?.target_at(selection.start).is_some() {
                return None;
            }
            word_at(&self.text, selection.start)?
        } else {
            selection
        };
        let name = name_in(self.text.get(range)?)?;
        let known = cards.values().any(|card| card.name == name || card.aliases.contains(&name));
        (!known).then_some(name)
    }

    fn on_add_to_codex(&mut self, _: &AddToCodex, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(name) = self.name_for_codex(cx) {
            cx.emit(SceneEditorEvent::Create(Create::new(What::Entry(None), name, |_, _, _| {})));
        }
    }

    /// New entry… with a name selected: of that name.
    fn on_new_entity(&mut self, _: &NewEntity, window: &mut Window, cx: &mut Context<Self>) {
        if self.selection(cx).is_empty() || self.name_for_codex(cx).is_none() {
            return cx.propagate();
        }
        self.on_add_to_codex(&AddToCodex, window, cx);
    }

    fn on_add_alias(&mut self, _: &AddAlias, window: &mut Window, cx: &mut Context<Self>) {
        let Some((alias, cards)) = self.name_for_codex(cx).zip(self.entity_cards()) else { return };
        let mut entries: Vec<_> = cards.values().collect();
        entries.sort_by_cached_key(|card| card.name.to_lowercase());
        let ids: Vec<_> = entries.iter().map(|card| card.id.clone()).collect();
        let items = entries.iter().map(|card| PickerItem::new(card.name.clone()).detail(card.type_name.clone())).collect();
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            format!("“{alias}” is another name for…"),
            items,
            "New entry",
            move |picked, _, cx| {
                let asked = this.update(cx, |_, cx| match picked {
                    Picked::Item(ix) => {
                        let Some(id) = ids.get(ix).cloned() else { return };
                        cx.emit(SceneEditorEvent::AddAlias(id, alias));
                    }
                    Picked::New(name) => {
                        let this = cx.entity().downgrade();
                        cx.emit(SceneEditorEvent::Create(Create::new(What::Entry(None), name, move |id, _, cx| {
                            let added = SceneEditorEvent::AddAlias(id, alias.clone());
                            this.update(cx, |_, cx| cx.emit(added)).ok(); // closed since
                        })));
                    }
                });
                asked.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    pub(super) fn to_codex_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div.on_action(cx.listener(Self::on_add_to_codex))
            .on_action(cx.listener(Self::on_new_entity))
            .on_action(cx.listener(Self::on_add_alias))
    }
}

#[cfg(test)]
mod tests {
    use super::name_in;

    #[test]
    fn a_name_is_taken_without_what_surrounds_it() {
        for (text, name) in [
            ("Lira Hale", "Lira Hale"),
            (" Lira’s ", "Lira"),
            ("Lira's", "Lira"),
            ("“Lira,”", "Lira"),
            ("*Sea Witch*.", "Sea Witch"),
            ("the Hales’", "the Hales"),
            ("O’Brien", "O’Brien"),
            ("Lira  Hale", "Lira Hale"),
            ("Łucja’s", "Łucja"),
        ] {
            assert_eq!(name_in(text).as_deref(), Some(name), "{text}");
        }
        for text in ["", "—", "1158", "One line.\nAnother.", &"long ".repeat(30)] {
            assert_eq!(name_in(text), None, "{text}");
        }
    }
}
