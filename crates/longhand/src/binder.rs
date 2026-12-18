//! The binder: the project tree in the left panel.

use std::collections::HashMap;

use gpui_kit::SharedString;
use gpui_kit::component::tree::TreeItem;
use longhand_core::entity::{DEFAULT_TYPES, EntityFile};
use longhand_core::note::NotePath;
use longhand_core::story::time::TimeRef;
use longhand_core::story::{Event, Fact};
use longhand_core::{Project, Slug};

mod refs;

pub use refs::{BinderRef, Editorial, ManuscriptView, StoryView};

pub const MANUSCRIPT: BinderRef = BinderRef::Group("manuscript");
pub const UNPLACED: BinderRef = BinderRef::Group("unplaced");
pub const CODEX: BinderRef = BinderRef::Group("codex");
/// Built-in world records under the Codex, visually separated from user-defined entity types.
pub const EVENTS: BinderRef = BinderRef::Group("events");
pub const FACTS: BinderRef = BinderRef::Group("facts");
pub const CALENDARS: BinderRef = BinderRef::Group("calendars");
/// Loose notes: what fits nowhere else, as the writer likes it.
pub const RESEARCH: BinderRef = BinderRef::Group("research");
pub const NOTES: BinderRef = BinderRef::Group("notes");
pub const EDITORIAL: BinderRef = BinderRef::Group("editorial");

