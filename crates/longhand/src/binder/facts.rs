//! The **Facts** subtree in the binder: live-mirrored Codex type/subtype/entry
//! folders holding each entry's facts and fact groups, followed by general
//! world-level fact groups and facts.

use std::collections::{BTreeMap, HashMap, HashSet};

use gpui_kit::SharedString;
use gpui_kit::component::tree::TreeItem;
use longhand_core::story::{Fact, FactGroup};
use longhand_core::{Project, Slug};

use super::{BinderRef, FACTS, capitalize, counted};

struct FactsIndex<'a> {
    groups: BTreeMap<Option<Slug>, Vec<&'a FactGroup>>,
    facts: BTreeMap<Option<Slug>, Vec<&'a Fact>>,
}

impl<'a> FactsIndex<'a> {
    fn build(project: &'a Project) -> Self {
        let mut groups: BTreeMap<Option<Slug>, Vec<&'a FactGroup>> = BTreeMap::new();
        for group in project.fact_groups().values() {
            let owner = project.fact_group_primary_entity(&group.id);
            groups.entry(owner).or_default().push(group);
        }
        let mut facts: BTreeMap<Option<Slug>, Vec<&'a Fact>> = BTreeMap::new();
        for fact in project.facts_in_group(None) {
            let owner = project.fact_primary_entity(fact).cloned();
            facts.entry(owner).or_default().push(fact);
        }
        Self { groups, facts }
    }
}

/// Build the **Facts** row for the binder, mirroring the Codex hierarchy
/// (`Type › Subtype › Entry`) for facts and fact groups tied to a Codex entry,
/// and placing general world facts and cross-entity fact groups directly under
/// **Facts**.
pub(super) fn facts_item(
    project: &Project,
    codex_hit: bool,
    filtering: bool,
    hit: &dyn Fn(&str) -> bool,
    expanded: &HashMap<SharedString, bool>,
) -> Option<TreeItem> {
    let facts_all = codex_hit || hit("Facts") || hit("Knowledge");
    let total_facts = project.records::<Fact>().len();
    let index = FactsIndex::build(project);
    let mut placed_entities = HashSet::new();
    let mut fact_children = Vec::new();

    for (kind, _) in project.entity_type_children(None) {
        if let (Some(item), _) = fact_type_item(
            project,
            kind,
            false,
            facts_all,
            filtering,
            hit,
            expanded,
            &index,
            &mut placed_entities,
        ) {
            fact_children.push(item);
        }
    }

    // World-level (no primary Codex entry) groups and facts, plus any orphaned
    // entity whose Codex type is missing so no fact can ever disappear.
    let mut loose_groups: Vec<&FactGroup> = index.groups.get(&None).cloned().unwrap_or_default();
    let mut loose_facts: Vec<&Fact> = index.facts.get(&None).cloned().unwrap_or_default();
    for (owner, groups) in &index.groups {
        if let Some(eid) = owner
            && !placed_entities.contains(eid)
        {
            loose_groups.extend(groups.iter().copied());
        }
    }
    for (owner, facts) in &index.facts {
        if let Some(eid) = owner
            && !placed_entities.contains(eid)
        {
            loose_facts.extend(facts.iter().copied());
        }
    }
    loose_groups.sort_by(|a, b| a.id.cmp(&b.id));
    loose_facts.sort_by(|a, b| a.id.cmp(&b.id));

    for group in loose_groups {
        if let Some(item) = fact_group_item(project, group, facts_all, filtering, hit, expanded) {
            fact_children.push(item);
        }
    }
    for fact in loose_facts {
        if !filtering || facts_all || hit(&fact.statement) {
            fact_children.push(TreeItem::new(BinderRef::Fact(fact.id.clone()).id(), fact.statement.clone()));
        }
    }

    (!filtering || facts_all || !fact_children.is_empty()).then(|| {
        let id = FACTS.id();
        let open = filtering || expanded.get(&id).copied().unwrap_or(false);
        let label = counted("Facts", total_facts);
        TreeItem::new(id, label).expanded(open).children(fact_children)
    })
}

/// Returns `(optional visible TreeItem, unfiltered fact count in this subtree)`.
#[expect(clippy::too_many_arguments, reason = "tree recursion threads project, filter, expansion and index")]
fn fact_type_item(
    project: &Project,
    kind: &Slug,
    is_subtype: bool,
    parent_matched: bool,
    filtering: bool,
    hit: &dyn Fn(&str) -> bool,
    expanded: &HashMap<SharedString, bool>,
    index: &FactsIndex<'_>,
    placed_entities: &mut HashSet<Slug>,
) -> (Option<TreeItem>, usize) {
    let Some(ty) = project.entity_type(kind) else { return (None, 0) };
    let all = parent_matched || hit(&ty.name) || hit(ty.plural.as_str());
    let mut children = Vec::new();
    let mut total = 0usize;
    let mut has_any = false;

    for (child_id, _) in project.entity_type_children(Some(kind)) {
        let (child_item, child_total) =
            fact_type_item(project, child_id, true, all, filtering, hit, expanded, index, placed_entities);
        total += child_total;
        if let Some(item) = child_item {
            has_any = true;
            children.push(item);
        }
    }

    for entity in project.entities_of(kind) {
        let eid = &entity.meta().id;
        placed_entities.insert(eid.clone());
        let (entity_item, entity_total, entity_has_any) =
            fact_entity_item(project, eid, all, filtering, hit, expanded, index);
        total += entity_total;
        has_any |= entity_has_any;
        if let Some(item) = entity_item {
            children.push(item);
        }
    }

    if !has_any || children.is_empty() {
        return (None, total);
    }

    let id = BinderRef::FactType(kind.clone()).id();
    let open = filtering || expanded.get(&id).copied().unwrap_or(true);
    let display = if is_subtype { ty.name.clone() } else { capitalize(ty.plural.as_str()) };
    let label = counted(&display, total);
    (Some(TreeItem::new(id, label).expanded(open).children(children)), total)
}

