//! Shared grouped, collapsible font combobox delegate with live typeface
//! sample previews and cached installed font names.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::component::combobox::ComboboxState;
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

/// Group sorted names by family, with the base face first.
fn group_fonts<'a>(names: &'a [String], exclude: &str) -> Vec<Vec<&'a str>> {
    let mut groups: Vec<Vec<&str>> = Vec::new();
    let mut families: HashMap<&str, usize> = HashMap::new();
    for name in names {
        if name == exclude {
            continue;
        }
        // Only space-delimited prefixes can be base families. A family
        // need not be adjacent ("A", "A!", "A Bold").
        let parent = name.rmatch_indices(' ').find_map(|(end, _)| families.get(name.get(..end)?).copied());
        if let Some(group) = parent.and_then(|ix| groups.get_mut(ix)) {
            group.push(name);
        } else {
            families.insert(name.as_str(), groups.len());
            groups.push(vec![name]);
        }
    }
    groups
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

/// The group rows and their members are shared by every kept editor.
/// Values index the installed faces first, then the picker's own shortcuts.
/// Shortcuts appear first on screen and win when selecting by name.
#[derive(Default)]
struct Installed {
    faces: Vec<FontItem>,
    collapsed: Vec<FontItem>,
    indices: HashMap<SharedString, usize>,
}

