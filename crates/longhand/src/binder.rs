//! The binder: the project tree in the left panel.

use std::collections::HashMap;

use gpui_kit::SharedString;
use gpui_kit::component::tree::TreeItem;
use longhand_core::entity::{DEFAULT_TYPES, EntityFile};
use longhand_core::note::NotePath;
use longhand_core::story::time::TimeRef;
use longhand_core::story::{Event, Fact, Thread};
use longhand_core::{Project, Slug};

mod refs;

pub use refs::{BinderRef, Editorial, ManuscriptView, StoryView};

pub const MANUSCRIPT: BinderRef = BinderRef::Group("manuscript");
pub const UNPLACED: BinderRef = BinderRef::Group("unplaced");
pub const CODEX: BinderRef = BinderRef::Group("codex");
/// The Codex's last row.
pub const CALENDARS: BinderRef = BinderRef::Group("calendars");
/// The Story Tools row's groups.
pub const EVENTS: BinderRef = BinderRef::Group("events");
pub const FACTS: BinderRef = BinderRef::Group("facts");
pub const THREADS: BinderRef = BinderRef::Group("threads");
pub const FINDINGS: BinderRef = BinderRef::Group("findings");
/// Loose notes: what fits nowhere else, as the writer likes it.
pub const RESEARCH: BinderRef = BinderRef::Group("research");
pub const NOTES: BinderRef = BinderRef::Group("notes");
pub const EDITORIAL: BinderRef = BinderRef::Group("editorial");

/// The row of the line that sets Notes apart from the sections above it.
pub const NOTES_DIVIDER: &str = "divider:notes";

/// The sections whose rows have a color of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Manuscript,
    Codex,
}

impl Section {
    /// The section that the row with this id is part of the structure of,
    /// which colors its icon. Scenes and entries keep the ordinary color, so lists
    /// stay easy to read (`docs/design/sections/README.md`, "The binder").
    pub fn of_row(id: &SharedString) -> Option<Self> {
        if [MANUSCRIPT, UNPLACED].iter().any(|row| row.id() == *id) {
            return Some(Self::Manuscript);
        }
        if [CODEX, CALENDARS].iter().any(|row| row.id() == *id) {
            return Some(Self::Codex);
        }
        match id.split_once(':')?.0 {
            "section" => Some(Self::Manuscript),
            "type" => Some(Self::Codex),
            _ => None,
        }
    }
}

/// Build the binder tree for `project`. With a `filter`, only items whose
/// title (or an entity's alias) fuzzy-matches it are shown, with the groups
/// they're in, all expanded; a matching section or entity type shows all of
/// its items. `expanded`: which rows of Notes the writer expanded or
/// collapsed, by id. `empty_types`: list what a new novel's Codex leaves out
/// ([`listed_when_empty`]).
pub fn items(
    project: &Project,
    filter: &str,
    expanded: &HashMap<SharedString, bool>,
    empty_types: bool,
) -> Vec<TreeItem> {
    let filter = filter.trim();
    let filtering = !filter.is_empty();
    let hit = |text: &str| filtering && crate::fuzzy::matches(filter, text);
    let mut sections = Vec::new();
    if filtering {
        for view in ManuscriptView::ALL {
            if hit(view.label()) || (view == ManuscriptView::Corkboard && hit("cards")) {
                sections.push(TreeItem::new(BinderRef::Manuscript(view).id(), view.label()));
            }
        }
    }
    sections.extend(section_items(project, filtering, &hit));
    let mut roots = Vec::new();
    if !filtering || !sections.is_empty() {
        roots.push(TreeItem::new(MANUSCRIPT.id(), "Project").expanded(true).children(sections));
    }

    let unplaced: Vec<_> =
        project.unplaced_scenes().into_iter().filter(|id| !filtering || hit(&scene_title(project, id)))
        .map(|id| scene_item(project, id))
        .collect();
    if !unplaced.is_empty() {
        roots.push(TreeItem::new(UNPLACED.id(), "Unplaced scenes").expanded(true).children(unplaced));
    }

    roots.extend(codex_item(project, filtering, &hit, empty_types));
    roots.extend(story_item(project, filtering, &hit));
    let guides: Vec<_> = Editorial::ALL.into_iter()
        .filter(|view| !filtering || hit("Editorial") || hit(view.label()))
        .map(|view| TreeItem::new(BinderRef::Editorial(view).id(), view.label()))
        .collect();
    if !guides.is_empty() {
        roots.push(TreeItem::new(EDITORIAL.id(), "Editorial").expanded(filtering).children(guides));
    }
    let notes = notes_item(project, filtering, &hit, expanded);
    let research = research_item(project, filtering, &hit, expanded);
    if notes.is_some() || research.is_some() {
        if !roots.is_empty() {
            // Nothing to select, open or right-click.
            roots.push(TreeItem::new(NOTES_DIVIDER, "").disabled(true));
        }
        roots.extend(notes);
        roots.extend(research);
    }
    roots
}

