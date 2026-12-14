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

/// Build the binder tree for `project`.
pub fn items(project: &Project) -> Vec<TreeItem> {
    let scene_title = |id: &Slug| -> String {
        project.scene(id).map(|s| s.meta().title.clone()).unwrap_or_else(|| format!("{id} (missing)"))
    };

    let chapters = project.structure.chapters.iter().map(|chapter| {
        TreeItem::new(BinderRef::Chapter(chapter.id.clone()).id(), chapter.title.clone())
            .expanded(true)
            .children(
                chapter
                    .scenes
                    .iter()
                    .map(|id| TreeItem::new(BinderRef::Scene(id.clone()).id(), scene_title(id))),
            )
    });
    let mut roots =
        vec![TreeItem::new(MANUSCRIPT.id(), "Manuscript").expanded(true).children(chapters)];

    let unplaced = project.unplaced_scenes();
    if !unplaced.is_empty() {
        roots.push(
            TreeItem::new(UNPLACED.id(), "Unplaced scenes")
                .expanded(true)
                .children(unplaced.into_iter().map(|id| TreeItem::new(BinderRef::Scene(id.clone()).id(), scene_title(id)))),
        );
    }

    let types = project.entity_types().map(|(type_id, ty)| {
        let entities = project.entities_of(type_id);
        let label = format!("{} ({})", capitalize(ty.plural.as_str()), entities.len());
        TreeItem::new(BinderRef::EntityType(type_id.clone()).id(), label).children(
            entities
                .into_iter()
                .map(|e| TreeItem::new(BinderRef::Entity(e.meta().id.clone()).id(), e.meta().name.clone())),
        )
    });
    roots.push(TreeItem::new(BIBLE.id(), "Story bible").expanded(true).children(types));
    roots
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
