//! The binder: the project tree in the left panel.

use std::collections::HashMap;

use gpui_kit::SharedString;
use gpui_kit::component::tree::TreeItem;
use longhand_core::entity::EntityFile;
use longhand_core::note::NotePath;
use longhand_core::{Project, Slug};

use crate::ui_state::BinderTab;

mod refs;

pub use refs::{BinderRef, ManuscriptView, StoryView};

pub const MANUSCRIPT: BinderRef = BinderRef::Group("manuscript");
pub const UNPLACED: BinderRef = BinderRef::Group("unplaced");
pub const CODEX: BinderRef = BinderRef::Group("codex");
pub const CALENDARS: BinderRef = BinderRef::Group("calendars");
/// Research shares the Notes tab but has its own tree.
pub const RESEARCH: BinderRef = BinderRef::Group("research");
pub const NOTES: BinderRef = BinderRef::Group("notes");
pub const EDITORIAL: BinderRef = BinderRef::Group("editorial");

/// The World divider separates Codex types (including Events) from
/// Timeline, Knowledge Matrix and Calendars.
pub const CODEX_RECORDS_DIVIDER: &str = "divider:codex-records";
/// The row of the line that sets Notes apart from the sections above it.
pub const NOTES_DIVIDER: &str = "divider:notes";

/// The sections whose rows have a color of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Manuscript,
    Codex,
}

impl Section {
    /// The binder section whose color this row's icon uses.
    /// Documents and entries keep the ordinary color, so lists
    /// stay easy to read (`docs/design/sections/README.md`, "The binder").
    pub fn of_row(id: &SharedString) -> Option<Self> {
        if [MANUSCRIPT, UNPLACED].iter().any(|row| row.id() == *id) {
            return Some(Self::Manuscript);
        }
        if [CODEX, CALENDARS].iter().any(|row| row.id() == *id)
            || *id == BinderRef::View(StoryView::Timeline).id()
            || *id == BinderRef::View(StoryView::Knowledge).id()
        {
            return Some(Self::Codex);
        }
        match id.split_once(':')?.0 {
            "section" => Some(Self::Manuscript),
            "type" => Some(Self::Codex),
            _ => None,
        }
    }
}

/// Build the binder tree for the active sidebar `tab`, or across all three
/// sections when `filter` is non-empty.
pub fn items_for_tab(
    project: &Project,
    tab: BinderTab,
    filter: &str,
    expanded: &HashMap<SharedString, bool>,
    empty_types: bool,
) -> Vec<TreeItem> {
    let filter = filter.trim();
    if !filter.is_empty() {
        return items(project, filter, expanded, empty_types);
    }
    let hit = |_: &str| false;
    match tab {
        BinderTab::Manuscript => manuscript_roots(project, false, &hit),
        BinderTab::Codex => codex_item(project, false, &hit, expanded, empty_types).into_iter().collect(),
        BinderTab::Notes => notes_and_research_roots(project, false, &hit, expanded, false),
    }
}

/// Build the full tree for cross-tab filtering and tests. Show matches on
/// titles and entry aliases with their ancestors expanded. A matching
/// folder or Codex type brings all its children into view.
pub fn items(
    project: &Project,
    filter: &str,
    expanded: &HashMap<SharedString, bool>,
    empty_types: bool,
) -> Vec<TreeItem> {
    let filter = filter.trim();
    let filtering = !filter.is_empty();
    let hit = |text: &str| filtering && crate::fuzzy::matches(filter, text);
    let mut roots = manuscript_roots(project, filtering, &hit);
    roots.extend(codex_item(project, filtering, &hit, expanded, empty_types));
    let has_above = !roots.is_empty();
    roots.extend(notes_and_research_roots(project, filtering, &hit, expanded, has_above));
    roots
}

fn manuscript_roots(project: &Project, filtering: bool, hit: &dyn Fn(&str) -> bool) -> Vec<TreeItem> {
    let mut rows = Vec::new();
    if filtering {
        for view in ManuscriptView::ALL {
            if hit(view.label()) || view.keywords().iter().copied().any(hit) {
                rows.push(TreeItem::new(BinderRef::Manuscript(view).id(), view.label()));
            }
        }
    }
    rows.extend(section_items(project, filtering, hit));
    // An explicit manuscript takes the place of the single novel's row.
    // Its peers share the same depth, including folders of manuscripts.
    let mut roots = if project.manuscripts().next().is_some() {
        rows
    } else if !filtering || !rows.is_empty() {
        vec![TreeItem::new(MANUSCRIPT.id(), "Manuscript").expanded(true).children(rows)]
    } else {
        Vec::new()
    };

    let unplaced: Vec<_> = project
        .unplaced_documents()
        .into_iter()
        .filter(|id| !filtering || hit(&document_label(project, id)))
        .map(|id| document_item(project, id))
        .collect();
    if !unplaced.is_empty() {
        roots.push(TreeItem::new(UNPLACED.id(), "Unplaced scenes").expanded(true).children(unplaced));
    }
    roots
}