/// Returns `(optional visible TreeItem, unfiltered fact count, whether this entity owns any fact or group)`.
fn fact_entity_item(
    project: &Project,
    entity_id: &Slug,
    parent_matched: bool,
    filtering: bool,
    hit: &dyn Fn(&str) -> bool,
    expanded: &HashMap<SharedString, bool>,
    index: &FactsIndex<'_>,
) -> (Option<TreeItem>, usize, bool) {
    let Some(entity) = project.entity(entity_id) else { return (None, 0, false) };
    let key = Some(entity_id.clone());
    let groups = index.groups.get(&key).map(Vec::as_slice).unwrap_or(&[]);
    let facts = index.facts.get(&key).map(Vec::as_slice).unwrap_or(&[]);
    if groups.is_empty() && facts.is_empty() {
        return (None, 0, false);
    }

    let total = facts.len()
        + groups.iter().map(|g| project.facts_in_group(Some(&g.id)).len()).sum::<usize>();
    let meta = entity.meta();
    let entity_all = parent_matched || hit(&meta.name) || meta.aliases.iter().any(|a| hit(a));

    let mut children = Vec::new();
    for group in groups {
        if let Some(item) = fact_group_item(project, group, entity_all, filtering, hit, expanded) {
            children.push(item);
        }
    }
    for fact in facts {
        if !filtering || entity_all || hit(&fact.statement) {
            children.push(TreeItem::new(BinderRef::Fact(fact.id.clone()).id(), fact.statement.clone()));
        }
    }

    if filtering && !entity_all && children.is_empty() {
        return (None, total, true);
    }

    let id = BinderRef::FactEntity(entity_id.clone()).id();
    let open = filtering || expanded.get(&id).copied().unwrap_or(false);
    let label = counted(&meta.name, total);
    (Some(TreeItem::new(id, label).expanded(open).children(children)), total, true)
}