#[derive(Default)]
struct Catalogs(HashMap<&'static str, Rc<Installed>>);
impl Global for Catalogs {}

impl Installed {
    fn new(names: &[String], exclude: &str) -> Self {
        let mut fonts = Self::default();
        for group in group_fonts(names, exclude) {
            let first = fonts.faces.len();
            for name in group {
                let label = SharedString::from(name.to_owned());
                let ix = fonts.faces.len();
                fonts.indices.insert(label.clone(), ix);
                fonts.faces.push(FontItem::new(ix, label.clone(), Some(label)));
            }
            if let Some(face) = fonts.faces.get(first) {
                let mut row = face.clone();
                let count = fonts.faces.len() - first;
                row.family_count = (count > 1).then_some(count);
                fonts.collapsed.push(row);
            }
        }
        fonts
    }
}

impl FontItem {
    fn new(ix: usize, label: SharedString, preview_font: Option<SharedString>) -> Self {
        Self { value: FontValue::Option(ix), label, preview_font, family_count: None, expanded: false, indented: false }
    }
}

#[derive(Clone)]
pub(crate) struct FontOptions {
    installed: Rc<Installed>,
    shortcuts: Vec<FontItem>,
}

impl FontOptions {
    pub(crate) fn new(exclude: &'static str, cx: &mut App) -> Self {
        let names = font_names(cx);
        let installed = cx
            .default_global::<Catalogs>()
            .0
            .entry(exclude)
            .or_insert_with(|| Rc::new(Installed::new(&names, exclude)))
            .clone();
        Self { installed, shortcuts: Vec::new() }
    }

    pub(crate) fn add(&mut self, label: SharedString, preview: Option<SharedString>) -> usize {
        let ix = self.installed.faces.len() + self.shortcuts.len();
        self.shortcuts.push(FontItem::new(ix, label, preview));
        ix
    }

    pub(crate) fn position(&self, name: &str) -> Option<usize> {
        self.shortcuts
            .iter()
            .position(|f| f.label.as_ref() == name)
            .map(|i| self.installed.faces.len() + i)
            .or_else(|| self.installed_position(name))
    }

    pub(crate) fn installed_position(&self, name: &str) -> Option<usize> {
        self.installed.indices.get(name).copied()
    }

    pub(crate) fn label(&self, ix: usize) -> Option<&SharedString> {
        let faces = &self.installed.faces;
        let item = faces.get(ix).or_else(|| self.shortcuts.get(ix.checked_sub(faces.len())?))?;
        Some(&item.label)
    }

    fn visible(&self, ix: usize, expanded: &HashSet<String>) -> bool {
        if ix >= self.installed.faces.len() {
            return true; // shortcuts
        }
        let families = &self.installed.collapsed;
        let end = families.partition_point(|item| {
            let FontValue::Option(first) = item.value;
            first <= ix
        });
        families
            .get(..end)
            .and_then(|rows| rows.last())
            .is_some_and(|row| row.value == FontValue::Option(ix) || expanded.contains(row.label.as_ref()))
    }

    pub(crate) fn sync_selection(
        &self,
        state: &Entity<ComboboxState<FontDelegate>>,
        selected: Option<usize>,
        expanded: &HashSet<String>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let current = state.read(cx).selected_value();
        if current == selected.map(FontValue::Option) {
            return;
        }
        // The combobox can't resolve a face inside a collapsed family.
        // Retrying it every frame would continually invalidate the window.
        if let Some(ix) = selected.filter(|&ix| self.visible(ix, expanded)) {
            state.update(cx, |cb, cx| cb.set_selected_values(&[FontValue::Option(ix)], window, cx));
        } else if current.is_some() {
            state.update(cx, |cb, cx| cb.clear_selection(cx));
        }
    }
}

/// Delegate backing a grouped font `ComboboxState`. Only allocate a
/// picker-specific list when the writer searches or expands a family.
pub(crate) struct FontDelegate {
    options: FontOptions,
    expanded: Rc<RefCell<HashSet<String>>>,
    query: String,
    visible: Option<Vec<FontItem>>,
    on_toggle: ToggleCallback,
}

impl FontDelegate {
    pub(crate) fn new(options: FontOptions, expanded: Rc<RefCell<HashSet<String>>>) -> Self {
        let mut this =
            Self { options, expanded, query: String::new(), visible: None, on_toggle: Rc::new(RefCell::new(None)) };
        this.rebuild();
        this
    }

    pub(crate) fn set_on_toggle(&self, f: impl Fn(&str, &mut Window, &mut App) + 'static) {
        *self.on_toggle.borrow_mut() = Some(Box::new(f));
    }

    fn rebuild(&mut self) {
        let fonts = &self.options.installed;
        let shortcuts = &self.options.shortcuts;
        let query = self.query.trim().to_lowercase();
        let expanded = self.expanded.borrow();
        self.visible = if !query.is_empty() {
            let words: Vec<_> = query.split_whitespace().collect();
            Some(
                shortcuts
                    .iter()
                    .chain(&fonts.faces)
                    .filter(|item| {
                        let label = item.label.to_lowercase();
                        words.iter().all(|word| label.contains(word))
                    })
                    .cloned()
                    .collect(),
            )
        } else if expanded.is_empty() {
            None
        } else {
            let mut rows = shortcuts.clone();
            for item in &fonts.collapsed {
                let mut row = item.clone();
                row.expanded = item.family_count.is_some() && expanded.contains(item.label.as_ref());
                let show = row.expanded;
                rows.push(row);
                if show && let Some(count) = item.family_count {
                    let FontValue::Option(first) = item.value;
                    rows.extend(fonts.faces.iter().skip(first + 1).take(count - 1).cloned().map(|mut face| {
                        face.indented = true;
                        face
                    }));
                }
            }
            Some(rows)
        };
    }

    fn rows(&self) -> (&[FontItem], &[FontItem]) {
        match &self.visible {
            Some(rows) => (rows, &[]),
            None => (&self.options.shortcuts, &self.options.installed.collapsed),
        }
    }
}

impl SearchableListDelegate for FontDelegate {
    type Item = FontItem;

    fn items_count(&self, _section: usize) -> usize {
        let (first, rest) = self.rows();
        first.len() + rest.len()
    }

    fn item(&self, ix: IndexPath) -> Option<&Self::Item> {
        let (first, rest) = self.rows();
        first.get(ix.row).or_else(|| rest.get(ix.row.checked_sub(first.len())?))
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        Self::Item: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        let (first, rest) = self.rows();
        first.iter().chain(rest).position(|item| item.value() == value).map(|row| IndexPath::default().row(row))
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

        let row =
            h_flex()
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
                .child(div().flex_none().w(px(16.)).flex().justify_end().when(checked, |this| {
                    this.child(Icon::new(IconName::Check).xsmall().text_color(theme.foreground))
                }));
        Some(row.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::{FontDelegate, FontOptions, FontValue, Installed, SearchableListDelegate, group_fonts};
    use std::rc::Rc;

    #[test]
    fn shared_faces_keep_their_values_across_expansion_search_and_shortcuts() {
        let names = ["A", "A!", "A Bold", "A Bold Italic", "Book"].map(str::to_owned);
        let mut options = FontOptions { installed: Rc::new(Installed::new(&names, "Book")), shortcuts: vec![] };
        assert_eq!(options.position("Book"), None);
        let regular = FontDelegate::new(options.clone(), Default::default());
        let variant = options.installed_position("A Bold").unwrap();
        let recent = options.add("A Bold".into(), None);
        assert_eq!(options.position("A Bold"), Some(recent));
        let mut picker = FontDelegate::new(options, Default::default());
        assert_eq!(picker.items_count(0), 3);
        assert!(picker.options.visible(recent, &picker.expanded.borrow()));
        assert!(!picker.options.visible(variant, &picker.expanded.borrow()));
        assert!(picker.position(&FontValue::Option(variant)).is_none());
        picker.expanded.borrow_mut().insert("A".into());
        picker.rebuild();
        assert!(picker.options.visible(variant, &picker.expanded.borrow()));
        let row = picker.position(&FontValue::Option(variant)).unwrap();
        assert!(picker.item(row).unwrap().indented);
        picker.query = "italic BOLD".into();
        picker.rebuild();
        assert_eq!(picker.items_count(0), 1);
        let FontValue::Option(ix) = picker.item(Default::default()).unwrap().value;
        assert_eq!(picker.options.label(ix).unwrap().as_ref(), "A Bold Italic");
        assert_eq!(regular.items_count(0), 2);
        assert!(regular.position(&FontValue::Option(variant)).is_none());
    }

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
        assert_eq!(
            groups,
            [
                vec!["Cantarell", "Cantarell Extra Bold", "Cantarell Light"],
                vec!["Hack"],
                vec!["Inter", "Inter Display", "Inter Display Black"],
            ]
        );
    }
}