fn notes_and_research_roots(
    project: &Project,
    filtering: bool,
    hit: &dyn Fn(&str) -> bool,
    expanded: &HashMap<SharedString, bool>,
    divide_before_notes: bool,
) -> Vec<TreeItem> {
    let notes = notes_item(project, filtering, hit, expanded);
    let research = research_item(project, filtering, hit, expanded);
    let mut roots = Vec::new();
    if notes.is_some() || research.is_some() {
        if divide_before_notes {
            // Nothing to select, open or right-click.
            roots.push(TreeItem::new(NOTES_DIVIDER, "").disabled(true));
        }
        roots.extend(notes);
        if !divide_before_notes && !roots.is_empty() && research.is_some() {
            roots.push(TreeItem::new(NOTES_DIVIDER, "").disabled(true));
        }
        roots.extend(research);
    }
    roots
}

fn document_label(project: &Project, id: &Slug) -> String {
    project.document(id).map(crate::scene_title::label).unwrap_or_else(|| format!("{id} (missing)"))
}

fn document_item(project: &Project, id: &Slug) -> TreeItem {
    TreeItem::new(BinderRef::Document(id.clone()).id(), document_label(project, id))
}

/// Build folder and document rows from the manuscript structure.
fn section_items(project: &Project, filtering: bool, hit: &dyn Fn(&str) -> bool) -> Vec<TreeItem> {
    let sections = &project.structure.sections;
    let parents = project.structure.parents();
    let mut made: HashMap<Option<usize>, Vec<TreeItem>> = HashMap::new();
    let mut shown = vec![false; sections.len()];
    for (ix, section) in sections.iter().enumerate() {
        let above = parents.get(ix).copied().flatten().and_then(|p| shown.get(p).copied()).unwrap_or(!filtering);
        if let Some(shown) = shown.get_mut(ix) {
            *shown = above || hit(&section.title);
        }
    }
    let levels = project.levels();
    for (ix, (section, (parent, all))) in sections.iter().zip(parents.into_iter().zip(shown)).enumerate().rev() {
        // A document has one row keyed by its prose ID. Its section ID
        // identifies the placement (docs/spec/project.md#project-011).
        if section.is_file(levels)
            && let [scene_id] = section.scenes.as_slice()
        {
            if all || hit(&document_label(project, scene_id)) {
                made.entry(parent).or_default().push(document_item(project, scene_id));
            }
            continue;
        }
        let documents = section.scenes.iter().filter(|id| all || hit(&document_label(project, id)));
        let mut children: Vec<TreeItem> = documents.map(|id| document_item(project, id)).collect();
        children.extend(made.remove(&Some(ix)).unwrap_or_default().into_iter().rev());
        if all || !children.is_empty() {
            let row = TreeItem::new(BinderRef::Section(section.id.clone()).id(), section.title.clone());
            made.entry(parent).or_default().push(row.expanded(true).children(children));
        }
    }
    made.remove(&None).unwrap_or_default().into_iter().rev().collect()
}

/// "Characters (3)", or "Characters" when there are none.
fn counted(name: &str, n: usize) -> String {
    if n == 0 { name.to_owned() } else { format!("{name} ({n})") }
}

/// Keep a Codex type visible if it has entries anywhere in its subtree
/// or the binder should also show it when empty.
pub(crate) fn visible_type(project: &Project, kind: &Slug, everything: bool) -> bool {
    project.entity_type(kind).is_some_and(|ty| everything || ty.is_shown_when_empty(kind)
        || !project.entities_in_subtree(kind).is_empty())
}

