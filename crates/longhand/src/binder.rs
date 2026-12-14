//! The binder: the project tree in the left panel.

use gpui_kit::SharedString;
use gpui_kit::component::tree::TreeItem;
use longhand_core::{Project, Slug};

/// What a binder row refers to. Encoded in the tree item id as `kind:slug`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinderRef {
    Group(&'static str),
    Chapter(Slug),
    Scene(Slug),
    EntityType(Slug),
    Entity(Slug),
}

impl BinderRef {
    pub fn id(&self) -> SharedString {
        match self {
            Self::Group(name) => format!("group:{name}").into(),
            Self::Chapter(id) => format!("chapter:{id}").into(),
            Self::Scene(id) => format!("scene:{id}").into(),
            Self::EntityType(id) => format!("type:{id}").into(),
            Self::Entity(id) => format!("entity:{id}").into(),
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        let (kind, rest) = id.split_once(':')?;
        let slug = || Slug::new(rest).ok();
        Some(match kind {
            "chapter" => Self::Chapter(slug()?),
            "scene" => Self::Scene(slug()?),
            "type" => Self::EntityType(slug()?),
            "entity" => Self::Entity(slug()?),
            _ => return None,
        })
    }
}

pub const MANUSCRIPT: BinderRef = BinderRef::Group("manuscript");
pub const UNPLACED: BinderRef = BinderRef::Group("unplaced");
pub const BIBLE: BinderRef = BinderRef::Group("bible");

/// Build the binder tree for `project`. With a `filter`, only items whose
/// title (or an entity's alias) fuzzy-matches it are shown, with the groups
/// they're in, all expanded; a matching chapter or entity type shows all of
/// its items.
pub fn items(project: &Project, filter: &str) -> Vec<TreeItem> {
    let filter = filter.trim();
    let filtering = !filter.is_empty();
    let hit = |text: &str| filtering && crate::fuzzy::matches(filter, text);
    let scene_title = |id: &Slug| -> String {
        project.scene(id).map(|s| s.meta().title.clone()).unwrap_or_else(|| format!("{id} (missing)"))
    };
    let scene_item = |id: &Slug| TreeItem::new(BinderRef::Scene(id.clone()).id(), scene_title(id));

    let chapters: Vec<TreeItem> = project
        .structure
        .chapters
        .iter()
        .filter_map(|chapter| {
            let all = !filtering || hit(&chapter.title);
            let scenes: Vec<_> = chapter.scenes.iter().filter(|id| all || hit(&scene_title(id))).map(scene_item).collect();
            if filtering && !all && scenes.is_empty() {
                return None;
            }
            Some(TreeItem::new(BinderRef::Chapter(chapter.id.clone()).id(), chapter.title.clone()).expanded(true).children(scenes))
        })
        .collect();
    let mut roots = Vec::new();
    if !filtering || !chapters.is_empty() {
        roots.push(TreeItem::new(MANUSCRIPT.id(), "Manuscript").expanded(true).children(chapters));
    }

    let unplaced: Vec<_> =
        project.unplaced_scenes().into_iter().filter(|id| !filtering || hit(&scene_title(id))).map(scene_item).collect();
    if !unplaced.is_empty() {
        roots.push(TreeItem::new(UNPLACED.id(), "Unplaced scenes").expanded(true).children(unplaced));
    }

    let types: Vec<TreeItem> = project
        .entity_types()
        .filter_map(|(type_id, ty)| {
            let all_entities = project.entities_of(type_id);
            let label = format!("{} ({})", capitalize(ty.plural.as_str()), all_entities.len());
            let all = !filtering || hit(&ty.name) || hit(ty.plural.as_str());
            let entities: Vec<_> = all_entities
                .into_iter()
                .filter(|e| all || hit(&e.meta().name) || e.meta().aliases.iter().any(|a| hit(a)))
                .map(|e| TreeItem::new(BinderRef::Entity(e.meta().id.clone()).id(), e.meta().name.clone()))
                .collect();
            if filtering && !all && entities.is_empty() {
                return None;
            }
            Some(TreeItem::new(BinderRef::EntityType(type_id.clone()).id(), label).expanded(filtering).children(entities))
        })
        .collect();
    if !filtering || !types.is_empty() {
        roots.push(TreeItem::new(BIBLE.id(), "Story bible").expanded(true).children(types));
    }
    roots
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
