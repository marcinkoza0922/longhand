//! Making something a picker lists from what the writer typed there
//! (`docs/design/ui/keymaps.md`, "Pickers"): a form or the editor asks the
//! workspace for it with a [`Create`], and gets the new id back, so the
//! writer stays where they are.

use std::fmt;
use std::rc::Rc;

use gpui_kit::{App, Window};
use longhand_core::{Project, Slug};

/// What to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    /// An entry of a type; `None` asks the writer which.
    Entry(Option<Slug>),
    Thread,
    Event,
}

/// Runs with the new item's id once it is in the project.
type Then = Rc<dyn Fn(Slug, &mut Window, &mut App)>;

/// A request to make something and give its id to whoever asked.
#[derive(Clone)]
pub struct Create {
    pub what: What,
    pub name: String,
    pub then: Then,
}

impl Create {
    pub fn new(what: What, name: String, then: impl Fn(Slug, &mut Window, &mut App) + 'static) -> Self {
        Self { what, name, then: Rc::new(then) }
    }
}

impl fmt::Debug for Create {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Create").field("what", &self.what).field("name", &self.name).finish_non_exhaustive()
    }
}

/// What is asked for; not who asked.
impl PartialEq for Create {
    fn eq(&self, other: &Self) -> bool {
        self.what == other.what && self.name == other.name
    }
}

/// The novel's entry types, by id and name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Types(Rc<[(Slug, String)]>);

impl Types {
    pub fn of(project: &Project) -> Self {
        project.entity_types().map(|(id, ty)| (id.clone(), ty.name.clone())).collect()
    }

    /// A new entry of the type `kind`, and what a picker calls it ("New
    /// character"). Where the novel has no such type, or any will do, the
    /// writer is asked for one after the name.
    pub fn new_entry(&self, kind: Option<&str>) -> (What, String) {
        match self.0.iter().find(|(id, _)| Some(id.as_str()) == kind) {
            Some((id, name)) => (What::Entry(Some(id.clone())), format!("New {}", name.to_lowercase())),
            None => (What::Entry(None), "New entry".into()),
        }
    }
}

impl FromIterator<(Slug, String)> for Types {
    fn from_iter<I: IntoIterator<Item = (Slug, String)>>(types: I) -> Self {
        Self(types.into_iter().collect())
    }
}
