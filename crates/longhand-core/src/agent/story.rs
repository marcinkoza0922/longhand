//! Agents' writes to story records: events, facts and threads
//! (`docs/design.md` §4, "In the app (milestone 6)").

use super::{Agent, RecordInput, WriteOutcome};
use crate::{Project, Result};

impl Project {
    /// Create or change an event, fact or thread as `agent`, as
    /// [`Project::agent_upsert_entity`] does for entities: a new record, or
    /// an `agent` one, is written (as `agent`); a `human` or `confirmed`
    /// one gets a proposal, unless the write changes only its source
    /// hashes, which are written in place. Fails, writing nothing, if the
    /// input doesn't fit (unknown keys, missing references, a time that
    /// doesn't parse or resolve, an unknown state or kind); the message
    /// lists what's allowed.
    pub fn agent_upsert_record(&mut self, agent: &Agent, input: RecordInput) -> Result<WriteOutcome> {
        let _ = (agent, input);
        todo!("milestone 6: Project::agent_upsert_record")
    }
}
