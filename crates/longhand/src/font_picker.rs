//! Shared grouped, collapsible font combobox delegate with live typeface
//! sample previews and cached installed font names.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::component::searchable_list::{SearchableListDelegate, SearchableListItem};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, IndexPath, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Sample text rendered in each font's own typeface inside the list.
const SAMPLE: &str = "Ag · Quick brown fox";

/// The installed fonts' names, sorted, read once.
struct FontNames(Rc<Vec<String>>);

impl Global for FontNames {}

pub(crate) fn font_names(cx: &mut App) -> Rc<Vec<String>> {
    if let Some(names) = cx.try_global::<FontNames>() {
        return names.0.clone();
    }
    let mut fonts = cx.text_system().all_font_names();
    fonts.sort();
    fonts.dedup();
    let names = Rc::new(fonts);
    cx.set_global(FontNames(names.clone()));
    names
}

/// A group of installed font names sharing a common base family name.
#[derive(Clone)]
pub(crate) struct FontGroup {
    /// Base family name (e.g. `"DejaVu Sans"` or `"Inter"`).
    pub(crate) family: String,
    /// Full font names belonging to this family (always non-empty).
    pub(crate) members: Vec<String>,
}

/// Group sorted font names so variants like `"DejaVu Sans Condensed"` or
/// `"Inter Display Black"` fold under their base family name.
pub(crate) fn group_fonts(names: &[String], exclude: &str) -> Vec<FontGroup> {
    let mut groups: Vec<FontGroup> = Vec::new();
    for name in names {
        if name == exclude {
            continue;
        }
        let parent = groups
            .iter()
            .enumerate()
            .rev()
            .find(|(_, g)| name.starts_with(g.family.as_str()) && name.as_bytes().get(g.family.len()) == Some(&b' '))
            .map(|(ix, _)| ix);
        if let Some(ix) = parent {
            if let Some(group) = groups.get_mut(ix) {
                group.members.push(name.clone());
            }
        } else {
            groups.push(FontGroup { family: name.clone(), members: vec![name.clone()] });
        }
    }
    groups
}

/// Display metadata for a font entry shown inside [`FontDelegate`].
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct FontEntry {
    pub(crate) label: SharedString,
    pub(crate) preview_font: Option<SharedString>,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum FontValue {
    /// Option index into the caller's font option list.
    Option(usize),
}

/// An entry shown in the font combobox list.
#[derive(Clone)]
pub(crate) struct FontItem {
    value: FontValue,
    label: SharedString,
    preview_font: Option<SharedString>,
    family_count: Option<usize>,
    expanded: bool,
    indented: bool,
}

impl SearchableListItem for FontItem {
    type Value = FontValue;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }

    fn matches(&self, query: &str) -> bool {
        let lower = self.label.to_lowercase();
        query.to_lowercase().split_whitespace().all(|word| lower.contains(word))
    }
}

/// Callback invoked when the user clicks a family's expand chevron.
type ToggleCallback = Rc<RefCell<Option<Box<dyn Fn(&str, &mut Window, &mut App)>>>>;

/// Delegate backing a grouped font `ComboboxState`.
pub(crate) struct FontDelegate {
    builtins: Vec<(usize, FontEntry)>,
    groups: Vec<(FontGroup, Vec<usize>)>,
    entries: Vec<FontEntry>,
    expanded: Rc<RefCell<HashSet<String>>>,
    query: String,
    visible: Vec<FontItem>,
    on_toggle: ToggleCallback,
}

impl FontDelegate {
    pub(crate) fn new(
        builtins: Vec<(usize, FontEntry)>,
        groups: Vec<(FontGroup, Vec<usize>)>,
        entries: Vec<FontEntry>,
        expanded: Rc<RefCell<HashSet<String>>>,
    ) -> Self {
        let mut this = Self {
            builtins,
            groups,
            entries,
            expanded,
            query: String::new(),
            visible: Vec::new(),
            on_toggle: Rc::new(RefCell::new(None)),
        };
        this.rebuild();
        this
    }

    pub(crate) fn set_on_toggle(&self, f: impl Fn(&str, &mut Window, &mut App) + 'static) {
        *self.on_toggle.borrow_mut() = Some(Box::new(f));
    }

