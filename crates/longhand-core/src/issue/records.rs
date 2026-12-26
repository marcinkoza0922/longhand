//! References to other records in a finding.

use crate::Slug;
use crate::story::RecordRef;

impl RecordRef {
    /// Its binder id: `event:mara-arrives`, as a finding names it.
    pub fn key(&self) -> String {
        let kind = match self {
            Self::Entity(_) => "entity",
            Self::Event(_) => "event",
            Self::Fact(_) => "fact",
            Self::Thread(_) => "thread",
        };
        format!("{kind}:{}", self.id())
    }

    pub fn parse_key(key: &str) -> Option<Self> {
        let (kind, id) = key.split_once(':')?;
        let id = Slug::new(id.trim()).ok()?;
        match kind.trim() {
            "entity" => Some(Self::Entity(id)),
            "event" => Some(Self::Event(id)),
            "fact" => Some(Self::Fact(id)),
            "thread" => Some(Self::Thread(id)),
            _ => None,
        }
    }
}