fn codex_type_item(
    project: &Project,
    kind: &Slug,
    is_subtype: bool,
    parent_matched: bool,
    filtering: bool,
    hit: &dyn Fn(&str) -> bool,
    everything: bool,
) -> Option<TreeItem> {
    let ty = project.entity_type(kind)?;
    let total_entries = project.entities_in_subtree(kind).len();
    if !visible_type(project, kind, everything) {
        return None;
    }
    let display = if is_subtype { ty.name.clone() } else { capitalize(ty.plural.as_str()) };
    let label = counted(&display, total_entries);
    let all = !filtering || parent_matched || hit(&ty.name) || hit(ty.plural.as_str());
    let shown = |e: &EntityFile| hit(&e.meta().name) || e.meta().aliases.iter().any(|a| hit(a));
    let entry_item =
        |e: &EntityFile| TreeItem::new(BinderRef::Entity(e.meta().id.clone()).id(), e.meta().name.clone());

    let mut children = Vec::new();
    for (child_id, _) in project.entity_type_children(Some(kind)) {
        if let Some(item) = codex_type_item(project, child_id, true, all, filtering, hit, everything) {
            children.push(item);
        }
    }
    for entry in project.binder_entries(kind) {
        if all || shown(entry) {
            children.push(entry_item(entry));
        }
    }
    let expanded = if is_subtype { true } else { filtering };
    (all || !children.is_empty())
        .then(|| TreeItem::new(BinderRef::EntityType(kind.clone()).id(), label).expanded(expanded).children(children))
}

/// The Codex: entity types first (including Events), then a visual divider,
/// then world visualizers (Timeline, Knowledge Matrix) and Calendars.
fn codex_item(
    project: &Project,
    filtering: bool,
    hit: &dyn Fn(&str) -> bool,
    _expanded: &HashMap<SharedString, bool>,
    empty_types: bool,
) -> Option<TreeItem> {
    let everything = filtering || empty_types;
    let codex_hit = !filtering || hit("Codex");
    let mut rows: Vec<TreeItem> = project
        .entity_type_children(None)
        .into_iter()
        .filter_map(|(kind, _)| codex_type_item(project, kind, false, codex_hit, filtering, hit, everything))
        .collect();

    let mut world_rows = Vec::new();

    if !filtering || codex_hit || hit("Timeline") {
        world_rows.push(TreeItem::new(BinderRef::View(StoryView::Timeline).id(), "Timeline"));
    }

    if !filtering || codex_hit || hit("Knowledge Matrix") || hit("Knowledge") || hit("Facts") {
        let total_facts = project.records::<longhand_core::story::Fact>().len();
        let label = counted("Knowledge Matrix", total_facts);
        world_rows.push(TreeItem::new(BinderRef::View(StoryView::Knowledge).id(), label));
    }

    // Calendars.
    let own = project.calendars().iter().any(|(id, _)| project.calendar_text(id).is_some());
    let cal_all = codex_hit || hit("Calendars");
    let calendars: Vec<TreeItem> = project
        .calendars()
        .iter()
        .filter(|(id, _)| project.calendar_text(id).is_some() || *id == project.calendars().default_id())
        .filter(|(_, c)| cal_all || hit(&c.name))
        .map(|(id, c)| TreeItem::new(BinderRef::Calendar(id.clone()).id(), c.name.clone()))
        .collect();
    if (own || everything) && (cal_all || !calendars.is_empty()) {
        world_rows.push(TreeItem::new(CALENDARS.id(), "Calendars").expanded(filtering).children(calendars));
    }

    if !rows.is_empty() && !world_rows.is_empty() {
        rows.push(TreeItem::new(CODEX_RECORDS_DIVIDER, "World").disabled(true));
    }
    rows.extend(world_rows);

    (!filtering || !rows.is_empty()).then(|| TreeItem::new(CODEX.id(), "Codex").expanded(true).children(rows))
}