    fn rebuild(&mut self) {
        self.visible.clear();
        let query = self.query.trim().to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        let matches = |label: &str| {
            if words.is_empty() {
                return true;
            }
            let lower = label.to_lowercase();
            words.iter().all(|w| lower.contains(w))
        };

        for (ix, opt) in &self.builtins {
            if matches(&opt.label) {
                self.visible.push(FontItem {
                    value: FontValue::Option(*ix),
                    label: opt.label.clone(),
                    preview_font: opt.preview_font.clone(),
                    family_count: None,
                    expanded: false,
                    indented: false,
                });
            }
        }

        let expanded = self.expanded.borrow();
        for (group, member_indices) in &self.groups {
            if !words.is_empty() {
                // While searching, show all matching fonts flat so hits inside
                // collapsed families are always visible.
                for &ix in member_indices {
                    if let Some(opt) = self.entries.get(ix)
                        && matches(&opt.label)
                    {
                        self.visible.push(FontItem {
                            value: FontValue::Option(ix),
                            label: opt.label.clone(),
                            preview_font: opt.preview_font.clone(),
                            family_count: None,
                            expanded: false,
                            indented: false,
                        });
                    }
                }
                continue;
            }

            let Some(&first_ix) = member_indices.first() else { continue };
            let Some(first_opt) = self.entries.get(first_ix) else { continue };
            if member_indices.len() == 1 {
                self.visible.push(FontItem {
                    value: FontValue::Option(first_ix),
                    label: first_opt.label.clone(),
                    preview_font: first_opt.preview_font.clone(),
                    family_count: None,
                    expanded: false,
                    indented: false,
                });
            } else {
                let is_expanded = expanded.contains(&group.family);
                self.visible.push(FontItem {
                    value: FontValue::Option(first_ix),
                    label: first_opt.label.clone(),
                    preview_font: first_opt.preview_font.clone(),
                    family_count: Some(member_indices.len()),
                    expanded: is_expanded,
                    indented: false,
                });
                if is_expanded {
                    for &ix in member_indices.iter().skip(1) {
                        if let Some(opt) = self.entries.get(ix) {
                            self.visible.push(FontItem {
                                value: FontValue::Option(ix),
                                label: opt.label.clone(),
                                preview_font: opt.preview_font.clone(),
                                family_count: None,
                                expanded: false,
                                indented: true,
                            });
                        }
                    }
                }
            }
        }
    }
}

impl SearchableListDelegate for FontDelegate {
    type Item = FontItem;

    fn items_count(&self, _section: usize) -> usize {
        self.visible.len()
    }

    fn item(&self, ix: IndexPath) -> Option<&Self::Item> {
        self.visible.get(ix.row)
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        Self::Item: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        self.visible.iter().position(|item| item.value() == value).map(|row| IndexPath::default().row(row))
    }

    fn perform_search(&mut self, query: &str, _window: &mut Window, _cx: &mut App) -> Task<()> {
        if self.query != query {
            self.query = query.to_owned();
            self.rebuild();
        }
        Task::ready(())
    }

    fn render_item(
        &self,
        _ix: IndexPath,
        item: &Self::Item,
        checked: bool,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let theme = cx.theme();
        let chevron = item.family_count.map(|count| {
            let family = item.label.to_string();
            let on_toggle = self.on_toggle.clone();
            let icon = if item.expanded { IconName::ChevronDown } else { IconName::ChevronRight };
            h_flex()
                .id(SharedString::from(format!("font-family-toggle-{family}")))
                .flex_none()
                .items_center()
                .gap_0p5()
                .px_1()
                .py_0p5()
                .rounded_sm()
                .text_color(theme.muted_foreground)
                .hover(|s| s.bg(theme.list_hover).text_color(theme.foreground))
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    if let Some(cb) = on_toggle.borrow().as_ref() {
                        cb(&family, window, cx);
                    }
                })
                .child(Icon::new(icon).xsmall())
                .child(div().text_xs().child(format!("{count}")))
        });

        let preview = item.preview_font.clone().map(|family| {
            div()
                .flex_none()
                .max_w(px(170.))
                .truncate()
                .text_sm()
                .font_family(family)
                .text_color(theme.muted_foreground)
                .child(SAMPLE)
        });

        let row = h_flex()
            .w_full()
            .min_w_0()
            .items_center()
            .gap_2()
            .when(item.indented, |this| this.pl_5())
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_1()
                    .children(chevron)
                    .child(div().min_w_0().truncate().text_sm().child(item.label.clone())),
            )
            .children(preview)
            .child(
                div()
                    .flex_none()
                    .w(px(16.))
                    .flex()
                    .justify_end()
                    .when(checked, |this| this.child(Icon::new(IconName::Check).xsmall().text_color(theme.foreground))),
            );
        Some(row.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::group_fonts;

    #[test]
    fn groups_font_variants_under_base_family() {
        let names = vec![
            "Cantarell".to_owned(),
            "Cantarell Extra Bold".to_owned(),
            "Cantarell Light".to_owned(),
            "Hack".to_owned(),
            "Inter".to_owned(),
            "Inter Display".to_owned(),
            "Inter Display Black".to_owned(),
        ];
        let groups = group_fonts(&names, "Literata");
        assert_eq!(groups.len(), 3);
        assert_eq!(groups.first().map(|g| g.family.as_str()), Some("Cantarell"));
        assert_eq!(groups.first().map(|g| g.members.len()), Some(3));
        assert_eq!(groups.get(1).map(|g| g.family.as_str()), Some("Hack"));
        assert_eq!(groups.get(1).map(|g| g.members.len()), Some(1));
        assert_eq!(groups.get(2).map(|g| g.family.as_str()), Some("Inter"));
        assert_eq!(groups.get(2).map(|g| g.members.len()), Some(3));
    }
}