fn scene_title(project: &Project, id: &Slug) -> String {
    project.scene(id).map(crate::scene_title::label).unwrap_or_else(|| format!("{id} (missing)"))
}

fn scene_item(project: &Project, id: &Slug) -> TreeItem {
    TreeItem::new(BinderRef::Scene(id.clone()).id(), scene_title(project, id))
}

/// The manuscript's sections, each with the scenes and the sections in it.
fn section_items(project: &Project, filtering: bool, hit: &dyn Fn(&str) -> bool) -> Vec<TreeItem> {
    let sections = &project.structure.sections;
    let parents = project.structure.parents();
    // From the last to the first, so what is in a section is made before it:
    // `None` holds those in no other.
    let mut made: HashMap<Option<usize>, Vec<TreeItem>> = HashMap::new();
    // A section that matches the filter shows everything in it.
    let mut shown = vec![false; sections.len()];
    for (ix, section) in sections.iter().enumerate() {
        let above = parents.get(ix).copied().flatten().and_then(|p| shown.get(p).copied()).unwrap_or(!filtering);
        if let Some(shown) = shown.get_mut(ix) {
            *shown = above || hit(&section.title);
        }
    }
    let levels = project.levels();
    for (ix, (section, (parent, all))) in sections.iter().zip(parents.into_iter().zip(shown)).enumerate().rev() {
        if levels.is_leaf(&section.level)
            && let [scene_id] = section.scenes.as_slice()
        {
            if all || hit(&scene_title(project, scene_id)) {
                made.entry(parent).or_default().push(scene_item(project, scene_id));
            }
            continue;
        }
        let scenes = section.scenes.iter().filter(|id| all || hit(&scene_title(project, id)));
        let mut children: Vec<TreeItem> = scenes.map(|id| scene_item(project, id)).collect();
        children.extend(made.remove(&Some(ix)).unwrap_or_default().into_iter().rev());
        if all || !children.is_empty() {
            let row = TreeItem::new(BinderRef::Section(section.id.clone()).id(), section.title.clone());
            made.entry(parent).or_default().push(row.expanded(true).children(children));
        }
    }
    made.remove(&None).unwrap_or_default().into_iter().rev().collect()
}

/// Whether a type is listed while it has no entries: Characters and
/// Locations, which a novel starts with, and the types its writer made. The
/// other types of a new novel wait for an entry
/// (`docs/design/sections/codex.md`, "In the binder").
fn listed_when_empty(kind: &Slug) -> bool {
    matches!(kind.as_str(), "character" | "location") || DEFAULT_TYPES.iter().all(|(id, _)| *id != kind.as_str())
}

/// "Characters (3)", or "Characters" when there are none.
fn counted(name: &str, n: usize) -> String {
    if n == 0 { name.to_owned() } else { format!("{name} ({n})") }
}

/// Build a binder tree row for a Codex type and recursively its subtypes and
/// direct entries. Subtypes are shown under their parent type (expanded by
/// default so entries in them are immediately visible, like the former groups).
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
    if !is_subtype && total_entries == 0 && !everything && !listed_when_empty(kind) {
        return None;
    }
    let display = if is_subtype { ty.name.clone() } else { capitalize(ty.plural.as_str()) };
    let label = counted(&display, total_entries);
    let all = !filtering || parent_matched || hit(&ty.name) || hit(ty.plural.as_str());
    let shown = |e: &EntityFile| hit(&e.meta().name) || e.meta().aliases.iter().any(|a| hit(a));
    let entity_item = |e: &EntityFile| TreeItem::new(BinderRef::Entity(e.meta().id.clone()).id(), e.meta().name.clone());

    let mut children = Vec::new();
    for (child_id, _) in project.entity_type_children(Some(kind)) {
        if let Some(item) = codex_type_item(project, child_id, true, all, filtering, hit, everything) {
            children.push(item);
        }
    }
    for entity in project.entities_of(kind) {
        if all || shown(entity) {
            children.push(entity_item(entity));
        }
    }
    let expanded = if is_subtype { true } else { filtering };
    (all || !children.is_empty())
        .then(|| TreeItem::new(BinderRef::EntityType(kind.clone()).id(), label).expanded(expanded).children(children))
}