/// Notes, with its folders and what is in them.
fn notes_item(
    project: &Project,
    filtering: bool,
    hit: &dyn Fn(&str) -> bool,
    expanded: &HashMap<SharedString, bool>,
) -> Option<TreeItem> {
    let whole = !filtering || hit("Notes");
    let row = |id: SharedString, label: String, open: bool| {
        let open = filtering || expanded.get(&id).copied().unwrap_or(open);
        TreeItem::new(id, label).expanded(open)
    };
    fn inside(
        project: &Project,
        folder: Option<&NotePath>,
        whole: bool,
        hit: &dyn Fn(&str) -> bool,
        row: &dyn Fn(SharedString, String, bool) -> TreeItem,
    ) -> Vec<TreeItem> {
        let (folders, notes) = project.notes_in(folder);
        let folders = folders.into_iter().filter_map(|folder| {
            let whole = whole || hit(folder.file_name());
            let children = inside(project, Some(folder), whole, hit, row);
            let item = row(BinderRef::NoteFolder(folder.clone()).id(), folder.file_name().to_owned(), false);
            (whole || !children.is_empty()).then(|| item.children(children))
        });
        let mut files: Vec<_> = notes.into_iter().map(|note| (note.name(), BinderRef::Note(note.clone()))).collect();
        for path in project.note_files().keys() {
            let Some(file) = NotePath::from_project(path) else { continue };
            if file.parent().as_ref() == folder && let Some(name) = path.rsplit('/').next() {
                files.push((name, BinderRef::Research(path.clone())));
            }
        }
        files.sort_by(|(a, _), (b, _)| longhand_core::filename::natural_cmp(a, b));
        folders.chain(files.into_iter().filter(|(name, _)| whole || hit(name))
            .map(|(name, item)| TreeItem::new(item.id(), name.to_owned()))).collect()
    }
    let children = inside(project, None, whole, hit, &row);
    (whole || !children.is_empty()).then(|| row(NOTES.id(), "Notes".to_owned(), true).children(children))
}

/// Build the tree from the bottom up, with folders ahead of files.
fn research_item(
    project: &Project,
    filtering: bool,
    hit: &dyn Fn(&str) -> bool,
    expanded: &HashMap<SharedString, bool>,
) -> Option<TreeItem> {
    use longhand_core::research::Entry;
    let files = project.research();
    if files.is_empty() {
        return None;
    }
    let whole = !filtering || hit("Research");
    let mut children = HashMap::<&str, Vec<(bool, TreeItem)>>::new();
    let mut visible = std::collections::HashSet::new();
    for path in files.keys() {
        let Some((parent, name)) = path.rsplit_once('/') else { continue };
        if whole || visible.contains(parent) || hit(name) {
            visible.insert(path.as_str());
        }
    }
    let take = |mut rows: Vec<(bool, TreeItem)>| {
        rows.reverse();
        rows.sort_by_key(|(file, _)| *file);
        rows.into_iter().map(|(_, item)| item).collect::<Vec<_>>()
    };
    for (path, entry) in files.iter().rev() {
        let Some((parent, name)) = path.rsplit_once('/') else { continue };
        let nested = children.remove(path.as_str()).unwrap_or_default();
        if !visible.contains(path.as_str()) && nested.is_empty() {
            continue;
        }
        let file = matches!(entry, Entry::File { .. });
        let page = NotePath::page_path(path).filter(|p| project.note(p).is_some());
        let label = page.as_ref().map_or(name, NotePath::name);
        let row = if let Some(page) = page.as_ref() { BinderRef::Note(page.clone()) }
            else if file { BinderRef::Research(path.clone()) } else { BinderRef::ResearchFolder(path.clone()) };
        let open = filtering || expanded.get(&row.id()).copied().unwrap_or(false);
        let item = TreeItem::new(row.id(), label.to_owned()).expanded(open).children(take(nested));
        children.entry(parent).or_default().push((file, item));
    }
    let rows = take(children.remove("research")?);
    let open = filtering || expanded.get(&RESEARCH.id()).copied().unwrap_or(true);
    Some(TreeItem::new(RESEARCH.id(), "Research").expanded(open).children(rows))
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_structure_of_a_section_has_its_color() {
        let slug = |s: &str| Slug::new(s).unwrap();
        let section = |row: BinderRef| Section::of_row(&row.id());
        for row in [MANUSCRIPT, UNPLACED, BinderRef::Section(slug("one"))] {
            assert_eq!(section(row.clone()), Some(Section::Manuscript), "{row:?}");
        }
        for row in [
            CODEX,
            CALENDARS,
            BinderRef::View(StoryView::Timeline),
            BinderRef::View(StoryView::Knowledge),
            BinderRef::EntityType(slug("character")),
            BinderRef::EntityType(slug("character-main")),
            BinderRef::EntityType(slug("event")),
        ] {
            assert_eq!(section(row.clone()), Some(Section::Codex), "{row:?}");
        }
        for row in [
            NOTES,
            EDITORIAL,
            BinderRef::Note(NotePath::new("type:a.md").unwrap()),
            BinderRef::Document(slug("one")),
            BinderRef::Entity(slug("mara")),
        ] {
            assert_eq!(section(row.clone()), None, "{row:?}");
        }
    }
}