fn fact_group_item(
    project: &Project,
    group: &FactGroup,
    parent_matched: bool,
    filtering: bool,
    hit: &dyn Fn(&str) -> bool,
    expanded: &HashMap<SharedString, bool>,
) -> Option<TreeItem> {
    let members = project.facts_in_group(Some(&group.id));
    let group_all = parent_matched || hit(&group.name);
    let items: Vec<TreeItem> = members
        .iter()
        .filter(|f| !filtering || group_all || hit(&f.statement))
        .map(|f| TreeItem::new(BinderRef::Fact(f.id.clone()).id(), f.statement.clone()))
        .collect();
    (!filtering || group_all || !items.is_empty()).then(|| {
        let id = BinderRef::FactGroup(group.id.clone()).id();
        let open = filtering || expanded.get(&id).copied().unwrap_or(false);
        let label = counted(&group.name, members.len());
        TreeItem::new(id, label).expanded(open).children(items)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use gpui_kit::SharedString;
    use gpui_kit::component::tree::TreeItem;
    use longhand_core::story::{Fact, FactObject, FactStructure};
    use longhand_core::{Project, Slug};

    use crate::binder::{self, BinderRef};

    fn slug(s: &str) -> Slug {
        Slug::new(s).unwrap()
    }

    fn find_item<'a>(items: &'a [TreeItem], id: &SharedString) -> Option<&'a TreeItem> {
        for item in items {
            if &item.id == id {
                return Some(item);
            }
            if let Some(found) = find_item(&item.children, id) {
                return Some(found);
            }
        }
        None
    }

    fn facts_tree(project: &Project, filter: &str) -> TreeItem {
        let roots = binder::items(project, filter, &HashMap::new(), false);
        find_item(&roots, &binder::FACTS.id()).expect("Facts row exists").clone()
    }

    #[test]
    fn mirrors_codex_hierarchy_down_to_entry_and_hides_empty_folders() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let mike = project.create_entity(&slug("character-main"), "Mike").unwrap();
        let mary = project.create_entity(&slug("character-main"), "Mary").unwrap();
        let _tobin = project.create_entity(&slug("character-supporting"), "Tobin").unwrap();
        let _harbour = project.create_entity(&slug("location"), "Harbour").unwrap();

        // Both Mike and Mary get an identical freeform "Likes Burgers" fact.
        let mike_burgers = project.create_record::<Fact>("Likes Burgers").unwrap();
        let mut f = project.record::<Fact>(&mike_burgers).unwrap().clone();
        f.subjects.push(mike.clone());
        project.save_record(f).unwrap();

        let mary_burgers = project.create_record::<Fact>("Likes Burgers").unwrap();
        let mut f = project.record::<Fact>(&mary_burgers).unwrap().clone();
        f.subjects.push(mary.clone());
        project.save_record(f).unwrap();

        // Structured fact linking Mike and Mary lives once, under primary subject Mike.
        let friends = project
            .create_structured_fact(
                FactStructure::new(slug("friends-with"), mike.clone(), FactObject::Entity(mary.clone())),
                None,
                None,
                true,
                None,
                &[],
            )
            .unwrap();

        // Fact group created for Mike (even with a member) nests under Mike.
        let mikes_group = project.create_fact_group_for("Mike's secrets", "", Some(mike.clone())).unwrap();
        let secret = project.create_record::<Fact>("Hates the ocean").unwrap();
        let mut f = project.record::<Fact>(&secret).unwrap().clone();
        f.group = Some(mikes_group.clone());
        f.subjects.push(mike.clone());
        project.save_record(f).unwrap();

        // World-level fact and world-level group stay directly under Facts.
        let world_group = project.create_fact_group("The Conspiracy", "").unwrap();
        let world_fact = project.create_record::<Fact>("The lamp was smashed.").unwrap();

        let facts = facts_tree(&project, "");
        assert_eq!(facts.label.as_ref(), "Facts (5)");

        // Top-level children of Facts: mirrored Characters folder, then world group, then world fact.
        let top_ids: Vec<&str> = facts.children.iter().map(|c| c.id.as_ref()).collect();
        assert_eq!(
            top_ids,
            vec![
                BinderRef::FactType(slug("character")).id().as_ref(),
                BinderRef::FactGroup(world_group).id().as_ref(),
                BinderRef::Fact(world_fact).id().as_ref(),
            ]
        );
        // Empty Locations and Supporting folders are omitted.
        assert!(find_item(&facts.children, &BinderRef::FactType(slug("location")).id()).is_none());
        assert!(find_item(&facts.children, &BinderRef::FactType(slug("character-supporting")).id()).is_none());

        let characters = &facts.children[0];
        assert_eq!(characters.label.as_ref(), "Characters (4)");
        assert_eq!(characters.children.len(), 1);
        let main = &characters.children[0];
        assert_eq!(main.id, BinderRef::FactType(slug("character-main")).id());
        assert_eq!(main.label.as_ref(), "Main (4)");

        // Entities under Main are sorted by name: Mary (1), Mike (3).
        assert_eq!(main.children.len(), 2);
        let mary_row = &main.children[0];
        assert_eq!(mary_row.id, BinderRef::FactEntity(mary.clone()).id());
        assert_eq!(mary_row.label.as_ref(), "Mary (1)");
        assert_eq!(mary_row.children.len(), 1);
        assert_eq!(mary_row.children[0].id, BinderRef::Fact(mary_burgers.clone()).id());

        let mike_row = &main.children[1];
        assert_eq!(mike_row.id, BinderRef::FactEntity(mike.clone()).id());
        assert_eq!(mike_row.label.as_ref(), "Mike (3)");
        let mike_child_ids: Vec<&str> = mike_row.children.iter().map(|c| c.id.as_ref()).collect();
        assert!(mike_child_ids.contains(&BinderRef::FactGroup(mikes_group).id().as_ref()));
        assert!(mike_child_ids.contains(&BinderRef::Fact(mike_burgers.clone()).id().as_ref()));
        assert!(mike_child_ids.contains(&BinderRef::Fact(friends).id().as_ref()));

        // Moving Mike from Main to Supporting live-updates the Facts tree.
        project.change_entity_type(&mike, &slug("character-supporting")).unwrap();
        let moved = facts_tree(&project, "");
        let chars_after = find_item(&moved.children, &BinderRef::FactType(slug("character")).id()).unwrap();
        let sub_ids: Vec<&str> = chars_after.children.iter().map(|c| c.id.as_ref()).collect();
        assert_eq!(
            sub_ids,
            vec![
                BinderRef::FactType(slug("character-main")).id().as_ref(),
                BinderRef::FactType(slug("character-supporting")).id().as_ref(),
            ]
        );
        let supporting = &chars_after.children[1];
        assert_eq!(supporting.label.as_ref(), "Supporting (3)");
        assert_eq!(supporting.children[0].id, BinderRef::FactEntity(mike).id());

        // Filtering by "Burgers" reveals both Mike's and Mary's branches cleanly.
        let filtered = facts_tree(&project, "Burgers");
        assert!(find_item(&filtered.children, &BinderRef::Fact(mike_burgers).id()).is_some());
        assert!(find_item(&filtered.children, &BinderRef::Fact(mary_burgers).id()).is_some());
        assert!(find_item(&filtered.children, &BinderRef::Fact(secret).id()).is_none());
    }
}
