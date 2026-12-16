//! Office conversion warnings, once per kind across the manuscript and notes.

use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Warnings(BTreeSet<&'static str>);

impl Warnings {
    pub fn comments(&mut self) {
        self.0.insert("Comments and replies stay in the original file.");
    }

    pub fn changes(&mut self) {
        self.0.insert("Tracked changes become ordinary text. Insertions are kept, deletions and change history are left out.");
    }

    pub fn objects(&mut self) {
        self.0.insert("Pictures, text boxes and embedded objects are left out, including any text inside them.");
    }

    pub fn hidden(&mut self) {
        self.0.insert("Hidden text is left out.");
    }

    pub fn formatting(&mut self) {
        self.0
            .insert("Unsupported formatting such as text effects, borders and raised text stays in the original file.");
    }

    pub fn table(&mut self) {
        self.0.insert("Table cells become ordinary paragraphs. The table layout is lost.");
    }

    pub fn messages(self) -> Vec<String> {
        self.0.into_iter().map(str::to_owned).collect()
    }
}