/// The Codex: top-level entity types with their subtypes and entities, then
/// the calendars. `None` when the filter leaves nothing of it. A filter also
/// finds the types left out while they are empty.
fn codex_item(project: &Project, filtering: bool, hit: &dyn Fn(&str) -> bool, empty_types: bool) -> Option<TreeItem> {
    let everything = filtering || empty_types;
    let mut rows: Vec<TreeItem> = project
        .entity_type_children(None)
        .into_iter()
        .filter_map(|(kind, _)| codex_type_item(project, kind, false, false, filtering, hit, everything))
        .collect();

    // The project's calendars, and the built-in Gregorian when it's the
    // default (the default first). With none of its own, there is nothing
    // to see there.
    let own = project.calendars().iter().any(|(id, _)| project.calendar_text(id).is_some());
    let all = !filtering || hit("Calendars");
    let calendars: Vec<TreeItem> = project
        .calendars()
        .iter()
        .filter(|(id, _)| project.calendar_text(id).is_some() || *id == project.calendars().default_id())
        .filter(|(_, c)| all || hit(&c.name))
        .map(|(id, c)| TreeItem::new(BinderRef::Calendar(id.clone()).id(), c.name.clone()))
        .collect();
    if (own || everything) && (all || !calendars.is_empty()) {
        rows.push(TreeItem::new(CALENDARS.id(), "Calendars").expanded(filtering).children(calendars));
    }
    (!filtering || !rows.is_empty()).then(|| TreeItem::new(CODEX.id(), "Codex").expanded(true).children(rows))
}

/// The Story Tools row and the records under it, in groups: events in story
/// order, facts, threads and findings (open first). `None` when the filter
/// leaves nothing of it.
fn story_item(project: &Project, filtering: bool, hit: &dyn Fn(&str) -> bool) -> Option<TreeItem> {
    let whole = !filtering || hit(StoryView::DOCUMENT);
    // A group with the items the filter leaves: every item if it matches
    // the group's own name. Without a filter an empty group is a plain row,
    // whose menu makes the first record.
    let group = |row: BinderRef, label: &'static str, items: Vec<(BinderRef, String)>| {
        let all = whole || hit(label);
        let children: Vec<TreeItem> = (items.into_iter())
            .filter(|(_, title)| all || hit(title))
            .map(|(item, title)| TreeItem::new(item.id(), title))
            .collect();
        (!filtering || !children.is_empty()).then(|| TreeItem::new(row.id(), label).expanded(filtering).children(children))
    };

    // Dated events by time, then the undated.
    let events = (project.timeline().story.into_iter())
        .filter_map(|item| match item.item {
            TimeRef::Event(id) => project.record::<Event>(&id),
            TimeRef::Scene(_) => None,
        })
        .map(|e| (BinderRef::Event(e.id.clone()), e.title.clone()))
        .collect();
    let facts = project.records::<Fact>().values().map(|f| (BinderRef::Fact(f.id.clone()), f.statement.clone())).collect();
    let threads = project.records::<Thread>().values().map(|t| (BinderRef::Thread(t.id.clone()), t.title.clone())).collect();
    let findings = (project.findings().into_iter())
        .map(|f| (BinderRef::Finding(f.finding().id.clone()), f.finding().summary.clone()))
        .collect();
    let groups: Vec<TreeItem> = [
        group(EVENTS, "Events", events),
        group(FACTS, "Facts", facts),
        group(THREADS, "Threads", threads),
        group(FINDINGS, "Findings", findings),
    ]
    .into_iter()
    .flatten()
    .collect();
    let matched = whole || !groups.is_empty() || StoryView::ALL.iter().any(|view| hit(view.label()));
    matched.then(|| TreeItem::new(BinderRef::Story.id(), StoryView::DOCUMENT).expanded(filtering).children(groups))
}

/// Notes, with its folders and what is in them. `None` when the filter
/// leaves nothing of it; without one the row is there even when empty.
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
    /// What is in a folder: its folders, then its notes.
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
        let notes = notes.into_iter().filter(|note| whole || hit(note.name()));
        folders.chain(notes.map(|note| TreeItem::new(BinderRef::Note(note.clone()).id(), note.name().to_owned()))).collect()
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
    if !files.values().any(|e| matches!(e, Entry::File { .. })) {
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
        let row = if file { BinderRef::Research(path.clone()) } else { BinderRef::ResearchFolder(path.clone()) };
        let open = filtering || expanded.get(&row.id()).copied().unwrap_or(false);
        let item = TreeItem::new(row.id(), name.to_owned()).expanded(open).children(take(nested));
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
        for row in [CODEX, CALENDARS, BinderRef::EntityType(slug("character")), BinderRef::EntityType(slug("character-main"))] {
            assert_eq!(section(row.clone()), Some(Section::Codex), "{row:?}");
        }
        for row in [BinderRef::Story, EVENTS, NOTES, BinderRef::Note(NotePath::new("type:a.md").unwrap()), BinderRef::Scene(slug("one")), BinderRef::Entity(slug("mara"))] {
            assert_eq!(section(row.clone()), None, "{row:?}");
        }
    }
}
