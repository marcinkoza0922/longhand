//! The `.scrivx`: the binder (Scrivener's tree of documents and folders),
//! labels and statuses.
//!
//! ```xml
//! <ScrivenerProject Version="2.0" Creator="SCRMAC-3.2.3-…">
//!   <Binder>
//!     <BinderItem UUID="…" Type="DraftFolder">     <!-- Scrivener 3: UUID -->
//!       <Title>Draft</Title>
//!       <Children>
//!         <BinderItem ID="12" Type="Text">           <!-- Scrivener 2: ID -->
//!           <Title>Dockside</Title>
//!           <MetaData>
//!             <LabelID>1</LabelID> <StatusID>2</StatusID>
//!             <IncludeInCompile>Yes</IncludeInCompile>
//!             <FileExtension>jpg</FileExtension>     <!-- media only -->
//!           </MetaData>
//!         </BinderItem>
//!       </Children>
//!     </BinderItem>
//!   </Binder>
//!   <LabelSettings><Labels><Label ID="1">Concept</Label></Labels></LabelSettings>
//!   <StatusSettings><StatusItems><Status ID="2">First Draft</Status></StatusItems></StatusSettings>
//! </ScrivenerProject>
//! ```
//!
//! Scrivener 2.x (format 1.5) and later Windows 1.x projects have both
//! `ID` and `UUID`; which one names the files is decided by what exists
//! on disk (see `Files`).

use std::collections::HashMap;

use roxmltree::Node;

/// The binder deeper than this is cut (Scrivener's are a few levels deep).
pub(super) const MAX_DEPTH: usize = 100;

#[derive(Debug, Default)]
pub(super) struct Binder {
    /// The top-level items, in the binder's order.
    pub items: Vec<Item>,
    pub labels: HashMap<i64, String>,
    pub statuses: HashMap<i64, String>,
    /// Items were nested deeper than [`MAX_DEPTH`] and were cut.
    pub too_deep: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Draft,
    Research,
    Trash,
    Folder,
    Text,
    /// Images, PDFs, web archives, media: copied as files.
    Other,
}

#[derive(Debug, Clone)]
pub(super) struct Item {
    /// Scrivener 3 (and 2.x): `Files/Data/<UUID>/`.
    pub uuid: Option<String>,
    /// Scrivener 2 and earlier: `Files/Docs/<ID>.rtf`.
    pub id: Option<String>,
    pub kind: Kind,
    /// As written, trimmed; may be empty.
    pub title: String,
    pub label: Option<i64>,
    pub status: Option<i64>,
    pub include_in_compile: bool,
    /// A media file's extension, as the binder records it.
    pub file_extension: Option<String>,
    pub children: Vec<Item>,
}

impl Item {
    /// A folder, or a document with children: something scenes are
    /// gathered from rather than a scene itself.
    pub fn is_container(&self) -> bool {
        matches!(self.kind, Kind::Folder | Kind::Draft | Kind::Research | Kind::Trash) || !self.children.is_empty()
    }

    /// This item and everything under it.
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(Item::count).sum::<usize>()
    }
}

impl Binder {
    /// Parse a `.scrivx`'s text. The error is a message for the file's path.
    pub fn parse(text: &str) -> Result<Binder, String> {
        let doc = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
        let root = doc.root_element();
        if root.tag_name().name() != "ScrivenerProject" {
            return Err(format!("not a Scrivener project (its root is <{}>)", root.tag_name().name()));
        }
        let mut binder = Binder::default();
        if let Some(items) = child(root, "Binder") {
            binder.items = read_items(items, 0, &mut binder.too_deep);
        }
        binder.labels = read_names(root, &["LabelSettings", "Labels"], "Label");
        binder.statuses = read_names(root, &["StatusSettings", "StatusItems"], "Status");
        Ok(binder)
    }

    /// The label's name, if the item has one.
    pub fn label(&self, item: &Item) -> Option<&str> {
        item.label.and_then(|id| self.labels.get(&id)).map(String::as_str).filter(|s| !s.is_empty())
    }

    /// The status's name, if the item has one.
    pub fn status(&self, item: &Item) -> Option<&str> {
        item.status.and_then(|id| self.statuses.get(&id)).map(String::as_str).filter(|s| !s.is_empty())
    }
}

fn read_items(parent: Node, depth: usize, too_deep: &mut bool) -> Vec<Item> {
    let mut items = Vec::new();
    for node in parent.children().filter(|n| n.has_tag_name("BinderItem")) {
        if depth >= MAX_DEPTH {
            *too_deep = true;
            break;
        }
        let meta = child(node, "MetaData");
        let meta_text = |name: &str| meta.and_then(|m| child_text(m, name));
        // -1 is Scrivener's "none".
        let id_of = |name: &str| meta_text(name).and_then(|s| s.parse::<i64>().ok()).filter(|&id| id >= 0);
        let children = match child(node, "Children") {
            Some(children) => read_items(children, depth + 1, too_deep),
            None => Vec::new(),
        };
        items.push(Item {
            uuid: node.attribute("UUID").map(str::to_owned),
            id: node.attribute("ID").map(str::to_owned),
            kind: match node.attribute("Type").unwrap_or("") {
                "DraftFolder" => Kind::Draft,
                "ResearchFolder" => Kind::Research,
                "TrashFolder" => Kind::Trash,
                "Folder" => Kind::Folder,
                "Text" => Kind::Text,
                _ => Kind::Other,
            },
            title: child_text(node, "Title").unwrap_or("").trim().to_owned(),
            label: id_of("LabelID"),
            status: id_of("StatusID"),
            // Scrivener writes it only when the box is checked.
            include_in_compile: meta_text("IncludeInCompile").is_some_and(|v| v.trim().eq_ignore_ascii_case("yes")),
            file_extension: meta_text("FileExtension").map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()),
            children,
        });
    }
    items
}

/// `id → name` from `<path…><element ID="id">name</element></path>`.
fn read_names(root: Node, path: &[&str], element: &str) -> HashMap<i64, String> {
    let mut node = Some(root);
    for name in path {
        node = node.and_then(|n| child(n, name));
    }
    let Some(node) = node else { return HashMap::new() };
    node.children()
        .filter(|n| n.has_tag_name(element))
        .filter_map(|n| {
            let id = n.attribute("ID")?.trim().parse::<i64>().ok()?;
            Some((id, n.text().unwrap_or("").trim().to_owned()))
        })
        .collect()
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|n| n.has_tag_name(name))
}

fn child_text<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    child(node, name).map(|n| n.text().unwrap_or(""))
}