/// Visual divider inside the Codex separating user-defined entity types from
/// built-in world records (Events, Facts, Calendars).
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
    /// The section that the row with this id is part of the structure of,
    /// which colors its icon. Scenes and entries keep the ordinary color, so lists
    /// stay easy to read (`docs/design/sections/README.md`, "The binder").
    pub fn of_row(id: &SharedString) -> Option<Self> {
        if [MANUSCRIPT, UNPLACED].iter().any(|row| row.id() == *id) {
            return Some(Self::Manuscript);
        }
        if [CODEX, EVENTS, FACTS, CALENDARS].iter().any(|row| row.id() == *id) {
            return Some(Self::Codex);
        }
        match id.split_once(':')?.0 {
            "section" => Some(Self::Manuscript),
            "type" | "fact-group" => Some(Self::Codex),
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

    let unplaced: Vec<_> = project
        .unplaced_scenes()
        .into_iter()
        .filter(|id| !filtering || hit(&scene_title(project, id)))
        .map(|id| scene_item(project, id))
        .collect();
    if !unplaced.is_empty() {
        roots.push(TreeItem::new(UNPLACED.id(), "Unplaced scenes").expanded(true).children(unplaced));
    }

    roots.extend(codex_item(project, filtering, &hit, empty_types));
    roots.extend(editorial_item(project, filtering, &hit));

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

fn editorial_item(project: &Project, filtering: bool, hit: &dyn Fn(&str) -> bool) -> Option<TreeItem> {
    let whole = !filtering || hit("Editorial");
    let mut children: Vec<TreeItem> = Editorial::ALL
        .into_iter()
        .filter(|view| whole || hit(view.label()))
        .map(|view| TreeItem::new(BinderRef::Editorial(view).id(), view.label()))
        .collect();
    let findings_hit = whole
        || hit("Findings")
        || project.findings().iter().any(|f| hit(&f.finding().summary));
    if findings_hit {
        children.push(TreeItem::new(BinderRef::View(StoryView::Findings).id(), "Findings"));
    }
    (!children.is_empty()).then(|| TreeItem::new(EDITORIAL.id(), "Editorial").expanded(filtering).children(children))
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
/// Locations, which a novel starts with, and the types its writer made.
fn listed_when_empty(kind: &Slug) -> bool {
    matches!(kind.as_str(), "character" | "location") || DEFAULT_TYPES.iter().all(|(id, _)| *id != kind.as_str())
}

/// "Characters (3)", or "Characters" when there are none.
fn counted(name: &str, n: usize) -> String {
    if n == 0 { name.to_owned() } else { format!("{name} ({n})") }
}

/// Build a binder tree row for a Codex type and recursively its subtypes and
/// direct entries.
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
    let entity_item =
        |e: &EntityFile| TreeItem::new(BinderRef::Entity(e.meta().id.clone()).id(), e.meta().name.clone());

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

/// The Codex: user-defined entity types first, then a visual divider, then
/// built-in world records (Events, Facts with Fact Groups, and Calendars).
fn codex_item(project: &Project, filtering: bool, hit: &dyn Fn(&str) -> bool, empty_types: bool) -> Option<TreeItem> {
    let everything = filtering || empty_types;
    let codex_hit = !filtering || hit("Codex");
    let mut rows: Vec<TreeItem> = project
        .entity_type_children(None)
        .into_iter()
        .filter_map(|(kind, _)| codex_type_item(project, kind, false, codex_hit, filtering, hit, everything))
        .collect();

    let mut world_rows = Vec::new();

    // Events (always visible even when empty; dated by time, then undated).
    let events_all = codex_hit || hit("Events") || hit("Timeline");
    let all_events: Vec<&Event> = project
        .timeline()
        .story
        .into_iter()
        .filter_map(|item| match item.item {
            TimeRef::Event(id) => project.record::<Event>(&id),
            TimeRef::Scene(_) => None,
        })
        .collect();
    let event_children: Vec<TreeItem> = all_events
        .iter()
        .filter(|e| events_all || hit(&e.title))
        .map(|e| TreeItem::new(BinderRef::Event(e.id.clone()).id(), e.title.clone()))
        .collect();
    if !filtering || events_all || !event_children.is_empty() {
        let label = counted("Events", all_events.len());
        world_rows.push(TreeItem::new(EVENTS.id(), label).expanded(filtering).children(event_children));
    }

    // Facts (always visible even when empty; Fact Groups nested first, then ungrouped facts).
    let facts_all = codex_hit || hit("Facts") || hit("Knowledge");
    let total_facts = project.records::<Fact>().len();
    let mut fact_children = Vec::new();
    for group in project.fact_groups().values() {
        let members = project.facts_in_group(Some(&group.id));
        let group_all = facts_all || hit(&group.name);
        let items: Vec<TreeItem> = members
            .iter()
            .filter(|f| group_all || hit(&f.statement))
            .map(|f| TreeItem::new(BinderRef::Fact(f.id.clone()).id(), f.statement.clone()))
            .collect();
        if !filtering || group_all || !items.is_empty() {
            let label = counted(&group.name, members.len());
            fact_children.push(
                TreeItem::new(BinderRef::FactGroup(group.id.clone()).id(), label).expanded(filtering).children(items),
            );
        }
    }
    for fact in project.facts_in_group(None) {
        if facts_all || hit(&fact.statement) {
            fact_children.push(TreeItem::new(BinderRef::Fact(fact.id.clone()).id(), fact.statement.clone()));
        }
    }
    if !filtering || facts_all || !fact_children.is_empty() {
        let label = counted("Facts", total_facts);
        world_rows.push(TreeItem::new(FACTS.id(), label).expanded(filtering).children(fact_children));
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
        let notes = notes.into_iter().filter(|note| whole || hit(note.name()));
        folders
            .chain(notes.map(|note| TreeItem::new(BinderRef::Note(note.clone()).id(), note.name().to_owned())))
            .collect()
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
        for row in [
            CODEX,
            EVENTS,
            FACTS,
            CALENDARS,
            BinderRef::EntityType(slug("character")),
            BinderRef::EntityType(slug("character-main")),
            BinderRef::FactGroup(slug("villain")),
        ] {
            assert_eq!(section(row.clone()), Some(Section::Codex), "{row:?}");
        }
        for row in [
            NOTES,
            EDITORIAL,
            BinderRef::Note(NotePath::new("type:a.md").unwrap()),
            BinderRef::Scene(slug("one")),
            BinderRef::Entity(slug("mara")),
        ] {
            assert_eq!(section(row.clone()), None, "{row:?}");
        }
    }
}
